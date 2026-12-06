//! The owner's Discord application and the links between Observer's roles and the roles of the
//! community's Discord server. The client secret and the bot token are read and written only by
//! the functions named for them.

use jiff::Timestamp;
use observer_domain::backups::Secret;
use rusqlite::{Connection, OptionalExtension, params};

use crate::database::StoreError;
use crate::time::Utc;

/// The application, without its secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordRow {
    pub client_id: String,
    pub guild_id: String,
    pub panel_address: String,
    pub version: i64,
    pub updated_at: Timestamp,
}

/// What Observer authenticates to Discord with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordSecrets {
    pub client_secret: Secret,
    pub bot_token: Secret,
}

pub fn get(conn: &Connection) -> Result<Option<DiscordRow>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT client_id, guild_id, panel_address, version, updated_at FROM discord_settings WHERE id = 1",
            [],
            |row| {
                Ok(DiscordRow {
                    client_id: row.get(0)?,
                    guild_id: row.get(1)?,
                    panel_address: row.get(2)?,
                    version: row.get(3)?,
                    updated_at: row.get::<_, Utc>(4)?.0,
                })
            },
        )
        .optional()?)
}

pub fn secrets(conn: &Connection) -> Result<Option<DiscordSecrets>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT client_secret, bot_token FROM discord_settings WHERE id = 1",
            [],
            |row| {
                Ok(DiscordSecrets {
                    client_secret: Secret::new(row.get::<_, String>(0)?),
                    bot_token: Secret::new(row.get::<_, String>(1)?),
                })
            },
        )
        .optional()?)
}

/// Writes the application with its secrets, the version included.
pub fn save(conn: &Connection, row: &DiscordRow, secrets: &DiscordSecrets) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO discord_settings
             (id, client_id, guild_id, panel_address, client_secret, bot_token, version, updated_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET client_id = excluded.client_id, guild_id = excluded.guild_id,
             panel_address = excluded.panel_address, client_secret = excluded.client_secret,
             bot_token = excluded.bot_token, version = excluded.version, updated_at = excluded.updated_at",
        params![
            row.client_id,
            row.guild_id,
            row.panel_address,
            secrets.client_secret.expose(),
            secrets.bot_token.expose(),
            row.version,
            Utc(row.updated_at),
        ],
    )?;
    Ok(())
}

/// Forgets the application and its secrets. Links stay, for when it comes back.
pub fn clear(conn: &Connection) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM discord_settings WHERE id = 1", [])? == 1)
}

/// The Discord roles that give the role `role_id`, sorted.
pub fn links_of(conn: &Connection, role_id: i64) -> Result<Vec<String>, StoreError> {
    let mut statement = conn.prepare(
        "SELECT discord_role_id FROM role_discord_links WHERE role_id = ?1 ORDER BY discord_role_id",
    )?;
    let rows = statement.query_map([role_id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every link, as (Observer role, Discord role).
pub fn links(conn: &Connection) -> Result<Vec<(i64, String)>, StoreError> {
    let mut statement = conn.prepare(
        "SELECT role_id, discord_role_id FROM role_discord_links ORDER BY role_id, discord_role_id",
    )?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Replaces the Discord roles that give the role `role_id`.
pub fn set_links(conn: &Connection, role_id: i64, discord_roles: &[String]) -> Result<(), StoreError> {
    conn.execute("DELETE FROM role_discord_links WHERE role_id = ?1", [role_id])?;
    let mut insert = conn.prepare(
        "INSERT INTO role_discord_links (role_id, discord_role_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
    )?;
    for discord_role in discord_roles {
        insert.execute(params![role_id, discord_role])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;
    use crate::roles;

    fn at() -> Timestamp {
        "2026-01-10T08:00:00Z".parse().unwrap()
    }

    fn row(version: i64) -> DiscordRow {
        DiscordRow {
            client_id: "1100000000000000001".to_owned(),
            guild_id: "1200000000000000002".to_owned(),
            panel_address: "https://panel.example.com".to_owned(),
            version,
            updated_at: at(),
        }
    }

    #[test]
    fn the_application_is_saved_once_and_its_secrets_read_apart() {
        let conn = memory();
        assert_eq!(get(&conn).unwrap(), None);
        let stored = DiscordSecrets {
            client_secret: Secret::new("client secret"),
            bot_token: Secret::new("bot token"),
        };

        save(&conn, &row(1), &stored).unwrap();
        save(&conn, &row(2), &stored).unwrap();

        assert_eq!(get(&conn).unwrap(), Some(row(2)));
        assert_eq!(secrets(&conn).unwrap().unwrap().bot_token.expose(), "bot token");
        assert!(clear(&conn).unwrap());
        assert_eq!(secrets(&conn).unwrap(), None);
    }

    #[test]
    fn links_go_with_their_role() {
        let conn = memory();
        let staff = roles::insert(
            &conn,
            "Staff",
            observer_domain::permissions::Permissions::NONE,
            at(),
        )
        .unwrap()
        .unwrap();
        set_links(&conn, staff, &["30".to_owned(), "20".to_owned(), "20".to_owned()]).unwrap();

        assert_eq!(links_of(&conn, staff).unwrap(), ["20", "30"]);
        assert_eq!(
            links(&conn).unwrap(),
            [(staff, "20".to_owned()), (staff, "30".to_owned())]
        );
        roles::delete(&conn, staff).unwrap();
        assert_eq!(links(&conn).unwrap(), []);
    }
}
