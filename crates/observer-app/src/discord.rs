//! Signing in with Discord. The owner sets up a Discord application and the community's server;
//! each Observer role is linked to roles of that server; a member of the staff signs in with
//! Discord and holds the Observer roles their Discord roles give. Their roles are read again at
//! every sign-in and every two minutes, and an account left with none is signed out.
//!
//! The owner never signs in this way and keeps their password whatever Discord does.

mod api;
#[cfg(any(test, feature = "test-support"))]
pub mod fake;
mod flow;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use observer_domain::accounts::Role;
use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::backups::Secret;
use observer_domain::discord::{
    DiscordRedirect, DiscordRole, DiscordSettings, DiscordSettingsRequest, DiscordSignIn, DiscordSync,
};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::Permissions;
use observer_store::discord::{self as store, DiscordRow, DiscordSecrets};
use observer_store::roles::{self, Source};
use observer_store::users::{self, NewUser, UserRow};
use observer_store::{Connection, Database, sessions, two_factor};
use reqwest::Url;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use tracing::warn;

use self::api::{App, DiscordApi, DiscordUser, Failure, ISSUER};
use self::flow::{Flows, Grant, Pending, Purpose};
use crate::accounts::{Accounts, MAX_USERNAME_BYTES, check_username, must_set_up_two_factor};
use crate::audit::Record;
use crate::sessions::{Caller, Client, SignedIn, live_user, open};
use crate::users::difference;
use crate::{Clock, Error, secrets};

/// How often every Discord account's roles are read again.
const SYNC_EVERY: Duration = Duration::from_secs(120);
/// Where Discord sends the browser back to, under the panel's address.
pub const CALLBACK: &str = "/api/auth/discord/callback";
const MAX_SECRET_BYTES: usize = 256;
const MAX_RETURN_BYTES: usize = 512;

/// A flow sent to Discord: the page to open, and the cookie binding it to this browser.
pub struct Started {
    pub redirect: DiscordRedirect,
    /// The cookie's value: only its hash is kept.
    pub browser: String,
}

/// What Discord's redirect carries back.
#[derive(Debug, Default, Clone)]
pub struct Callback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub iss: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Discord {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    accounts: Accounts,
    api: DiscordApi,
    /// The names the panel is reached by, besides addresses and `localhost`.
    hosts: Vec<String>,
    flows: Mutex<Flows>,
    wake: Notify,
    last_sync: Mutex<Option<DiscordSync>>,
}

/// The application with its secrets, once set up.
struct Setup {
    row: DiscordRow,
    secrets: DiscordSecrets,
}

impl Setup {
    fn app(&self) -> App<'_> {
        App {
            client_id: &self.row.client_id,
            client_secret: &self.secrets.client_secret,
        }
    }

    fn redirect_uri(&self) -> String {
        redirect_uri(&self.row.panel_address)
    }
}

impl Discord {
    pub fn new(db: Database, clock: Clock, accounts: Accounts, hosts: &[String]) -> Result<Self, Error> {
        let api = DiscordApi::new().map_err(|error| Error::Client(error.to_string()))?;
        Ok(Self::with_api(db, clock, accounts, hosts, api))
    }

    /// Against a fake Discord on this host, for tests.
    #[cfg(any(test, feature = "test-support"))]
    pub fn local(db: Database, clock: Clock, accounts: Accounts, hosts: &[String], port: u16) -> Self {
        Self::with_api(db, clock, accounts, hosts, DiscordApi::local(port))
    }

    fn with_api(db: Database, clock: Clock, accounts: Accounts, hosts: &[String], api: DiscordApi) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                clock,
                accounts,
                api,
                hosts: hosts.to_vec(),
                flows: Mutex::default(),
                wake: Notify::new(),
                last_sync: Mutex::default(),
            }),
        }
    }

    /// Reads every Discord account's roles again every two minutes, and as soon as the settings or
    /// a link change, until `stop`.
    pub async fn run(self, stop: CancellationToken) {
        loop {
            if let Err(error) = self.sync().await {
                warn!(%error, "reading the Discord accounts' roles failed");
            }
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(SYNC_EVERY) => {}
                () = self.inner.wake.notified() => {}
            }
        }
    }

    /// What the sign-in page offers.
    pub async fn sign_in(&self) -> Result<DiscordSignIn, Error> {
        let row = self.inner.db.read(store::get).await?;
        Ok(DiscordSignIn {
            enabled: row.is_some(),
            panel_address: row.map(|row| row.panel_address),
        })
    }

    /// The owner's application, without its secrets.
    pub async fn settings(&self) -> Result<Option<DiscordSettings>, Error> {
        let row = self.inner.db.read(store::get).await?;
        Ok(row.map(|row| self.view(row)))
    }

    /// Sets up the application, after checking with Discord that its bot sees the server.
    pub async fn save_settings(
        &self,
        caller: &Caller,
        request: DiscordSettingsRequest,
    ) -> Result<DiscordSettings, Error> {
        let client_id = snowflake(&request.client_id, "clientId")?;
        let guild_id = snowflake(&request.guild_id, "guildId")?;
        let panel_address = panel_address(&request.panel_address, &self.inner.hosts)?;
        let client_secret = request
            .client_secret
            .map(|secret| check_secret(&secret, "clientSecret"))
            .transpose()?;
        let bot_token = request
            .bot_token
            .map(|secret| check_secret(&secret, "botToken"))
            .transpose()?;
        let stored = self.load().await?;
        let secrets = DiscordSecrets {
            client_secret: client_secret
                .clone()
                .or_else(|| stored.as_ref().map(|stored| stored.secrets.client_secret.clone()))
                .ok_or_else(|| invalid("clientSecret"))?,
            bot_token: bot_token
                .clone()
                .or_else(|| stored.as_ref().map(|stored| stored.secrets.bot_token.clone()))
                .ok_or_else(|| invalid("botToken"))?,
        };
        self.inner
            .api
            .roles(&secrets.bot_token, &guild_id)
            .await
            .map_err(unavailable)?;

        let record = Record::by(caller, AuditAction::DiscordSettingsChanged);
        let now = self.inner.clock.now();
        let version = request.version;
        let (secret_changed, token_changed) = (client_secret.is_some(), bot_token.is_some());
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let previous = store::get(tx)?;
                if let Some(previous) = &previous
                    && version != Some(previous.version)
                {
                    return Err(ErrorCode::Conflict.into());
                }
                let row = DiscordRow {
                    client_id,
                    guild_id,
                    panel_address,
                    version: previous.as_ref().map_or(1, |previous| previous.version + 1),
                    updated_at: now,
                };
                store::save(tx, &row, &secrets)?;
                record
                    .details(json!({
                        "clientId": row.client_id,
                        "guildId": row.guild_id,
                        "panelAddress": row.panel_address,
                        "clientSecretChanged": secret_changed,
                        "botTokenChanged": token_changed,
                    }))
                    .write(tx, now)?;
                Ok(row)
            })
            .await?;
        self.inner.wake.notify_one();
        Ok(self.view(row))
    }

    /// Turns signing in with Discord off: every Discord account loses its Discord roles and is
    /// signed out. Links stay, for when it comes back.
    pub async fn remove_settings(&self, caller: &Caller) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::DiscordSettingsRemoved);
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                if !store::clear(tx)? {
                    return Err(ErrorCode::DiscordNotConfigured.into());
                }
                let mut signed_out = Vec::new();
                for user in users::discord_accounts(tx)? {
                    roles::set_held(tx, user.id, Source::Discord, &[])?;
                    sign_out(tx, user.clone())?;
                    signed_out.push(user.username);
                }
                record
                    .details(json!({ "signedOut": signed_out }))
                    .write(tx, now)?;
                Ok(())
            })
            .await?;
        *lock(&self.inner.last_sync) = None;
        self.inner.accounts.sessions_changed();
        Ok(())
    }

    /// The roles of the community's server, as its bot sees them.
    pub async fn guild_roles(&self) -> Result<Vec<DiscordRole>, Error> {
        let setup = self.setup().await?;
        self.inner
            .api
            .roles(&setup.secrets.bot_token, &setup.row.guild_id)
            .await
            .map_err(unavailable)
    }

    /// Sets the Discord roles that give the role `id`. `version` is the role's, as read.
    pub async fn set_links(
        &self,
        caller: &Caller,
        id: i64,
        links: &[String],
        version: i64,
    ) -> Result<Role, Error> {
        let mut links = links.to_vec();
        links.sort();
        links.dedup();
        let wrong: Vec<&String> = links.iter().filter(|link| !is_snowflake(link)).collect();
        if !wrong.is_empty() {
            return Err(ApiError::new(ErrorCode::InvalidDiscordLinks)
                .with("links", json!(wrong))
                .into());
        }
        let record = Record::by(caller, AuditAction::DiscordLinksChanged);
        let now = self.inner.clock.now();
        let role = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut role = crate::roles::existing(tx, id)?;
                if role.version != version {
                    return Err(ErrorCode::Conflict.into());
                }
                if role.discord_links == links {
                    return Ok(role);
                }
                store::set_links(tx, id, &links)?;
                role.version += 1;
                roles::update(tx, &role)?;
                let added: Vec<&String> = links
                    .iter()
                    .filter(|link| !role.discord_links.contains(link))
                    .collect();
                let removed: Vec<&String> = role
                    .discord_links
                    .iter()
                    .filter(|link| !links.contains(link))
                    .collect();
                record
                    .target(&role.name)
                    .details(json!({ "roleId": id, "added": added, "removed": removed }))
                    .write(tx, now)?;
                crate::roles::existing(tx, id)
            })
            .await?;
        self.inner.wake.notify_one();
        Ok(crate::roles::role_view(&role))
    }

    /// Starts a sign-in from the panel at `origin`, which must be the panel's address.
    pub async fn start_login(&self, origin: &str, client: &Client) -> Result<Started, Error> {
        let setup = self.setup().await?;
        if !origin.eq_ignore_ascii_case(&setup.row.panel_address) {
            return Err(ApiError::new(ErrorCode::DiscordWrongAddress)
                .with("address", setup.row.panel_address.as_str())
                .into());
        }
        self.start(&setup, Purpose::Login, client)
    }

    /// Starts a Discord account's confirmation of who it is, which comes back to `return_to`.
    pub async fn start_reauth(&self, caller: &Caller, return_to: &str) -> Result<Started, Error> {
        if !caller.discord {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let return_to = check_return(return_to)?;
        let setup = self.setup().await?;
        self.start(
            &setup,
            Purpose::Reauth {
                session_id: caller.session_id,
                user_id: caller.user_id,
                return_to,
            },
            &caller.client,
        )
    }

    fn start(&self, setup: &Setup, purpose: Purpose, client: &Client) -> Result<Started, Error> {
        let state = secrets::hex(&secrets::random::<32>()?);
        let verifier = secrets::hex(&secrets::random::<32>()?);
        let browser = secrets::random::<32>()?;
        let url = self.inner.api.authorize_url(
            &setup.row.client_id,
            &setup.redirect_uri(),
            &state,
            &challenge(&verifier),
        );
        lock(&self.inner.flows).wait(
            secrets::sha256(state.as_bytes()),
            Pending {
                verifier,
                browser: secrets::sha256(&browser),
                purpose,
                at: self.inner.clock.now(),
                network: crate::throttle::neighbourhood(client.ip),
            },
        );
        Ok(Started {
            redirect: DiscordRedirect { url },
            browser: secrets::hex(&browser),
        })
    }

    /// Where Discord's redirect sends the browser next: the sign-in page with a grant in its
    /// fragment, the page a confirmation came from, or either with the reason it failed.
    pub async fn callback(&self, callback: Callback, browser: Option<&str>, client: &Client) -> String {
        let now = self.inner.clock.now();
        let pending = callback
            .state
            .as_deref()
            .and_then(|state| lock(&self.inner.flows).take(&secrets::sha256(state.as_bytes()), now));
        let address = match self.inner.db.read(store::get).await {
            Ok(row) => row.map(|row| row.panel_address).unwrap_or_default(),
            Err(_) => String::new(),
        };
        let page = match pending.as_ref().map(|pending| &pending.purpose) {
            Some(Purpose::Reauth { return_to, .. }) => format!("{address}{return_to}"),
            _ => format!("{address}/login"),
        };
        match self.complete(callback, pending, browser, client).await {
            Ok(Some(grant)) => format!("{page}#discord={grant}"),
            Ok(None) => page,
            Err(error) => format!("{page}#{}", failure_fragment(&error)),
        }
    }

    async fn complete(
        &self,
        callback: Callback,
        pending: Option<Pending>,
        browser: Option<&str>,
        client: &Client,
    ) -> Result<Option<String>, Error> {
        let pending = pending.ok_or(ErrorCode::DiscordFlowExpired)?;
        let browser = browser
            .and_then(secrets::from_hex::<32>)
            .map(|browser| secrets::sha256(&browser))
            .ok_or(ErrorCode::DiscordFlowExpired)?;
        if !secrets::same(&browser, &pending.browser) {
            return Err(ErrorCode::DiscordFlowExpired.into());
        }
        if callback.error.is_some() {
            return Err(ErrorCode::DiscordCancelled.into());
        }
        let (Some(code), Some(ISSUER)) = (callback.code.as_deref(), callback.iss.as_deref()) else {
            return Err(ErrorCode::DiscordFlowExpired.into());
        };
        let setup = self.setup().await?;
        let user = self.identify(&setup, code, &pending.verifier).await?;
        let held = self.held_roles(&setup, &user.id).await?;
        match pending.purpose {
            Purpose::Login => {
                let user_id = self.admit(&user, held, client).await?;
                let grant = secrets::random::<32>()?;
                lock(&self.inner.flows).grant(
                    secrets::sha256(&grant),
                    Grant {
                        user_id,
                        browser,
                        at: self.inner.clock.now(),
                    },
                );
                Ok(Some(secrets::hex(&grant)))
            }
            Purpose::Reauth {
                session_id, user_id, ..
            } => {
                self.confirm(&user, held, session_id, user_id, client).await?;
                Ok(None)
            }
        }
    }

    /// Opens a session for the account a grant was given to.
    pub async fn finish(
        &self,
        grant: &str,
        browser: Option<&str>,
        client: &Client,
    ) -> Result<SignedIn, Error> {
        let now = self.inner.clock.now();
        let grant = secrets::from_hex::<32>(grant)
            .and_then(|grant| lock(&self.inner.flows).collect(&secrets::sha256(&grant), now))
            .ok_or(ErrorCode::DiscordFlowExpired)?;
        let browser = browser
            .and_then(secrets::from_hex::<32>)
            .map(|browser| secrets::sha256(&browser));
        if !browser.is_some_and(|browser| secrets::same(&browser, &grant.browser)) {
            return Err(ErrorCode::DiscordFlowExpired.into());
        }
        let client = client.clone();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut user = users::get(tx, grant.user_id)?
                    .filter(|user| user.discord_id.is_some())
                    .ok_or(ErrorCode::DiscordFlowExpired)?;
                if user.discord_roles.is_empty() {
                    return Err(ErrorCode::DiscordNoRole.into());
                }
                // The owner may have asked for two-factor authentication since Discord answered.
                if must_set_up_two_factor(&user) {
                    return Err(ErrorCode::DiscordTwoFactorRequired.into());
                }
                user.last_login_at = Some(now);
                users::update(tx, &user)?;
                let signed_in = open(tx, &user, &client, now)?;
                Record::signed_in(&user, &client, AuditAction::LoginSucceeded)
                    .target(&user.username)
                    .details(json!({ "sessionId": signed_in.session_id, "method": "discord" }))
                    .write(tx, now)?;
                Ok(signed_in)
            })
            .await
    }

    /// Reads every Discord account's roles again. An account left without any is signed out.
    /// A failure of Discord leaves the accounts as they were; the settings show it.
    pub async fn sync(&self) -> Result<(), Error> {
        let Some(setup) = self.load().await? else {
            return Ok(());
        };
        let accounts = self.inner.db.read(users::discord_accounts).await?;
        let mut failure = None;
        let mut changed = false;
        for account in accounts {
            let Some(discord_id) = account.discord_id.clone() else {
                continue;
            };
            match self.held_roles(&setup, &discord_id).await {
                Ok(held) => changed |= self.hold(account.id, held).await?,
                Err(Error::Refused(refusal)) => {
                    let reason = refusal.params.get("reason").and_then(|reason| reason.as_str());
                    let reason = reason.unwrap_or(Failure::Unexpected.reason()).to_owned();
                    let rate_limited = reason == Failure::RateLimited.reason();
                    failure = Some(reason);
                    if !rate_limited {
                        break;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        *lock(&self.inner.last_sync) = Some(DiscordSync {
            at: self.inner.clock.now(),
            failure,
        });
        if changed {
            self.inner.accounts.sessions_changed();
        }
        Ok(())
    }

    /// The Discord user behind the code. Their token is revoked at once: nothing of it is kept.
    async fn identify(&self, setup: &Setup, code: &str, verifier: &str) -> Result<DiscordUser, Error> {
        let api = &self.inner.api;
        let token = api
            .exchange(&setup.app(), code, &setup.redirect_uri(), verifier)
            .await
            .map_err(unavailable)?;
        let user = api.me(&token).await;
        api.revoke(&setup.app(), &token).await;
        user.map_err(unavailable)
    }

    /// The Observer roles the Discord user's roles give, by id.
    async fn held_roles(&self, setup: &Setup, discord_id: &str) -> Result<Vec<i64>, Error> {
        let discord_roles = self
            .inner
            .api
            .member_roles(&setup.secrets.bot_token, &setup.row.guild_id, discord_id)
            .await
            .map_err(unavailable)?
            .unwrap_or_default();
        let links = self.inner.db.read(store::links).await?;
        let mut held: Vec<i64> = links
            .into_iter()
            .filter(|(_, discord_role)| discord_roles.contains(discord_role))
            .map(|(role, _)| role)
            .collect();
        held.dedup();
        Ok(held)
    }

    /// Finds or makes the account of a Discord user who holds `held`, or turns them away: when they
    /// hold no role, or have no two-factor authentication on Discord while the owner asks for it.
    /// What Discord says of their two-factor authentication is kept on the account.
    async fn admit(&self, user: &DiscordUser, held: Vec<i64>, client: &Client) -> Result<i64, Error> {
        let now = self.inner.clock.now();
        if held.is_empty() {
            let record = refusal(user, client, ErrorCode::DiscordNoRole);
            self.inner
                .db
                .write(move |tx| -> Result<_, Error> { Ok(record.write(tx, now)?) })
                .await?;
            return Err(ErrorCode::DiscordNoRole.into());
        }
        let refused = refusal(user, client, ErrorCode::DiscordTwoFactorRequired);
        let (user, client) = (user.clone(), client.clone());
        let id = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let found = users::find_by_discord(tx, &user.id)?;
                if let Some(account) = &found {
                    users::set_discord_two_factor(tx, account.id, user.mfa_enabled)?;
                }
                if two_factor::required(tx)? && !user.mfa_enabled {
                    refused.write(tx, now)?;
                    return Ok(None);
                }
                if let Some(account) = found {
                    hold(tx, &account, &held, now)?;
                    return Ok(Some(account.id));
                }
                let account = create(tx, &user, now)?;
                users::set_discord_two_factor(tx, account.id, user.mfa_enabled)?;
                roles::set_held(tx, account.id, Source::Discord, &held)?;
                Record::signed_in(&account, &client, AuditAction::UserCreated)
                    .target(&account.username)
                    .details(json!({ "userId": account.id, "discordId": user.id, "discordRoles": held }))
                    .write(tx, now)?;
                Ok(Some(account.id))
            })
            .await?;
        self.inner.accounts.sessions_changed();
        id.ok_or_else(|| ErrorCode::DiscordTwoFactorRequired.into())
    }

    /// Marks the session as just re-authenticated, when the Discord user is the account's, holds a
    /// role, and has two-factor authentication on Discord if the owner asks for it.
    async fn confirm(
        &self,
        user: &DiscordUser,
        held: Vec<i64>,
        session_id: i64,
        user_id: i64,
        client: &Client,
    ) -> Result<(), Error> {
        let now = self.inner.clock.now();
        let refused = refusal(user, client, ErrorCode::DiscordTwoFactorRequired);
        let (discord_id, mfa_enabled, client) = (user.id.clone(), user.mfa_enabled, client.clone());
        let refused_for = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut session = sessions::get(tx, session_id)?
                    .filter(|session| session.user_id == user_id)
                    .ok_or(ErrorCode::Unauthenticated)?;
                let account = live_user(tx, &session, now)?.ok_or(ErrorCode::Unauthenticated)?;
                if account.discord_id.as_deref() != Some(discord_id.as_str()) {
                    return Err(ErrorCode::DiscordOtherAccount.into());
                }
                hold(tx, &account, &held, now)?;
                users::set_discord_two_factor(tx, account.id, mfa_enabled)?;
                if held.is_empty() {
                    return Ok(Some(ErrorCode::DiscordNoRole));
                }
                if two_factor::required(tx)? && !mfa_enabled {
                    refused.write(tx, now)?;
                    return Ok(Some(ErrorCode::DiscordTwoFactorRequired));
                }
                session.reauthenticated_at = Some(now);
                sessions::update(tx, &session)?;
                Record::signed_in(&account, &client, AuditAction::Reauthenticated)
                    .target(&account.username)
                    .details(json!({ "method": "discord" }))
                    .write(tx, now)?;
                Ok(None)
            })
            .await?;
        if let Some(code) = refused_for {
            self.inner.accounts.sessions_changed();
            return Err(code.into());
        }
        Ok(())
    }

    /// Gives the account `held` as its Discord roles. Returns whether they changed.
    async fn hold(&self, user_id: i64, held: Vec<i64>) -> Result<bool, Error> {
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let Some(account) = users::get(tx, user_id)? else {
                    return Ok(false);
                };
                hold(tx, &account, &held, now)
            })
            .await
    }

    async fn setup(&self) -> Result<Setup, Error> {
        self.load()
            .await?
            .ok_or_else(|| ErrorCode::DiscordNotConfigured.into())
    }

    async fn load(&self) -> Result<Option<Setup>, Error> {
        self.inner
            .db
            .read(|conn| -> Result<_, Error> {
                let (Some(row), Some(secrets)) = (store::get(conn)?, store::secrets(conn)?) else {
                    return Ok(None);
                };
                Ok(Some(Setup { row, secrets }))
            })
            .await
    }

    fn view(&self, row: DiscordRow) -> DiscordSettings {
        DiscordSettings {
            redirect_uri: redirect_uri(&row.panel_address),
            client_id: row.client_id,
            guild_id: row.guild_id,
            panel_address: row.panel_address,
            version: row.version,
            updated_at: row.updated_at,
            last_sync: lock(&self.inner.last_sync).clone(),
        }
    }
}

/// Discord's sign-in refused for `reason`, audited with who Discord said the user is.
fn refusal(user: &DiscordUser, client: &Client, reason: ErrorCode) -> Record {
    Record::anonymous(client, AuditAction::DiscordLoginRefused)
        .target(&user.username)
        .outcome(Outcome::Denied)
        .details(json!({ "discordId": user.id, "reason": reason }))
}

/// Gives `account` the Discord roles `held`, and signs it out everywhere when none is left. The
/// change is audited. Returns whether anything changed.
fn hold(conn: &Connection, account: &UserRow, held: &[i64], now: Timestamp) -> Result<bool, Error> {
    let mut held = held.to_vec();
    held.sort_unstable();
    held.dedup();
    if held == account.discord_roles {
        return Ok(false);
    }
    roles::set_held(conn, account.id, Source::Discord, &held)?;
    let mut details = json!({
        "userId": account.id,
        "rolesAdded": difference(&held, &account.discord_roles),
        "rolesRemoved": difference(&account.discord_roles, &held),
    });
    if held.is_empty() {
        details["sessionsEnded"] = json!(sign_out(conn, account.clone())?);
    }
    Record::operator(ActorKind::System, AuditAction::DiscordRolesSynced)
        .target(&account.username)
        .details(details)
        .write(conn, now)?;
    Ok(true)
}

/// Ends every session of the account. Returns how many there were.
fn sign_out(conn: &Connection, mut account: UserRow) -> Result<usize, Error> {
    account.auth_epoch += 1;
    users::update(conn, &account)?;
    Ok(sessions::delete_for_user(conn, account.id, None)?)
}

/// Makes the account of a Discord user, under their Discord name when it is free.
fn create(conn: &Connection, user: &DiscordUser, now: Timestamp) -> Result<UserRow, Error> {
    for username in usernames(user) {
        if check_username(&username).is_err() {
            continue;
        }
        let inserted = users::insert(
            conn,
            &NewUser {
                username: &username,
                password_hash: "",
                is_owner: false,
                permissions: Permissions::NONE,
                must_change_password: false,
                password_expires_at: None,
                created_at: now,
                discord_id: Some(&user.id),
            },
        )?;
        if let Some(id) = inserted {
            return crate::accounts::existing(conn, id);
        }
    }
    Err(ErrorCode::NameTaken.into())
}

/// The names to try for a Discord user's account: their Discord name, then numbered ones.
fn usernames(user: &DiscordUser) -> impl Iterator<Item = String> {
    let plain: String = user
        .username
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(MAX_USERNAME_BYTES - 3)
        .collect();
    let base = if plain.len() >= 3 {
        plain
    } else {
        let digits = user.id.len().saturating_sub(6);
        format!("discord-{}", &user.id[digits..])
    };
    std::iter::once(base.clone()).chain((2..100).map(move |n| format!("{base}-{n}")))
}

/// The redirect Discord must know, under the panel's address.
fn redirect_uri(address: &str) -> String {
    format!("{address}{CALLBACK}")
}

/// RFC 7636's S256: the verifier's SHA-256, in base64url without padding.
fn challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (index, &byte)| {
            bits | u32::from(byte) << (16 - 8 * index)
        });
        for index in 0..=chunk.len() {
            text.push(char::from(ALPHABET[(bits >> (18 - 6 * index) & 0x3f) as usize]));
        }
    }
    text
}

/// Discord's ids: decimal digits, at most twenty.
pub(crate) fn is_snowflake(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn snowflake(id: &str, field: &str) -> Result<String, Error> {
    let id = id.trim();
    if is_snowflake(id) {
        Ok(id.to_owned())
    } else {
        Err(invalid(field))
    }
}

fn check_secret(secret: &Secret, field: &str) -> Result<Secret, Error> {
    let text = secret.expose().trim();
    let valid = !text.is_empty()
        && text.len() <= MAX_SECRET_BYTES
        && text.bytes().all(|byte| byte.is_ascii_graphic());
    if valid {
        Ok(Secret::new(text))
    } else {
        Err(invalid(field))
    }
}

/// The panel's address as an origin, such as `https://panel.example.com`: HTTPS, or HTTP on this
/// host only, under a name the panel answers to.
fn panel_address(text: &str, hosts: &[String]) -> Result<String, Error> {
    let url = Url::parse(text.trim()).map_err(|_| invalid("panelAddress"))?;
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_start_matches('[')
        .trim_end_matches(']');
    let ip = host.parse::<std::net::IpAddr>().ok();
    let local = host.eq_ignore_ascii_case("localhost") || ip.is_some_and(|ip| ip.is_loopback());
    let known = local || ip.is_some() || hosts.iter().any(|name| name.eq_ignore_ascii_case(host));
    let valid = (url.scheme() == "https" || (url.scheme() == "http" && local))
        && known
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    if valid {
        Ok(url.origin().ascii_serialization())
    } else {
        Err(invalid("panelAddress"))
    }
}

/// A path of the panel to come back to: never another site.
fn check_return(path: &str) -> Result<String, Error> {
    let valid = path.starts_with('/')
        && !path.starts_with("//")
        && path.len() <= MAX_RETURN_BYTES
        && !path.contains('\\')
        && !path.contains('#')
        && path.bytes().all(|byte| byte.is_ascii_graphic());
    if valid {
        Ok(path.to_owned())
    } else {
        Err(ErrorCode::InvalidRequest.into())
    }
}

fn invalid(field: &str) -> Error {
    ApiError::new(ErrorCode::InvalidDiscordSettings)
        .with("field", field)
        .into()
}

fn unavailable(failure: Failure) -> Error {
    ApiError::new(ErrorCode::DiscordUnavailable)
        .with("reason", failure.reason())
        .into()
}

/// The fragment the panel reads a failed sign-in from: the code, and Discord's reason if any.
fn failure_fragment(error: &Error) -> String {
    match error {
        Error::Refused(refusal) => {
            let code = serde_json::to_value(refusal.code)
                .ok()
                .and_then(|code| code.as_str().map(str::to_owned))
                .unwrap_or_default();
            match refusal.params.get("reason").and_then(|reason| reason.as_str()) {
                Some(reason) => format!("discord-error={code}&reason={reason}"),
                None => format!("discord-error={code}"),
            }
        }
        error => {
            warn!(%error, "a Discord sign-in failed");
            "discord-error=discord_unavailable&reason=unexpected".to_owned()
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
