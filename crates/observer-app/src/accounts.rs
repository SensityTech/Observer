use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use observer_domain::access::{Access, EVERY_SERVER_OF_NODE, Grant, split_node_server, unlimitable};
use observer_domain::accounts::{Me, ReauthWindow, User};
use observer_domain::delegation::Account;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::Permissions;
use observer_store::users::{self, UserRow};
use observer_store::{Connection, Database, login_failures, nodes, servers, sessions, setup_tokens};
use tokio::sync::watch;

use crate::audit::{Denials, Record};
use crate::passwords::{PasswordCost, Passwords};
use crate::throttle::{self, Attempts};
use crate::tickets::Tickets;
use crate::{Caller, Clock, Error};

/// How long a temporary password works, from its creation.
pub(crate) const TEMPORARY_PASSWORD_LIFETIME: SignedDuration = SignedDuration::from_hours(72);
/// The longest username `check_username` accepts.
pub(crate) const MAX_USERNAME_BYTES: usize = 32;
/// The names Observer gives itself on the console, in the audit log and in the bridge's events,
/// `local` being someone at the host's own window: an account by one of them would pass for them.
const RESERVED_USERNAMES: [&str; 5] = ["observer", "schedule", "supervisor", "system", "local"];
/// A row of login failures with no lock and no failure for this long is forgotten.
const FORGET_FAILURES_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// Accounts, sessions, first-run setup and login throttling: everything that decides who is
/// signed in and what they may do to other accounts.
#[derive(Clone)]
pub struct Accounts {
    pub(crate) db: Database,
    pub(crate) clock: Clock,
    pub(crate) passwords: Arc<Passwords>,
    pub(crate) attempts: Arc<Attempts>,
    pub(crate) denials: Arc<Denials>,
    pub(crate) tickets: Arc<Tickets>,
    pub(crate) session_changes: Arc<watch::Sender<()>>,
    /// As stored, read on every gated request.
    pub(crate) reauth_window: Arc<watch::Sender<ReauthWindow>>,
}

impl Accounts {
    /// Prepares the password hasher, whose dummy hash takes one full Argon2 run.
    pub async fn new(db: Database, clock: Clock, cost: PasswordCost) -> Result<Self, Error> {
        let reauth_window = db
            .read(|conn| Ok::<_, Error>(sessions::reauth_window(conn)?))
            .await?;
        Ok(Self {
            db,
            passwords: Arc::new(Passwords::new(cost).await?),
            attempts: Arc::new(Attempts::new(clock.clone())),
            denials: Arc::default(),
            tickets: Arc::default(),
            session_changes: Arc::new(watch::Sender::new(())),
            reauth_window: Arc::new(watch::Sender::new(reauth_window)),
            clock,
        })
    }

    /// Upkeep, run every minute: closed windows of failed logins and of repeated refusals go to the
    /// audit log, and expired sessions, setup tokens and old failures are forgotten.
    pub async fn sweep(&self) -> Result<(), Error> {
        let now = self.clock.now();
        let denials = self.denials.closed(now);
        self.db
            .write(move |tx| {
                for record in denials {
                    record.write(tx, now)?;
                }
                for mut row in login_failures::unaudited_since_before(tx, now - throttle::WINDOW)? {
                    if let Some(failures) = throttle::take_unaudited(&mut row) {
                        Record::login_failures(tx, &failures)?.write(tx, now)?;
                        login_failures::save(tx, &row)?;
                    }
                }
                login_failures::delete_quiet(tx, now - FORGET_FAILURES_AFTER, now)?;
                sessions::delete_expired(tx, now - crate::sessions::IDLE, now)?;
                setup_tokens::delete_expired(tx, now)?;
                Ok(())
            })
            .await
    }
}

impl Accounts {
    /// Audits a refusal worth knowing about, unless the caller was refused the same `action` a
    /// moment ago: that one is only counted.
    pub(crate) async fn record_denial(
        &self,
        caller: &Caller,
        action: String,
        record: Record,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        // A user of the hub shares its id with no local account: its refusals count apart.
        let action = if caller.hub {
            format!("hub {action}")
        } else {
            action
        };
        let due = self.denials.refuse(caller.user_id, action, record, now);
        if due.is_empty() {
            return Ok(());
        }
        self.db
            .write(move |tx| {
                for record in due {
                    record.write(tx, now)?;
                }
                Ok(())
            })
            .await
    }
}

/// Writes the pair's pending failures to the audit log, then forgets them: the user just proved
/// they know the password.
pub(crate) fn clear_failures(
    conn: &Connection,
    username: &str,
    network: &str,
    now: Timestamp,
) -> Result<(), Error> {
    if let Some(mut row) = login_failures::get(conn, username, network)? {
        if let Some(failures) = throttle::take_unaudited(&mut row) {
            Record::login_failures(conn, &failures)?.write(conn, now)?;
        }
        login_failures::delete(conn, username, network)?;
    }
    Ok(())
}

pub(crate) fn account(user: &UserRow) -> Account {
    Account {
        id: user.id,
        is_owner: user.is_owner,
        permissions: user.permissions,
        roles: user.role_permissions,
    }
}

/// What the account holds on each server: its own permissions and each role's, where each holds.
pub(crate) fn access(user: &UserRow) -> Access {
    Access {
        is_owner: user.is_owner,
        own: Grant {
            permissions: user.permissions,
            servers: user.servers.clone(),
        },
        roles: user.role_grants.clone(),
    }
}

pub(crate) fn me(user: &UserRow) -> Me {
    Me {
        id: user.id,
        username: user.username.clone(),
        is_owner: user.is_owner,
        permissions: access(user).on(None),
        must_change_password: user.must_change_password,
        discord: user.discord_id.is_some(),
        two_factor: user.two_factor,
        must_set_up_two_factor: must_set_up_two_factor(user),
        language: user.language,
    }
}

/// The owner asks for two-factor authentication and the account has none: its own, or for an
/// account that signs in with Discord, the Discord user's, as Discord last said.
pub(crate) fn must_set_up_two_factor(user: &UserRow) -> bool {
    let second_factor = if user.discord_id.is_some() {
        user.discord_two_factor
    } else {
        user.two_factor
    };
    user.two_factor_required && !second_factor
}

pub(crate) fn user_view(user: &UserRow) -> User {
    User {
        id: user.id,
        username: user.username.clone(),
        is_owner: user.is_owner,
        permissions: account(user).effective(),
        own_permissions: user.permissions,
        servers: user.servers.clone(),
        roles: user.manual_roles.clone(),
        discord_roles: user.discord_roles.clone(),
        discord_id: user.discord_id.clone(),
        must_change_password: user.must_change_password,
        two_factor: user.two_factor || (user.discord_id.is_some() && user.discord_two_factor),
        version: user.version,
        created_at: user.created_at,
        last_login_at: user.last_login_at,
    }
}

/// Reads back an account the same transaction just wrote, or that the caller just checked.
pub(crate) fn existing(conn: &Connection, id: i64) -> Result<UserRow, Error> {
    users::get(conn, id)?.ok_or_else(|| ErrorCode::NotFound.into())
}

/// 3 to 32 characters among letters, digits, `_`, `.` and `-`, and none of the names Observer
/// takes for itself, which count as taken.
pub(crate) fn check_username(username: &str) -> Result<(), Error> {
    let valid = (3..=MAX_USERNAME_BYTES).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'));
    if !valid {
        return Err(ErrorCode::InvalidUsername.into());
    }
    if RESERVED_USERNAMES
        .iter()
        .any(|reserved| username.eq_ignore_ascii_case(reserved))
    {
        return Err(ErrorCode::NameTaken.into());
    }
    Ok(())
}

/// Roles from a client must all exist. Returns them sorted, each once.
pub(crate) fn check_roles(conn: &Connection, ids: &[i64]) -> Result<Vec<i64>, Error> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let unknown = observer_store::roles::unknown(conn, &ids)?;
    if unknown.is_empty() {
        Ok(ids)
    } else {
        Err(ApiError::new(ErrorCode::UnknownRoles)
            .with("roles", unknown)
            .into())
    }
}

/// The servers a role or an account's own permissions may be limited to, sorted and once each: some
/// that exist, and permissions with none of what Observer's own pages need.
pub(crate) fn check_servers(
    conn: &Connection,
    servers: Option<Vec<String>>,
    permissions: Permissions,
) -> Result<Option<Vec<String>>, Error> {
    let Some(mut servers) = servers else {
        return Ok(None);
    };
    servers.sort_unstable();
    servers.dedup();
    if servers.is_empty() {
        return Err(ErrorCode::InvalidRequest.into());
    }
    for server in &servers {
        if !known(conn, server)? {
            return Err(ErrorCode::ServerNotFound.into());
        }
    }
    let observer = unlimitable(permissions);
    if !observer.is_empty() {
        return Err(ApiError::new(ErrorCode::LimitedObserverPermissions)
            .with("permissions", observer.to_hex())
            .into());
    }
    Ok(Some(servers))
}

/// Whether a list may name `server`: one of this Observer's, or at a hub one its node last said it
/// runs, or every server of a known node.
fn known(conn: &Connection, server: &str) -> Result<bool, Error> {
    let Some((node, server)) = split_node_server(server) else {
        return Ok(servers::get(conn, server)?.is_some());
    };
    let Some(row) = nodes::get(conn, node)? else {
        return Ok(false);
    };
    if server == EVERY_SERVER_OF_NODE {
        return Ok(true);
    }
    let said: Vec<observer_domain::nodes::NodeServer> =
        serde_json::from_str(&row.servers).unwrap_or_default();
    Ok(said.iter().any(|each| each.id == server))
}

/// Permissions from a client may only name bits the catalog knows.
pub(crate) fn check_known(permissions: Permissions) -> Result<(), Error> {
    let unknown = permissions.unknown();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::UnknownPermissions)
            .with("permissions", unknown.to_hex())
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_short_and_plain() {
        for valid in ["ada", "Grace.Hopper", "ops-team_2", &"a".repeat(32)] {
            check_username(valid).unwrap();
        }
        for invalid in ["ab", "with space", "élodie", "ada@host", &"a".repeat(33), ""] {
            assert_eq!(
                check_username(invalid).unwrap_err().code(),
                Some(ErrorCode::InvalidUsername),
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn the_names_observer_gives_itself_are_taken_whatever_their_case() {
        for reserved in [
            "observer",
            "Observer",
            "SCHEDULE",
            "Supervisor",
            "system",
            "Local",
        ] {
            assert_eq!(
                check_username(reserved).unwrap_err().code(),
                Some(ErrorCode::NameTaken),
                "{reserved:?}"
            );
        }
        check_username("observer-ops").unwrap();
    }
}
