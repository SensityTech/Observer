use std::net::IpAddr;

use jiff::{SignedDuration, Timestamp};
use observer_domain::access::{Access, Grant};
use observer_domain::accounts::{AccountSession, Language, Me, ReauthSettings};
use observer_domain::audit::{AuditAction, Outcome};
use observer_domain::delegation::Account;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::{Danger, Permissions};
use observer_store::sessions::{self, NewSession, SessionRow};
use observer_store::users::{self, UserRow};
use observer_store::{Connection, StoreError, login_failures};
use serde_json::json;
use tokio::sync::watch;

use crate::accounts::{self, Accounts, clear_failures, existing};
use crate::audit::Record;
use crate::two_factor::{self, Redeemed};
use crate::{Error, passwords, secrets, throttle};

/// A session ends after this long without a request.
pub(crate) const IDLE: SignedDuration = SignedDuration::from_hours(12);
/// And after this long whatever happens.
const LIFETIME: SignedDuration = SignedDuration::from_hours(7 * 24);
/// How long entering the password again unlocks what gives or takes a way in that outlives a
/// session, whatever the owner chose for the rest; and how long a hub vouches for it to its nodes.
const REAUTHENTICATION: SignedDuration = SignedDuration::from_mins(10);
/// `last_seen_at` is written at most this often, rather than on every request.
const TOUCH_EVERY: SignedDuration = SignedDuration::from_mins(1);

const MAX_USER_AGENT_BYTES: usize = 256;

/// Where a request came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub ip: IpAddr,
    /// At most 256 bytes, cut on a character boundary.
    pub user_agent: Option<String>,
}

impl Client {
    pub fn new(ip: IpAddr, user_agent: Option<&str>) -> Self {
        let user_agent = user_agent.map(|agent| {
            let mut end = agent.len().min(MAX_USER_AGENT_BYTES);
            while !agent.is_char_boundary(end) {
                end -= 1;
            }
            agent[..end].to_owned()
        });
        Self { ip, user_agent }
    }
}

/// The signed-in user behind a request, as found when it arrived.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "six facts about one caller, each read apart: no state machine hides in them"
)]
pub struct Caller {
    pub session_id: i64,
    /// The number of their account, which for a user of the hub is the hub's: `local_user` gives
    /// the account they are here.
    pub user_id: i64,
    pub username: String,
    pub is_owner: bool,
    /// What the user holds, implications included: every permission for the owner.
    pub permissions: Permissions,
    pub must_change_password: bool,
    /// The account signs in with Discord and has no password.
    pub discord: bool,
    /// The account asks for a code from an authenticator app after its password.
    pub two_factor: bool,
    /// The owner asks for two-factor authentication and the account has none yet: it may use its
    /// own pages only.
    pub must_set_up_two_factor: bool,
    pub reauthenticated_at: Option<Timestamp>,
    pub client: Client,
    /// The server of the route the request went through, which what it does is audited against.
    pub server: Option<String>,
    /// What the account holds on each server.
    pub access: Access,
    /// A user of this Observer's hub, through it: no session here, and audited as the hub's.
    pub hub: bool,
}

impl Caller {
    pub(crate) fn new(session: &SessionRow, user: &UserRow, client: Client) -> Self {
        let access = accounts::access(user);
        Self {
            session_id: session.id,
            user_id: user.id,
            username: user.username.clone(),
            is_owner: user.is_owner,
            permissions: access.on(None),
            must_change_password: user.must_change_password,
            discord: user.discord_id.is_some(),
            two_factor: user.two_factor,
            must_set_up_two_factor: accounts::must_set_up_two_factor(user),
            reauthenticated_at: session.reauthenticated_at,
            client,
            server: None,
            access,
            hub: false,
        }
    }

    /// A user of this Observer's hub, as the hub vouches for them: what they hold on `server`
    /// alone, which the hub works out for each server of each node, and the owner's rights only
    /// when the node lets its hub run code on its host. No session of this Observer stands behind
    /// them.
    pub fn relayed(
        user_id: i64,
        name: &str,
        owner: bool,
        permissions: Permissions,
        server: Option<&str>,
        reauthenticated_at: Option<Timestamp>,
        client: Client,
    ) -> Self {
        let access = Access {
            is_owner: owner,
            own: Grant {
                permissions: (permissions & Permissions::all()).closed(),
                servers: Some(server.map(str::to_owned).into_iter().collect()),
            },
            roles: Vec::new(),
        };
        // The hub writes this name into the node's audit log: no line break, no length past an
        // account's.
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(accounts::MAX_USERNAME_BYTES)
            .collect();
        Self {
            session_id: 0,
            user_id,
            username: format!("hub:{name}"),
            is_owner: owner,
            permissions: access.on(None),
            must_change_password: false,
            discord: false,
            two_factor: false,
            must_set_up_two_factor: false,
            reauthenticated_at,
            client,
            server: None,
            access,
            hub: true,
        }
    }

    /// The caller acting on `server`: what it does names that server, with what it holds there.
    #[must_use]
    pub fn on(self, server: &str) -> Self {
        Self {
            permissions: self.access.on(Some(server)),
            server: Some(server.to_owned()),
            ..self
        }
    }

    /// The number of their account of this Observer: a user of the hub has none.
    pub fn local_user(&self) -> Option<i64> {
        (!self.hub).then_some(self.user_id)
    }

    pub(crate) fn account(&self) -> Account {
        Account {
            id: self.user_id,
            is_owner: self.is_owner,
            permissions: self.permissions,
            roles: Permissions::NONE,
        }
    }
}

/// A session just opened by a login or the first-run setup.
pub struct SignedIn {
    /// The cookie's value.
    pub token: String,
    /// Handed to the panel once, which sends it back as a header on every request.
    pub key: String,
    /// What the cookie's `Max-Age` should be: the session's absolute lifetime.
    pub lifetime: SignedDuration,
    pub me: Me,
    pub(crate) session_id: i64,
}

impl std::fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignedIn")
            .field("me", &self.me)
            .finish_non_exhaustive()
    }
}

/// Opens a session for `user`. Only the hashes of its two secrets are stored.
pub(crate) fn open(
    conn: &Connection,
    user: &UserRow,
    client: &Client,
    now: Timestamp,
) -> Result<SignedIn, Error> {
    let token = secrets::random::<32>()?;
    let key = secrets::random::<32>()?;
    let session_id = sessions::insert(
        conn,
        &NewSession {
            user_id: user.id,
            token_hash: &secrets::sha256(&token),
            key_hash: &secrets::sha256(&key),
            auth_epoch: user.auth_epoch,
            created_at: now,
            expires_at: now + LIFETIME,
            ip: Some(&client.ip.to_string()),
            user_agent: client.user_agent.as_deref(),
        },
    )?;
    Ok(SignedIn {
        token: secrets::hex(&token),
        key: secrets::hex(&key),
        lifetime: LIFETIME,
        me: accounts::me(user),
        session_id,
    })
}

impl Accounts {
    /// Signs in with a password and, for an account with two-factor authentication on, `code`: the
    /// authenticator app's or a recovery code. A wrong code counts as a wrong password does.
    pub async fn login(
        &self,
        username: &str,
        password: String,
        code: Option<&str>,
        client: &Client,
    ) -> Result<SignedIn, Error> {
        // Bounds the throttle's key; the audit log only ever names existing accounts.
        let username: String = username.chars().take(64).collect();
        let network = throttle::network(client.ip);
        let known = self.attempts.knows(&username, &network);
        let attempt = self.attempts.reserve(client.ip, known)?;
        self.refuse_if_locked(&username, &network, true).await?;
        self.slow_down_if_targeted(&username).await?;

        // An account made by a Discord sign-in has no password: it is checked as if it did not exist.
        let user = {
            let username = username.clone();
            self.db
                .read(move |conn| users::find(conn, &username))
                .await?
                .filter(|user| user.discord_id.is_none())
        };
        let verdict = self
            .passwords
            .verify(
                password.clone(),
                user.as_ref().map(|user| user.password_hash.clone()),
                known,
            )
            .await?;
        let now = self.clock.now();
        let user = match user {
            Some(user) if verdict.matches => user,
            _ => {
                self.record_failure(&username, &network).await?;
                return Err(ErrorCode::InvalidCredentials.into());
            }
        };
        if user.must_change_password && user.password_expires_at.is_none_or(|at| at <= now) {
            self.record_failure(&username, &network).await?;
            return Err(ErrorCode::TemporaryPasswordExpired.into());
        }
        if user.two_factor && code.is_none() {
            // The password was right: asking for the code is no failure.
            attempt.succeeded();
            return Err(ErrorCode::TwoFactorRequired.into());
        }
        let rehash = if verdict.outdated {
            Some(self.passwords.hash(password).await?)
        } else {
            None
        };

        let (client, from, name) = (client.clone(), network.clone(), username.clone());
        let code = code.map(str::to_owned);
        let signed_in = self
            .db
            .write(move |tx| -> Result<_, Error> {
                // The password was checked outside this transaction. A password change or a
                // sign-out everywhere since then must not let a session in on the old check.
                let mut user = users::get(tx, user.id)?
                    .filter(|current| {
                        current.password_hash == user.password_hash && current.auth_epoch == user.auth_epoch
                    })
                    .ok_or(ErrorCode::InvalidCredentials)?;
                let second = match (user.two_factor, code.as_deref()) {
                    (false, _) => None,
                    (true, None) => return Ok(Err(ErrorCode::TwoFactorRequired)),
                    (true, Some(code)) => match two_factor::redeem(tx, user.id, code, now)? {
                        Some(redeemed) => Some(redeemed),
                        None => return Ok(Err(ErrorCode::InvalidTwoFactorCode)),
                    },
                };
                clear_failures(tx, &name, &from, now)?;
                if let Some(hash) = rehash {
                    user.password_hash = hash;
                }
                user.last_login_at = Some(now);
                users::update(tx, &user)?;
                let signed_in = open(tx, &user, &client, now)?;
                let mut details = json!({ "sessionId": signed_in.session_id });
                if let Some(redeemed) = second {
                    details["secondFactor"] = json!(redeemed.name());
                }
                Record::signed_in(&user, &client, AuditAction::LoginSucceeded)
                    .target(&user.username)
                    .details(details)
                    .write(tx, now)?;
                if let Some(Redeemed::Recovery { left }) = second {
                    Record::signed_in(&user, &client, AuditAction::RecoveryCodeUsed)
                        .target(&user.username)
                        .details(json!({ "left": left }))
                        .write(tx, now)?;
                }
                Ok(Ok(signed_in))
            })
            .await?;
        let signed_in = match signed_in {
            Ok(signed_in) => signed_in,
            Err(refusal) => {
                if refusal == ErrorCode::InvalidTwoFactorCode {
                    self.record_failure(&username, &network).await?;
                }
                return Err(refusal.into());
            }
        };
        attempt.succeeded();
        self.attempts.signed_in(&signed_in.me.username, &network);
        Ok(signed_in)
    }

    /// Finds the session behind a request. It takes both secrets: the cookie's token, which other
    /// ports of the host can see, and the session key, which only the panel's origin holds.
    pub async fn authenticate(&self, token: &str, key: &str, client: Client) -> Result<Caller, Error> {
        let (Some(token), Some(key)) = (secrets::from_hex::<32>(token), secrets::from_hex::<32>(key)) else {
            return Err(ErrorCode::Unauthenticated.into());
        };
        let (token_hash, key_hash) = (secrets::sha256(&token), secrets::sha256(&key));
        let now = self.clock.now();

        let caller = self
            .db
            .write(move |tx| -> Result<Option<Caller>, Error> {
                let Some(mut session) = sessions::find_by_token(tx, &token_hash)? else {
                    return Ok(None);
                };
                // A stolen cookie alone gets nowhere, and does not end the real session either.
                if !secrets::same(&session.key_hash, &key_hash) {
                    return Ok(None);
                }
                let Some(user) = live_user(tx, &session, now)? else {
                    sessions::delete(tx, session.id)?;
                    return Ok(None);
                };
                if now >= session.last_seen_at + TOUCH_EVERY {
                    session.last_seen_at = now;
                    sessions::update(tx, &session)?;
                }
                Ok(Some(Caller::new(&session, &user, client)))
            })
            .await?;
        caller.ok_or_else(|| ErrorCode::Unauthenticated.into())
    }

    /// The caller as their session stands now, or `None` once it has ended: signed out, expired,
    /// revoked, or its user's password or permissions changed; or once the owner asks the account to
    /// set up two-factor authentication first. Unlike a request, this does not count as activity:
    /// a socket left open alone does not keep a session alive.
    pub async fn recheck(&self, caller: &Caller) -> Result<Option<Caller>, Error> {
        let (session_id, client) = (caller.session_id, caller.client.clone());
        let now = self.clock.now();
        self.db
            .read(move |conn| -> Result<_, Error> {
                let Some(session) = sessions::get(conn, session_id)? else {
                    return Ok(None);
                };
                let user = live_user(conn, &session, now)?;
                // A socket is no way around what the owner now asks of the account first.
                Ok(user
                    .map(|user| Caller::new(&session, &user, client))
                    .filter(|caller| !caller.must_set_up_two_factor))
            })
            .await
    }

    /// Changes after anything that may end sessions or take permissions away. Connections that
    /// outlive a request watch it and recheck their caller.
    pub fn session_changes(&self) -> watch::Receiver<()> {
        self.session_changes.subscribe()
    }

    pub(crate) fn sessions_changed(&self) {
        self.session_changes.send_replace(());
    }

    /// Refuses a caller who lacks `permission`. Refusing a sensitive or critical change is
    /// audited: those are the attempts worth knowing about. `path` is the route as the table
    /// declares it, never the one a client typed.
    pub async fn authorize(
        &self,
        caller: &Caller,
        permission: Permissions,
        method: &str,
        path: &str,
    ) -> Result<(), Error> {
        self.authorize_audited(caller, permission, method, path, false)
            .await
    }

    /// [`Accounts::authorize`], auditing a refused read too when `reads_audited`: what the route
    /// reads is the server's own code.
    pub async fn authorize_audited(
        &self,
        caller: &Caller,
        permission: Permissions,
        method: &str,
        path: &str,
        reads_audited: bool,
    ) -> Result<(), Error> {
        if caller.permissions.contains(permission) {
            return Ok(());
        }
        let info = permission.iter().next();
        let key = info.map_or("", |info| info.key);
        let mutation = !matches!(method, "GET" | "HEAD");
        if (mutation || reads_audited) && info.is_some_and(|info| info.danger >= Danger::Sensitive) {
            let route = format!("{method} {path}");
            let record = Record::by(caller, AuditAction::PermissionDenied)
                .target(&route)
                .outcome(Outcome::Denied)
                .details(json!({ "permission": key }));
            self.record_denial(caller, route, record).await?;
        }
        Err(ApiError::new(ErrorCode::Forbidden).with("permission", key).into())
    }

    /// Refuses anyone but the owner. What only the owner may change amounts to running code on the
    /// host, so a refused change is audited as a critical permission's would be. A refused read is
    /// audited too when `reads_audited`: what it reads holds the host's secrets, as a crash's dumps
    /// hold FXServer's memory.
    pub async fn authorize_owner(
        &self,
        caller: &Caller,
        method: &str,
        path: &str,
        reads_audited: bool,
    ) -> Result<(), Error> {
        if caller.is_owner {
            return Ok(());
        }
        if reads_audited || !matches!(method, "GET" | "HEAD") {
            let route = format!("{method} {path}");
            let record = Record::by(caller, AuditAction::PermissionDenied)
                .target(&route)
                .outcome(Outcome::Denied)
                .details(json!({ "ownerOnly": true }));
            self.record_denial(caller, route, record).await?;
        }
        Err(ErrorCode::OwnerOnly.into())
    }

    /// Refuses a user of the hub a route only an owner may use, when this node keeps from its hub
    /// what runs code on its host. Audited, as a refusal of the owner's routes is.
    pub async fn refuse_capped(&self, caller: &Caller, method: &str, path: &str) -> Result<(), Error> {
        let route = format!("{method} {path}");
        let record = Record::by(caller, AuditAction::PermissionDenied)
            .target(&route)
            .outcome(Outcome::Denied)
            .details(json!({ "ownerOnly": true, "hubCapped": true }));
        self.record_denial(caller, route, record).await?;
        Err(ErrorCode::NodeCapped.into())
    }

    /// The time as this Observer's clock tells it, which a re-authentication is counted from.
    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Refuses a caller who has not entered their password within the time the owner chose: ten
    /// minutes unless they changed it. Signing in counts as entering it.
    pub fn require_reauthentication(&self, caller: &Caller) -> Result<(), Error> {
        let window = *self.reauth_window.borrow();
        self.reauthenticated_within(caller, window.duration())
    }

    /// Refuses a caller who has not entered their password in the last ten minutes, whatever the
    /// owner chose.
    pub fn require_recent_reauthentication(&self, caller: &Caller) -> Result<(), Error> {
        self.reauthenticated_within(caller, Some(REAUTHENTICATION))
    }

    fn reauthenticated_within(&self, caller: &Caller, window: Option<SignedDuration>) -> Result<(), Error> {
        let now = self.clock.now();
        let open = caller
            .reauthenticated_at
            .is_some_and(|at| window.is_none_or(|window| now < at + window));
        if open {
            Ok(())
        } else {
            Err(ErrorCode::ReauthRequired.into())
        }
    }

    pub fn reauth_settings(&self) -> ReauthSettings {
        ReauthSettings {
            window: *self.reauth_window.borrow(),
        }
    }

    /// Changes how long the password entered again keeps sensitive actions open, for every session
    /// from their next request.
    pub async fn set_reauth_settings(&self, caller: &Caller, settings: ReauthSettings) -> Result<(), Error> {
        let window = settings.window;
        let record = Record::by(caller, AuditAction::ReauthWindowChanged);
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                let previous = sessions::reauth_window(tx)?;
                if previous == window {
                    return Ok(());
                }
                sessions::set_reauth_window(tx, window)?;
                let change = json!({ "before": previous.as_str(), "after": window.as_str() });
                record.details(json!({ "window": change })).write(tx, now)?;
                Ok(())
            })
            .await?;
        self.reauth_window.send_replace(window);
        Ok(())
    }

    /// Confirms who the caller is: their password and, with two-factor authentication on, `code`,
    /// checked and throttled as at a sign-in.
    pub async fn reauthenticate(
        &self,
        caller: &Caller,
        password: String,
        code: Option<&str>,
    ) -> Result<(), Error> {
        if caller.two_factor && code.is_none() {
            return Err(ErrorCode::TwoFactorRequired.into());
        }
        self.confirm_password(caller, password, AuditAction::Reauthenticated)
            .await?;
        let record = Record::by(caller, AuditAction::Reauthenticated).target(&caller.username);
        let (session_id, username) = (caller.session_id, caller.username.clone());
        let network = throttle::network(caller.client.ip);
        let now = self.clock.now();
        let confirm = move |tx: &Connection| -> Result<(), Error> {
            clear_failures(tx, &username, &network, now)?;
            let mut session = sessions::get(tx, session_id)?.ok_or(ErrorCode::Unauthenticated)?;
            session.reauthenticated_at = Some(now);
            sessions::update(tx, &session)?;
            record.write(tx, now)?;
            Ok(())
        };
        match code {
            Some(code) if caller.two_factor => {
                self.with_second_factor(caller, code, AuditAction::Reauthenticated, move |tx, _| {
                    confirm(tx)
                })
                .await
            }
            _ => self.db.write(move |tx| confirm(tx)).await,
        }
    }

    pub async fn logout(&self, caller: &Caller) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::Logout).target(&caller.username);
        let session_id = caller.session_id;
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                sessions::delete(tx, session_id)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// Changes the caller's own password. Every other session of theirs ends; this one stays, and
    /// counts as just re-authenticated unless the account also asks for a code.
    pub async fn change_password(&self, caller: &Caller, current: String, next: String) -> Result<(), Error> {
        passwords::check_new(&next)?;
        if next == current {
            return Err(ErrorCode::PasswordUnchanged.into());
        }
        self.confirm_password(caller, current, AuditAction::PasswordChanged)
            .await?;
        let hash = self.passwords.hash(next).await?;

        let record = Record::by(caller, AuditAction::PasswordChanged).target(&caller.username);
        let (user_id, session_id) = (caller.user_id, caller.session_id);
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                let mut user = existing(tx, user_id)?;
                user.password_hash = hash;
                user.must_change_password = false;
                user.password_expires_at = None;
                user.auth_epoch += 1;
                user.version += 1;
                users::update(tx, &user)?;

                let mut session = sessions::get(tx, session_id)?.ok_or(ErrorCode::Unauthenticated)?;
                session.auth_epoch = user.auth_epoch;
                // The password alone never stands for the code such an account also asks for.
                if !user.two_factor {
                    session.reauthenticated_at = Some(now);
                }
                sessions::update(tx, &session)?;
                sessions::delete_for_user(tx, user_id, Some(session_id))?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// The signed-in user as the panel reads them, their language included.
    pub async fn me(&self, caller: &Caller) -> Result<Me, Error> {
        let user_id = caller.user_id;
        let user = self.db.read(move |conn| existing(conn, user_id)).await?;
        Ok(accounts::me(&user))
    }

    /// Keeps the language the caller reads the panel in.
    pub async fn set_language(&self, caller: &Caller, language: Language) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::LanguageChanged)
            .target(&caller.username)
            .details(json!({ "language": language.as_str() }));
        let user_id = caller.user_id;
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                existing(tx, user_id)?;
                users::set_language(tx, user_id, language)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await
    }

    /// The caller's live sessions, the most recently used first.
    pub async fn sessions(&self, caller: &Caller) -> Result<Vec<AccountSession>, Error> {
        let (user_id, current) = (caller.user_id, caller.session_id);
        let now = self.clock.now();
        let rows = self
            .db
            .read(move |conn| sessions::list_for_user(conn, user_id))
            .await?;
        Ok(rows
            .into_iter()
            .map(|session| AccountSession {
                id: session.id,
                created_at: session.created_at,
                last_seen_at: session.last_seen_at,
                expires_at: session.expires_at.min(session.last_seen_at + IDLE),
                ip: session.ip,
                user_agent: session.user_agent,
                current: session.id == current,
            })
            .filter(|session| session.expires_at > now)
            .collect())
    }

    /// Ends one of the caller's own sessions; anyone else's is not found.
    pub async fn revoke_session(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::SessionRevoked)
            .target(&caller.username)
            .details(json!({ "sessionId": id }));
        let user_id = caller.user_id;
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                match sessions::get(tx, id)? {
                    Some(session) if session.user_id == user_id => sessions::delete(tx, id)?,
                    _ => return Err(ErrorCode::NotFound.into()),
                };
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// Checks the caller's password, throttled like a login. A wrong one is audited as a failed
    /// `attempted`, in the caller's name: they are signed in, not anonymous.
    pub(crate) async fn confirm_password(
        &self,
        caller: &Caller,
        password: String,
        attempted: AuditAction,
    ) -> Result<(), Error> {
        if caller.discord {
            return Err(ErrorCode::DiscordAccount.into());
        }
        let network = throttle::network(caller.client.ip);
        let attempt = self.attempts.reserve(caller.client.ip, true)?;
        // Their failures are in the audit log already, each in their name.
        self.refuse_if_locked(&caller.username, &network, false).await?;

        let user_id = caller.user_id;
        let hash = self
            .db
            .read(move |conn| Ok::<_, Error>(users::get(conn, user_id)?.map(|user| user.password_hash)))
            .await?;
        if hash.is_none() {
            return Err(ErrorCode::Unauthenticated.into());
        }
        if !self.passwords.verify(password, hash, true).await?.matches {
            self.record_confirmation_failure(caller, attempted).await?;
            return Err(ErrorCode::WrongPassword.into());
        }
        attempt.succeeded();
        Ok(())
    }

    /// Counts a wrong password or code from a signed-in caller toward their locks, and audits it as
    /// a failed `attempted` in their name.
    pub(crate) async fn record_confirmation_failure(
        &self,
        caller: &Caller,
        attempted: AuditAction,
    ) -> Result<(), Error> {
        let record = Record::by(caller, attempted)
            .target(&caller.username)
            .outcome(Outcome::Failure);
        let username = caller.username.clone();
        let network = throttle::network(caller.client.ip);
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                let row = login_failures::get(tx, &username, &network)?;
                let row = throttle::record_confirmation_failure(row, &username, &network, now);
                login_failures::save(tx, &row)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await
    }

    /// Refuses an attempt on a locked pair. The refusal counts among the pair's anonymous failures
    /// for the audit log when `audited` is set.
    async fn refuse_if_locked(&self, username: &str, network: &str, audited: bool) -> Result<(), Error> {
        let (username, network) = (username.to_owned(), network.to_owned());
        let now = self.clock.now();
        let wait = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let Some(row) = login_failures::get(tx, &username, &network)? else {
                    return Ok(None);
                };
                let Some(wait) = throttle::locked_for(&row, now) else {
                    return Ok(None);
                };
                if !audited {
                    return Ok(Some(wait));
                }
                let (row, closed) = throttle::record_refused(row, now);
                if let Some(failures) = closed {
                    Record::login_failures(tx, &failures)?.write(tx, now)?;
                }
                login_failures::save(tx, &row)?;
                Ok(Some(wait))
            })
            .await?;
        match wait {
            Some(wait) => Err(throttle::too_many_attempts(wait)),
            None => Ok(()),
        }
    }

    async fn slow_down_if_targeted(&self, username: &str) -> Result<(), Error> {
        let username = username.to_owned();
        let now = self.clock.now();
        let rows = self
            .db
            .read(move |conn| login_failures::for_username(conn, &username))
            .await?;
        if let Some(pause) = throttle::account_slowdown(&rows, now) {
            tokio::time::sleep(pause).await;
        }
        Ok(())
    }

    async fn record_failure(&self, username: &str, network: &str) -> Result<(), Error> {
        let (username, network) = (username.to_owned(), network.to_owned());
        let now = self.clock.now();
        self.db
            .write(move |tx| {
                let row = login_failures::get(tx, &username, &network)?;
                let (row, closed) = throttle::record_failure(row, &username, &network, now);
                if let Some(failures) = closed {
                    Record::login_failures(tx, &failures)?.write(tx, now)?;
                }
                login_failures::save(tx, &row)?;
                Ok(())
            })
            .await
    }
}

/// The user a session belongs to, while the session lives: within its idle and absolute lifetimes,
/// and of its user's current epoch.
pub(crate) fn live_user(
    conn: &Connection,
    session: &SessionRow,
    now: Timestamp,
) -> Result<Option<UserRow>, StoreError> {
    Ok(users::get(conn, session.user_id)?.filter(|user| {
        user.auth_epoch == session.auth_epoch && now < session.last_seen_at + IDLE && now < session.expires_at
    }))
}
