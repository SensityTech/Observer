use jiff::Timestamp;
use observer_domain::access::Grant;
use observer_domain::accounts::Language;
use observer_domain::permissions::Permissions;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::database::StoreError;
use crate::time::Utc;

/// An account as stored. The password hash never leaves the services.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "columns of one row, each read apart: no state machine hides in them"
)]
pub struct UserRow {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub is_owner: bool,
    /// Read through `Permissions::from_blob`: masked and closed.
    pub permissions: Permissions,
    /// The servers its own permissions hold on, `None` for every server. Read only: `set_servers`
    /// writes them.
    pub servers: Option<Vec<String>>,
    pub must_change_password: bool,
    pub password_expires_at: Option<Timestamp>,
    pub auth_epoch: i64,
    pub version: i64,
    pub created_at: Timestamp,
    pub last_login_at: Option<Timestamp>,
    /// The roles given by hand, by id. Read only: `roles::set_held` writes them.
    pub manual_roles: Vec<i64>,
    /// The roles read from the account's roles on Discord, by id. Read only.
    pub discord_roles: Vec<i64>,
    /// What all its roles give, masked and closed, wherever they hold. Read only.
    pub role_permissions: Permissions,
    /// What each of its roles gives, and on which servers. Read only.
    pub role_grants: Vec<Grant>,
    /// The Discord user an account made by a Discord sign-in belongs to. Set at creation only.
    pub discord_id: Option<String>,
    /// Read only: `set_language` writes it.
    pub language: Option<Language>,
    /// Two-factor authentication is on. Read only: `two_factor` writes it.
    pub two_factor: bool,
    /// The owner asks every account for two-factor authentication. Read only.
    pub two_factor_required: bool,
    /// Discord said at the account's last sign-in or confirmation through it that the Discord user
    /// has two-factor authentication on. Read only: `set_discord_two_factor` writes it.
    pub discord_two_factor: bool,
}

#[derive(Debug, Clone)]
pub struct NewUser<'a> {
    pub username: &'a str,
    pub password_hash: &'a str,
    pub is_owner: bool,
    pub permissions: Permissions,
    pub must_change_password: bool,
    pub password_expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    /// For an account made by a Discord sign-in, which has an empty `password_hash`.
    pub discord_id: Option<&'a str>,
}

const COLUMNS: &str = "id, username, password_hash, is_owner, permissions, must_change_password, \
    password_expires_at, auth_epoch, version, created_at, last_login_at, \
    (SELECT group_concat(role_id) FROM (SELECT role_id FROM user_roles \
        WHERE user_id = users.id AND source = 'manual' ORDER BY role_id)), \
    (SELECT group_concat(role_id) FROM (SELECT role_id FROM user_roles \
        WHERE user_id = users.id AND source = 'discord' ORDER BY role_id)), \
    (SELECT group_concat(hex(permissions) || ':' || CASE WHEN every_server THEN '*' ELSE \
        coalesce((SELECT group_concat(server_id, '+') FROM role_servers WHERE role_id = roles.id), '') \
        END) FROM roles WHERE id IN (SELECT role_id FROM user_roles WHERE user_id = users.id)), \
    discord_id, language, every_server,     (SELECT group_concat(server_id) FROM (SELECT server_id FROM user_servers         WHERE user_id = users.id ORDER BY server_id)),     EXISTS (SELECT 1 FROM user_two_factor WHERE user_id = users.id AND enabled_at IS NOT NULL),     EXISTS (SELECT 1 FROM settings WHERE key = 'two_factor_required' AND value = 'true'), \
    discord_two_factor";

/// Whether no account exists yet, which is when the owner must be created.
pub fn none(conn: &Connection) -> Result<bool, StoreError> {
    Ok(conn.query_row("SELECT NOT EXISTS (SELECT 1 FROM users)", [], |row| row.get(0))?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Option<UserRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM users WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], read).optional()?)
}

/// Usernames are unique whatever their case, and found whatever the case typed.
pub fn find(conn: &Connection, username: &str) -> Result<Option<UserRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM users WHERE username = ?1");
    Ok(conn.query_row(&sql, [username], read).optional()?)
}

pub fn find_by_discord(conn: &Connection, discord_id: &str) -> Result<Option<UserRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM users WHERE discord_id = ?1");
    Ok(conn.query_row(&sql, [discord_id], read).optional()?)
}

/// Every account made by a Discord sign-in, by id.
pub fn discord_accounts(conn: &Connection) -> Result<Vec<UserRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM users WHERE discord_id IS NOT NULL ORDER BY id");
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The owner first, then everyone else by name.
pub fn list(conn: &Connection) -> Result<Vec<UserRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM users ORDER BY is_owner DESC, username");
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The new account's id, or `None` when the username is taken.
pub fn insert(conn: &Connection, user: &NewUser<'_>) -> Result<Option<i64>, StoreError> {
    let inserted = conn.execute(
        "INSERT INTO users (username, password_hash, is_owner, permissions, must_change_password, \
             password_expires_at, created_at, discord_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (username) DO NOTHING",
        params![
            user.username,
            user.password_hash,
            user.is_owner,
            user.permissions.to_blob(),
            user.must_change_password,
            user.password_expires_at.map(Utc),
            Utc(user.created_at),
            user.discord_id,
        ],
    )?;
    Ok((inserted == 1).then(|| conn.last_insert_rowid()))
}

/// Writes every field that changes over an account's life; the id, name, role and creation
/// date never do.
pub fn update(conn: &Connection, user: &UserRow) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE users SET password_hash = ?2, permissions = ?3, must_change_password = ?4,
             password_expires_at = ?5, auth_epoch = ?6, version = ?7, last_login_at = ?8
         WHERE id = ?1",
        params![
            user.id,
            user.password_hash,
            user.permissions.to_blob(),
            user.must_change_password,
            user.password_expires_at.map(Utc),
            user.auth_epoch,
            user.version,
            user.last_login_at.map(Utc),
        ],
    )?;
    Ok(())
}

pub fn set_language(conn: &Connection, id: i64, language: Language) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE users SET language = ?2 WHERE id = ?1",
        params![id, language.as_str()],
    )?;
    Ok(())
}

pub fn set_discord_two_factor(conn: &Connection, id: i64, on: bool) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE users SET discord_two_factor = ?2 WHERE id = ?1",
        params![id, on],
    )?;
    Ok(())
}

/// Has the account's own permissions hold on every server for `None`, else on `servers` alone.
pub fn set_servers(conn: &Connection, id: i64, servers: Option<&[String]>) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE users SET every_server = ?2 WHERE id = ?1",
        params![id, servers.is_none()],
    )?;
    conn.execute("DELETE FROM user_servers WHERE user_id = ?1", [id])?;
    let mut insert = conn.prepare("INSERT INTO user_servers (user_id, server_id) VALUES (?1, ?2)")?;
    for server in servers.unwrap_or_default() {
        insert.execute(params![id, server])?;
    }
    Ok(())
}

/// Deletes the account and, through the foreign key, its sessions.
pub fn delete(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM users WHERE id = ?1", [id])? == 1)
}

fn read(row: &Row<'_>) -> rusqlite::Result<UserRow> {
    let role_grants = grants(row.get::<_, Option<String>>(13)?.as_deref());
    Ok(UserRow {
        id: row.get(0)?,
        username: row.get(1)?,
        password_hash: row.get(2)?,
        is_owner: row.get(3)?,
        permissions: Permissions::from_blob(&row.get::<_, Vec<u8>>(4)?),
        servers: if row.get(16)? {
            None
        } else {
            Some(
                row.get::<_, Option<String>>(17)?
                    .map(|servers| servers.split(',').map(str::to_owned).collect())
                    .unwrap_or_default(),
            )
        },
        must_change_password: row.get(5)?,
        password_expires_at: row.get::<_, Option<Utc>>(6)?.map(|at| at.0),
        auth_epoch: row.get(7)?,
        version: row.get(8)?,
        created_at: row.get::<_, Utc>(9)?.0,
        last_login_at: row.get::<_, Option<Utc>>(10)?.map(|at| at.0),
        manual_roles: ids(row.get::<_, Option<String>>(11)?.as_deref()),
        discord_roles: ids(row.get::<_, Option<String>>(12)?.as_deref()),
        role_permissions: role_grants
            .iter()
            .fold(Permissions::NONE, |all, grant| all | grant.permissions),
        role_grants,
        discord_id: row.get(14)?,
        language: row
            .get::<_, Option<String>>(15)?
            .as_deref()
            .and_then(Language::from_name),
        two_factor: row.get(18)?,
        two_factor_required: row.get(19)?,
        discord_two_factor: row.get(20)?,
    })
}

/// Reads a `group_concat` of ids.
fn ids(list: Option<&str>) -> Vec<i64> {
    list.iter()
        .flat_map(|list| list.split(','))
        .filter_map(|id| id.parse().ok())
        .collect()
}

/// Reads the roles' `hex:servers`, where servers is `*` for every server or the ids joined by `+`.
fn grants(list: Option<&str>) -> Vec<Grant> {
    list.iter()
        .flat_map(|list| list.split(','))
        .filter_map(|grant| {
            let (hex, servers) = grant.split_once(':')?;
            let bytes: Vec<u8> = (0..hex.len() / 2)
                .filter_map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).ok())
                .collect();
            Some(Grant {
                permissions: Permissions::from_blob(&bytes),
                servers: (servers != "*").then(|| {
                    servers
                        .split('+')
                        .filter(|server| !server.is_empty())
                        .map(str::to_owned)
                        .collect()
                }),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;
    use crate::sessions::{self, NewSession};

    fn new_user(username: &str, permissions: Permissions) -> NewUser<'_> {
        NewUser {
            username,
            password_hash: "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNo",
            is_owner: false,
            permissions,
            must_change_password: true,
            password_expires_at: Some("2026-01-13T08:00:00Z".parse().unwrap()),
            created_at: "2026-01-10T08:00:00Z".parse().unwrap(),
            discord_id: None,
        }
    }

    #[test]
    fn permissions_round_trip_through_the_blob_column() {
        let conn = memory();
        let set = Permissions::USERS_MANAGE | Permissions::LOGS_DOWNLOAD | Permissions::DASHBOARD_VIEW;

        let id = insert(&conn, &new_user("ada", set)).unwrap().unwrap();

        let blob: Vec<u8> = conn
            .query_row("SELECT permissions FROM users WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(blob, [0x08, 0x81]);
        assert_eq!(get(&conn, id).unwrap().unwrap().permissions, set);
    }

    #[test]
    fn an_account_limited_to_servers_reads_back_with_them_and_a_removed_server_never_widens_it() {
        let conn = memory();
        crate::servers::insert(&conn, "test", "Test", "2026-01-10T08:00:00Z".parse().unwrap())
            .unwrap()
            .unwrap();
        let ada = insert(&conn, &new_user("ada", Permissions::CONSOLE_VIEW))
            .unwrap()
            .unwrap();
        assert_eq!(get(&conn, ada).unwrap().unwrap().servers, None);

        set_servers(&conn, ada, Some(&["default".to_owned(), "test".to_owned()])).unwrap();
        assert_eq!(
            get(&conn, ada).unwrap().unwrap().servers,
            Some(vec!["default".to_owned(), "test".to_owned()])
        );

        crate::servers::delete(&conn, "test").unwrap();
        assert_eq!(
            get(&conn, ada).unwrap().unwrap().servers,
            Some(vec!["default".to_owned()])
        );
        crate::servers::delete(&conn, "default").unwrap();
        assert_eq!(get(&conn, ada).unwrap().unwrap().servers, Some(Vec::new()));

        set_servers(&conn, ada, None).unwrap();
        assert_eq!(get(&conn, ada).unwrap().unwrap().servers, None);
    }

    #[test]
    fn unknown_bits_written_by_someone_else_are_dropped_on_read() {
        let conn = memory();
        let id = insert(&conn, &new_user("ada", Permissions::NONE))
            .unwrap()
            .unwrap();
        conn.execute(
            "UPDATE users SET permissions = x'800000000004' WHERE id = ?1",
            [id],
        )
        .unwrap();

        assert_eq!(
            get(&conn, id).unwrap().unwrap().permissions,
            Permissions::CONSOLE_WRITE | Permissions::CONSOLE_VIEW
        );
    }

    #[test]
    fn usernames_are_unique_whatever_their_case() {
        let conn = memory();
        assert!(none(&conn).unwrap());
        insert(&conn, &new_user("Ada", Permissions::NONE))
            .unwrap()
            .unwrap();

        assert_eq!(insert(&conn, &new_user("ADA", Permissions::NONE)).unwrap(), None);
        assert_eq!(find(&conn, "aDa").unwrap().unwrap().username, "Ada");
        assert!(!none(&conn).unwrap());
    }

    #[test]
    fn a_deleted_account_id_is_never_given_to_another_account() {
        let conn = memory();
        insert(&conn, &new_user("ada", Permissions::NONE))
            .unwrap()
            .unwrap();
        let grace = insert(&conn, &new_user("grace", Permissions::NONE))
            .unwrap()
            .unwrap();
        delete(&conn, grace).unwrap();

        let linus = insert(&conn, &new_user("linus", Permissions::NONE))
            .unwrap()
            .unwrap();

        assert!(linus > grace);
        assert_eq!(get(&conn, grace).unwrap(), None);
    }

    #[test]
    fn there_is_never_a_second_owner() {
        let conn = memory();
        let owner = NewUser {
            is_owner: true,
            ..new_user("ada", Permissions::NONE)
        };
        insert(&conn, &owner).unwrap().unwrap();

        let second = NewUser {
            username: "grace",
            ..owner
        };
        assert!(insert(&conn, &second).is_err());
    }

    #[test]
    fn deleting_a_user_deletes_their_sessions() {
        let conn = memory();
        let id = insert(&conn, &new_user("ada", Permissions::NONE))
            .unwrap()
            .unwrap();
        sessions::insert(
            &conn,
            &NewSession {
                user_id: id,
                token_hash: &[1; 32],
                key_hash: &[2; 32],
                auth_epoch: 0,
                created_at: "2026-01-10T08:00:00Z".parse().unwrap(),
                expires_at: "2026-01-17T08:00:00Z".parse().unwrap(),
                ip: Some("203.0.113.7"),
                user_agent: None,
            },
        )
        .unwrap();

        assert!(delete(&conn, id).unwrap());
        assert_eq!(sessions::find_by_token(&conn, &[1; 32]).unwrap(), None);
    }
}
