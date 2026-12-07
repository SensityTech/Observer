//! Roles: named sets of permissions that accounts hold by hand or through Discord. They are
//! managed by whoever manages accounts, under the same rules as an account's own permissions.

use observer_domain::access::unlimitable;
use observer_domain::accounts::Role;
use observer_domain::audit::AuditAction;
use observer_domain::delegation;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::Permissions;
use observer_store::Connection;
use observer_store::roles::{self, RoleRow};
use observer_store::servers;
use serde_json::json;

use crate::Error;
use crate::accounts::{Accounts, check_known};
use crate::audit::Record;
use crate::sessions::Caller;

/// The longest role name, in characters.
const MAX_NAME_CHARS: usize = 32;

impl Accounts {
    /// Every role, by name.
    pub async fn roles(&self) -> Result<Vec<Role>, Error> {
        let rows = self.db.read(roles::list).await?;
        Ok(rows.iter().map(role_view).collect())
    }

    pub async fn create_role(
        &self,
        caller: &Caller,
        name: &str,
        permissions: Permissions,
        servers: Option<Vec<String>>,
    ) -> Result<Role, Error> {
        let name = check_name(name)?;
        check_known(permissions)?;
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::RoleCreated).target(&name);
        let now = self.clock.now();
        let created = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let granted = delegation::change_role(&editor, Permissions::NONE, permissions)?;
                let servers = check_servers(tx, servers, granted)?;
                let id = roles::insert(tx, &name, granted, now)?.ok_or(ErrorCode::NameTaken)?;
                roles::set_servers(tx, id, servers.as_deref())?;
                record
                    .details(json!({ "roleId": id, "permissions": granted.to_hex(), "servers": servers }))
                    .write(tx, now)?;
                existing(tx, id)
            })
            .await;
        let created = self
            .refused_role(caller, AuditAction::RoleCreated, None, created)
            .await?;
        Ok(role_view(&created))
    }

    /// Renames a role and sets its permissions. `version` must be the one the editor read. Its
    /// holders' permissions change from their next request; their sockets check again now.
    pub async fn update_role(
        &self,
        caller: &Caller,
        id: i64,
        name: &str,
        permissions: Permissions,
        servers: Option<Vec<String>>,
        version: i64,
    ) -> Result<Role, Error> {
        let name = check_name(name)?;
        check_known(permissions)?;
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::RoleChanged);
        let now = self.clock.now();
        let updated = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut role = existing(tx, id)?;
                let next = delegation::change_role(&editor, role.permissions, permissions)?;
                let servers = check_servers(tx, servers, next)?;
                if servers != role.servers {
                    // Its holders gain or lose all it gives on the servers that change.
                    delegation::change_role(&editor, Permissions::NONE, role.permissions | next)?;
                }
                if role.version != version {
                    return Err(ErrorCode::Conflict.into());
                }
                if next == role.permissions && name == role.name && servers == role.servers {
                    return Ok(role);
                }
                if roles::name_taken(tx, &name, Some(id))? {
                    return Err(ErrorCode::NameTaken.into());
                }
                let previous = role.clone();
                role.name = name;
                role.permissions = next;
                role.servers.clone_from(&servers);
                role.version += 1;
                roles::update(tx, &role)?;
                roles::set_servers(tx, id, servers.as_deref())?;
                let mut details = json!({
                    "roleId": id,
                    "added": (next & !previous.permissions).to_hex(),
                    "removed": (previous.permissions & !next).to_hex(),
                    "permissions": next.to_hex(),
                    "holders": role.holders,
                });
                if previous.name != role.name {
                    details["previousName"] = json!(previous.name);
                }
                if previous.servers != role.servers {
                    details["servers"] = json!(role.servers);
                    details["previousServers"] = json!(previous.servers);
                }
                record.target(&role.name).details(details).write(tx, now)?;
                Ok(role)
            })
            .await;
        let updated = self
            .refused_role(caller, AuditAction::RoleChanged, Some(id), updated)
            .await?;
        self.sessions_changed();
        Ok(role_view(&updated))
    }

    /// Deletes a role: its holders lose what it gave them from their next request.
    pub async fn delete_role(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::RoleDeleted);
        let now = self.clock.now();
        let deleted = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let role = existing(tx, id)?;
                delegation::change_role(&editor, role.permissions, Permissions::NONE)?;
                let holders = roles::holders(tx, id)?;
                roles::delete(tx, id)?;
                record
                    .target(&role.name)
                    .details(json!({
                        "roleId": id,
                        "permissions": role.permissions.to_hex(),
                        "holders": holders,
                    }))
                    .write(tx, now)?;
                Ok(())
            })
            .await;
        self.refused_role(caller, AuditAction::RoleDeleted, Some(id), deleted)
            .await?;
        self.sessions_changed();
        Ok(())
    }

    /// Audits a change the delegation rules refused, then passes `result` through.
    async fn refused_role<T>(
        &self,
        caller: &Caller,
        attempted: AuditAction,
        id: Option<i64>,
        result: Result<T, Error>,
    ) -> Result<T, Error> {
        let Err(Error::Refused(refusal)) = &result else {
            return result;
        };
        if refusal.code != ErrorCode::Escalation {
            return result;
        }
        let mut details = refusal.params.clone();
        details.insert("attempted".to_owned(), json!(attempted));
        details.insert("refusal".to_owned(), json!(refusal.code));
        if let Some(id) = id {
            details.insert("roleId".to_owned(), json!(id));
        }
        let record = Record::by(caller, AuditAction::PermissionDenied)
            .outcome(observer_domain::audit::Outcome::Denied)
            .details(serde_json::Value::Object(details));
        let key = format!("{} {}", attempted.as_str(), id.unwrap_or_default());
        self.record_denial(caller, key, record).await?;
        result
    }
}

/// The servers a role may be limited to, sorted and once each: some it runs, and a role that gives
/// none of what Observer's own pages need.
fn check_servers(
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
        if servers::get(conn, server)?.is_none() {
            return Err(ErrorCode::ServerNotFound.into());
        }
    }
    let observer = unlimitable(permissions);
    if !observer.is_empty() {
        return Err(ApiError::new(ErrorCode::RoleLimitsObserverPermissions)
            .with("permissions", observer.to_hex())
            .into());
    }
    Ok(Some(servers))
}

pub(crate) fn existing(conn: &Connection, id: i64) -> Result<RoleRow, Error> {
    roles::get(conn, id)?.ok_or_else(|| ErrorCode::NotFound.into())
}

pub(crate) fn role_view(role: &RoleRow) -> Role {
    Role {
        id: role.id,
        name: role.name.clone(),
        permissions: role.permissions,
        holders: role.holders,
        discord_links: role.discord_links.clone(),
        servers: role.servers.clone(),
        version: role.version,
        created_at: role.created_at,
    }
}

/// 1 to 32 characters, no control character, no space at either end.
fn check_name(name: &str) -> Result<String, Error> {
    let valid = !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name.trim() == name
        && !name.chars().any(char::is_control);
    if valid {
        Ok(name.to_owned())
    } else {
        Err(ErrorCode::InvalidRoleName.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_are_short_and_plain() {
        for valid in ["Staff", "Modération", "Senior admins", "a", &"é".repeat(32)] {
            check_name(valid).unwrap();
        }
        for invalid in [
            "",
            " Staff",
            "Staff ",
            "line\nbreak",
            "tab\there",
            &"a".repeat(33),
        ] {
            assert_eq!(
                check_name(invalid).unwrap_err().code(),
                Some(ErrorCode::InvalidRoleName),
                "{invalid:?}"
            );
        }
    }
}
