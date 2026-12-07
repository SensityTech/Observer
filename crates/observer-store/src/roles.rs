use jiff::Timestamp;
use observer_domain::permissions::Permissions;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::database::StoreError;
use crate::time::Utc;

/// A named set of permissions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleRow {
    pub id: i64,
    pub name: String,
    /// Read through `Permissions::from_blob`: masked and closed.
    pub permissions: Permissions,
    pub version: i64,
    pub created_at: Timestamp,
    /// How many accounts hold the role, whatever gave it to them.
    pub holders: i64,
    /// The roles of the community's Discord server that give it. Read only: `discord::set_links`
    /// writes them.
    pub discord_links: Vec<String>,
}

/// Why an account holds a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Given by someone who manages accounts.
    Manual,
    /// Read from the account's roles on the community's Discord server.
    Discord,
}

impl Source {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Discord => "discord",
        }
    }
}

const COLUMNS: &str = "id, name, permissions, version, created_at, \
    (SELECT count(DISTINCT user_id) FROM user_roles WHERE role_id = roles.id), \
    (SELECT group_concat(discord_role_id) FROM (SELECT discord_role_id FROM role_discord_links \
        WHERE role_id = roles.id ORDER BY discord_role_id))";

/// Every role, by name.
pub fn list(conn: &Connection) -> Result<Vec<RoleRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM roles ORDER BY name");
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Option<RoleRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM roles WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], read).optional()?)
}

/// Whether another role than `except` is called `name`, whatever the case.
pub fn name_taken(conn: &Connection, name: &str, except: Option<i64>) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM roles WHERE name = ?1 AND id IS NOT ?2)",
        params![name, except],
        |row| row.get(0),
    )?)
}

/// The new role's id, or `None` when the name is taken.
pub fn insert(
    conn: &Connection,
    name: &str,
    permissions: Permissions,
    created_at: Timestamp,
) -> Result<Option<i64>, StoreError> {
    let inserted = conn.execute(
        "INSERT INTO roles (name, permissions, created_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (name) DO NOTHING",
        params![name, permissions.to_blob(), Utc(created_at)],
    )?;
    Ok((inserted == 1).then(|| conn.last_insert_rowid()))
}

/// Writes the name, the permissions and the version.
pub fn update(conn: &Connection, role: &RoleRow) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE roles SET name = ?2, permissions = ?3, version = ?4 WHERE id = ?1",
        params![role.id, role.name, role.permissions.to_blob(), role.version],
    )?;
    Ok(())
}

/// Deletes the role and, through the foreign key, every account's hold on it.
pub fn delete(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM roles WHERE id = ?1", [id])? == 1)
}

/// The accounts holding the role, whatever gave it to them.
pub fn holders(conn: &Connection, id: i64) -> Result<Vec<i64>, StoreError> {
    let mut statement =
        conn.prepare("SELECT DISTINCT user_id FROM user_roles WHERE role_id = ?1 ORDER BY user_id")?;
    let rows = statement.query_map([id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The roles an account holds, whatever gave them, in id order.
pub fn held(conn: &Connection, user_id: i64) -> Result<Vec<i64>, StoreError> {
    let mut statement =
        conn.prepare_cached("SELECT DISTINCT role_id FROM user_roles WHERE user_id = ?1 ORDER BY role_id")?;
    let rows = statement.query_map([user_id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The ids among `ids` that name no role.
pub fn unknown(conn: &Connection, ids: &[i64]) -> Result<Vec<i64>, StoreError> {
    let mut statement = conn.prepare("SELECT EXISTS (SELECT 1 FROM roles WHERE id = ?1)")?;
    let mut unknown = Vec::new();
    for &id in ids {
        if !statement.query_row([id], |row| row.get::<_, bool>(0))? {
            unknown.push(id);
        }
    }
    Ok(unknown)
}

/// What the roles `ids` give together.
pub fn permissions_of(conn: &Connection, ids: &[i64]) -> Result<Permissions, StoreError> {
    let mut statement = conn.prepare("SELECT permissions FROM roles WHERE id = ?1")?;
    let mut all = Permissions::NONE;
    for &id in ids {
        if let Some(blob) = statement
            .query_row([id], |row| row.get::<_, Vec<u8>>(0))
            .optional()?
        {
            all = all | Permissions::from_blob(&blob);
        }
    }
    Ok(all)
}

/// Replaces the roles an account holds for one reason, leaving those it holds for the other.
pub fn set_held(conn: &Connection, user_id: i64, source: Source, ids: &[i64]) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM user_roles WHERE user_id = ?1 AND source = ?2",
        params![user_id, source.as_str()],
    )?;
    let mut insert = conn.prepare(
        "INSERT INTO user_roles (user_id, role_id, source) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
    )?;
    for id in ids {
        insert.execute(params![user_id, id, source.as_str()])?;
    }
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<RoleRow> {
    Ok(RoleRow {
        id: row.get(0)?,
        name: row.get(1)?,
        permissions: Permissions::from_blob(&row.get::<_, Vec<u8>>(2)?),
        version: row.get(3)?,
        created_at: row.get::<_, Utc>(4)?.0,
        holders: row.get(5)?,
        discord_links: row
            .get::<_, Option<String>>(6)?
            .map(|links| links.split(',').map(str::to_owned).collect())
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;
    use crate::users::{self, NewUser};

    fn at() -> Timestamp {
        "2026-01-10T08:00:00Z".parse().unwrap()
    }

    fn user(conn: &Connection, username: &str, permissions: Permissions) -> i64 {
        users::insert(
            conn,
            &NewUser {
                username,
                password_hash: "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNo",
                is_owner: false,
                permissions,
                must_change_password: false,
                password_expires_at: None,
                created_at: at(),
                discord_id: None,
            },
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn role_names_are_unique_whatever_their_case() {
        let conn = memory();
        let id = insert(&conn, "Moderators", Permissions::PLAYERS_KICK, at())
            .unwrap()
            .unwrap();

        assert_eq!(
            insert(&conn, "moderators", Permissions::NONE, at()).unwrap(),
            None
        );
        assert!(name_taken(&conn, "MODERATORS", None).unwrap());
        assert!(!name_taken(&conn, "MODERATORS", Some(id)).unwrap());
        assert_eq!(
            get(&conn, id).unwrap().unwrap().permissions,
            Permissions::PLAYERS_KICK | Permissions::PLAYERS_VIEW | Permissions::DROPS_VIEW
        );
    }

    #[test]
    fn an_account_reads_its_roles_by_source_and_what_they_give() {
        let conn = memory();
        let ada = user(&conn, "ada", Permissions::DASHBOARD_VIEW);
        let console = insert(&conn, "Console", Permissions::CONSOLE_VIEW, at())
            .unwrap()
            .unwrap();
        let audit = insert(&conn, "Audit", Permissions::AUDIT_VIEW, at())
            .unwrap()
            .unwrap();
        let empty = insert(&conn, "Empty", Permissions::NONE, at()).unwrap().unwrap();

        set_held(&conn, ada, Source::Manual, &[console, empty]).unwrap();
        set_held(&conn, ada, Source::Discord, &[console, audit]).unwrap();

        let row = users::get(&conn, ada).unwrap().unwrap();
        assert_eq!(row.permissions, Permissions::DASHBOARD_VIEW);
        assert_eq!(row.manual_roles, [console, empty]);
        assert_eq!(row.discord_roles, [console, audit]);
        assert_eq!(
            row.role_permissions,
            Permissions::CONSOLE_VIEW | Permissions::AUDIT_VIEW
        );
        assert_eq!(get(&conn, console).unwrap().unwrap().holders, 1);
        let mut both = vec![console, audit, empty];
        both.sort_unstable();
        assert_eq!(held(&conn, ada).unwrap(), both, "once each, whatever gave it");

        set_held(&conn, ada, Source::Discord, &[]).unwrap();
        let row = users::get(&conn, ada).unwrap().unwrap();
        assert_eq!(row.manual_roles, [console, empty]);
        assert_eq!(row.discord_roles, Vec::<i64>::new());
        assert_eq!(row.role_permissions, Permissions::CONSOLE_VIEW);
    }

    #[test]
    fn deleting_a_role_or_an_account_lets_go_of_the_hold() {
        let conn = memory();
        let ada = user(&conn, "ada", Permissions::NONE);
        let grace = user(&conn, "grace", Permissions::NONE);
        let role = insert(&conn, "Staff", Permissions::DASHBOARD_VIEW, at())
            .unwrap()
            .unwrap();
        set_held(&conn, ada, Source::Manual, &[role]).unwrap();
        set_held(&conn, grace, Source::Manual, &[role]).unwrap();

        users::delete(&conn, grace).unwrap();
        assert_eq!(holders(&conn, role).unwrap(), [ada]);

        assert!(delete(&conn, role).unwrap());
        let row = users::get(&conn, ada).unwrap().unwrap();
        assert_eq!(row.manual_roles, Vec::<i64>::new());
        assert_eq!(row.role_permissions, Permissions::NONE);
        assert_eq!(unknown(&conn, &[role]).unwrap(), [role]);
    }
}
