use jiff::Timestamp;
use observer_domain::accounts::{CreatedUser, User};
use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::delegation;
use observer_domain::error::ErrorCode;
use observer_domain::permissions::Permissions;
use observer_store::roles::{self, Source};
use observer_store::users::{self, NewUser, UserRow};
use observer_store::{Connection, login_failures, sessions};
use serde_json::{Value, json};

use crate::accounts::{
    Accounts, TEMPORARY_PASSWORD_LIFETIME, account, check_known, check_roles, check_servers, check_username,
    existing, user_view,
};
use crate::audit::Record;
use crate::sessions::Caller;
use crate::{Error, secrets, throttle};

impl Accounts {
    /// Every account, the owner first.
    pub async fn users(&self) -> Result<Vec<User>, Error> {
        let rows = self.db.read(users::list).await?;
        Ok(rows.iter().map(user_view).collect())
    }

    /// Creates an account with a temporary password, which it must change at its first login.
    pub async fn create_user(
        &self,
        caller: &Caller,
        username: &str,
        permissions: Permissions,
        servers: Option<Vec<String>>,
        role_ids: &[i64],
    ) -> Result<CreatedUser, Error> {
        check_username(username)?;
        check_known(permissions)?;
        let role_ids = role_ids.to_vec();
        let (role_ids, given) = self
            .db
            .read(move |conn| -> Result<_, Error> {
                let ids = check_roles(conn, &role_ids)?;
                let given = roles::permissions_of(conn, &ids)?;
                Ok((ids, given))
            })
            .await?;
        let granted = delegation::grant(&caller.account(), permissions | given)
            .map(|_| permissions.closed())
            .map_err(Error::from);
        let granted = self
            .audit_refusal(caller, AuditAction::UserCreated, Target::Name(username), granted)
            .await?;
        let temporary_password = secrets::temporary_password()?;
        let hash = self.passwords.hash(temporary_password.clone()).await?;

        let record = Record::by(caller, AuditAction::UserCreated).target(username);
        let editor = caller.account();
        let username = username.to_owned();
        let now = self.clock.now();
        let user = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let id = users::insert(
                    tx,
                    &NewUser {
                        username: &username,
                        password_hash: &hash,
                        is_owner: false,
                        permissions: granted,
                        must_change_password: true,
                        password_expires_at: Some(now + TEMPORARY_PASSWORD_LIFETIME),
                        created_at: now,
                        discord_id: None,
                    },
                )?
                .ok_or(ErrorCode::NameTaken)?;
                let servers = check_servers(tx, servers, granted)?;
                users::set_servers(tx, id, servers.as_deref())?;
                // Checked again in the transaction: a role may have gone or changed meanwhile.
                check_roles(tx, &role_ids)?;
                delegation::grant(&editor, granted | roles::permissions_of(tx, &role_ids)?)?;
                roles::set_held(tx, id, Source::Manual, &role_ids)?;
                record
                    .details(json!({
                        "userId": id,
                        "permissions": granted.to_hex(),
                        "servers": servers,
                        "roles": role_ids,
                    }))
                    .write(tx, now)?;
                existing(tx, id)
            })
            .await?;
        Ok(CreatedUser {
            user: user_view(&user),
            temporary_password,
        })
    }

    /// Sets an account's own permissions, the servers they hold on and the roles it holds by hand.
    /// `version` must be the one the editor read. Every session of the account ends, so the new
    /// permissions apply from its next login.
    pub async fn update_user(
        &self,
        caller: &Caller,
        id: i64,
        permissions: Permissions,
        servers: Option<Vec<String>>,
        role_ids: &[i64],
        version: i64,
    ) -> Result<User, Error> {
        check_known(permissions)?;
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::UserPermissionsChanged);
        let role_ids = role_ids.to_vec();
        let now = self.clock.now();
        let user = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let user = existing(tx, id)?;
                let role_ids = check_roles(tx, &role_ids)?;
                let mut held = user.discord_roles.clone();
                held.extend(&role_ids);
                let given = roles::permissions_of(tx, &held)?;
                let next = delegation::change(&editor, &account(&user), permissions, given)?;
                let servers = check_servers(tx, servers, next)?;
                if servers != user.servers {
                    // The account gains or loses all its own permissions on the servers that change.
                    delegation::grant(&editor, user.permissions | next)?;
                }
                if user.version != version {
                    return Err(ErrorCode::Conflict.into());
                }
                let previous = user.permissions;
                if next == previous && servers == user.servers && role_ids == user.manual_roles {
                    return Ok(user);
                }
                let mut changed = user.clone();
                changed.permissions = next;
                changed.version += 1;
                changed.auth_epoch += 1;
                users::update(tx, &changed)?;
                users::set_servers(tx, id, servers.as_deref())?;
                roles::set_held(tx, id, Source::Manual, &role_ids)?;
                sessions::delete_for_user(tx, id, None)?;
                let mut details = json!({
                    "userId": id,
                    "added": (next & !previous).to_hex(),
                    "removed": (previous & !next).to_hex(),
                    "permissions": next.to_hex(),
                    "rolesAdded": difference(&role_ids, &user.manual_roles),
                    "rolesRemoved": difference(&user.manual_roles, &role_ids),
                });
                if servers != user.servers {
                    details["servers"] = json!(servers);
                    details["previousServers"] = json!(user.servers);
                }
                record.target(&user.username).details(details).write(tx, now)?;
                existing(tx, id)
            })
            .await;
        let user = self
            .audit_refusal(caller, AuditAction::UserPermissionsChanged, Target::Id(id), user)
            .await?;
        self.sessions_changed();
        Ok(user_view(&user))
    }

    pub async fn delete_user(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::UserDeleted);
        let now = self.clock.now();
        let deleted = self
            .db
            .write(move |tx| {
                let user = existing(tx, id)?;
                delegation::manage(&editor, &account(&user))?;
                users::delete(tx, id)?;
                record
                    .target(&user.username)
                    .details(json!({ "userId": id, "permissions": user.permissions.to_hex() }))
                    .write(tx, now)?;
                Ok(())
            })
            .await;
        self.audit_refusal(caller, AuditAction::UserDeleted, Target::Id(id), deleted)
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// Gives an account a new temporary password and ends its sessions. Returns the password,
    /// which is shown once.
    pub async fn reset_password(&self, caller: &Caller, id: i64) -> Result<String, Error> {
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::UserPasswordReset);
        let reset = self
            .reset(record, move |tx| {
                let user = existing(tx, id)?;
                delegation::manage(&editor, &account(&user))?;
                if user.discord_id.is_some() {
                    return Err(ErrorCode::DiscordAccount.into());
                }
                crate::files::may_reset(tx, &editor, user.id)?;
                Ok(user)
            })
            .await;
        self.audit_refusal(caller, AuditAction::UserPasswordReset, Target::Id(id), reset)
            .await
    }

    /// Ends every session of an account.
    pub async fn revoke_sessions(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::SessionRevoked);
        let now = self.clock.now();
        let revoked = self
            .db
            .write(move |tx| {
                let mut user = existing(tx, id)?;
                delegation::manage(&editor, &account(&user))?;
                user.auth_epoch += 1;
                users::update(tx, &user)?;
                let ended = sessions::delete_for_user(tx, id, None)?;
                record
                    .target(&user.username)
                    .details(json!({ "userId": id, "sessions": ended }))
                    .write(tx, now)?;
                Ok(())
            })
            .await;
        self.audit_refusal(caller, AuditAction::SessionRevoked, Target::Id(id), revoked)
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// `observer user reset-password`: the way back in for anyone, the owner included, from the
    /// host itself.
    pub async fn reset_password_from_cli(&self, username: &str) -> Result<String, Error> {
        let record = Record::operator(ActorKind::Cli, AuditAction::UserPasswordReset);
        let username = username.to_owned();
        self.reset(record, move |tx| {
            let user = users::find(tx, &username)?.ok_or(ErrorCode::NotFound)?;
            if user.discord_id.is_some() {
                return Err(ErrorCode::DiscordAccount.into());
            }
            Ok(user)
        })
        .await
    }

    /// `observer user unlock`: lifts the login locks on a username from every network. The
    /// failures they held still reach the audit log. Returns how many networks were locked out.
    pub async fn unlock(&self, username: &str) -> Result<usize, Error> {
        let username = username.to_owned();
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                let user = users::find(tx, &username)?.ok_or(ErrorCode::NotFound)?;
                let locked = lift_locks(tx, &user.username, now)?;
                Record::operator(ActorKind::Cli, AuditAction::UserUnlocked)
                    .target(&user.username)
                    .details(json!({ "userId": user.id, "lockedNetworks": locked }))
                    .write(tx, now)?;
                Ok(locked)
            })
            .await
    }

    /// Passes `result` through, after auditing it when the delegation rules refused it: an attempt
    /// on an account its author may not touch is what the audit log is for. The change itself
    /// rolled back, so the entry is written on its own.
    async fn audit_refusal<T>(
        &self,
        caller: &Caller,
        attempted: AuditAction,
        target: Target<'_>,
        result: Result<T, Error>,
    ) -> Result<T, Error> {
        let Err(Error::Refused(refusal)) = &result else {
            return result;
        };
        if !matches!(
            refusal.code,
            ErrorCode::SelfEdit
                | ErrorCode::OwnerProtected
                | ErrorCode::Escalation
                | ErrorCode::Hierarchy
                | ErrorCode::OwnerOnly
                | ErrorCode::Forbidden
        ) {
            return result;
        }
        let mut details = refusal.params.clone();
        details.insert("attempted".to_owned(), json!(attempted));
        details.insert("refusal".to_owned(), json!(refusal.code));
        let (name, key) = match target {
            Target::Name(name) => (Some(name.to_owned()), name.to_owned()),
            Target::Id(id) => {
                details.insert("userId".to_owned(), json!(id));
                let user = self.db.read(move |conn| users::get(conn, id)).await?;
                (user.map(|user| user.username), id.to_string())
            }
        };
        let mut record = Record::by(caller, AuditAction::PermissionDenied)
            .outcome(Outcome::Denied)
            .details(Value::Object(details));
        if let Some(name) = name {
            record = record.target(name);
        }
        self.record_denial(caller, format!("{} {key}", attempted.as_str()), record)
            .await?;
        result
    }

    /// Hashes a new temporary password, then gives it to the account `target` finds and allows.
    /// The account's login locks go too: they guard a password that no longer works.
    async fn reset<F>(&self, record: Record, target: F) -> Result<String, Error>
    where
        F: FnOnce(&Connection) -> Result<UserRow, Error> + Send + 'static,
    {
        let temporary_password = secrets::temporary_password()?;
        let hash = self.passwords.hash(temporary_password.clone()).await?;
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<_, Error> {
                let mut user = target(tx)?;
                user.password_hash = hash;
                user.must_change_password = true;
                user.password_expires_at = Some(now + TEMPORARY_PASSWORD_LIFETIME);
                user.auth_epoch += 1;
                user.version += 1;
                users::update(tx, &user)?;
                // A reset hands the account to whoever made it: keys it logged in with go too.
                crate::files::forget_keys(tx, user.id, &user.username, &record, now)?;
                sessions::delete_for_user(tx, user.id, None)?;
                lift_locks(tx, &user.username, now)?;
                record
                    .target(&user.username)
                    .details(json!({ "userId": user.id }))
                    .write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(temporary_password)
    }
}

/// Lifts the login locks on `username` from every network. The failures they held still reach the
/// audit log. Returns how many networks were locked out.
pub(crate) fn lift_locks(conn: &Connection, username: &str, now: Timestamp) -> Result<usize, Error> {
    let mut locked = 0;
    for mut row in login_failures::for_username(conn, username)? {
        locked += usize::from(throttle::locked_for(&row, now).is_some());
        if let Some(failures) = throttle::take_unaudited(&mut row) {
            Record::login_failures(conn, &failures)?.write(conn, now)?;
        }
    }
    login_failures::delete_for_username(conn, username)?;
    Ok(locked)
}

/// The ids of `ids` that `others` lacks.
pub(crate) fn difference(ids: &[i64], others: &[i64]) -> Vec<i64> {
    ids.iter().filter(|id| !others.contains(id)).copied().collect()
}

/// The account a refused change was aimed at.
enum Target<'a> {
    /// One about to be created.
    Name(&'a str),
    Id(i64),
}
