//! The owner's LiveKit server. Its API secret is read and written only by the functions named for
//! it.

use jiff::Timestamp;
use observer_domain::backups::Secret;
use rusqlite::{Connection, OptionalExtension, params};

use crate::database::StoreError;
use crate::time::Utc;

/// The server, without its secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveKitRow {
    pub url: String,
    pub api_key: String,
    pub version: i64,
    pub updated_at: Timestamp,
}

pub fn get(conn: &Connection) -> Result<Option<LiveKitRow>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT url, api_key, version, updated_at FROM livekit_settings WHERE id = 1",
            [],
            |row| {
                Ok(LiveKitRow {
                    url: row.get(0)?,
                    api_key: row.get(1)?,
                    version: row.get(2)?,
                    updated_at: row.get::<_, Utc>(3)?.0,
                })
            },
        )
        .optional()?)
}

pub fn secret(conn: &Connection) -> Result<Option<Secret>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT api_secret FROM livekit_settings WHERE id = 1",
            [],
            |row| Ok(Secret::new(row.get::<_, String>(0)?)),
        )
        .optional()?)
}

/// Writes the server with its secret, the version included.
pub fn save(conn: &Connection, row: &LiveKitRow, secret: &Secret) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO livekit_settings (id, url, api_key, api_secret, version, updated_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET url = excluded.url, api_key = excluded.api_key,
             api_secret = excluded.api_secret, version = excluded.version, updated_at = excluded.updated_at",
        params![
            row.url,
            row.api_key,
            secret.expose(),
            row.version,
            Utc(row.updated_at)
        ],
    )?;
    Ok(())
}

/// Forgets the server and its secret.
pub fn clear(conn: &Connection) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM livekit_settings WHERE id = 1", [])? == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;

    fn row(version: i64) -> LiveKitRow {
        LiveKitRow {
            url: "wss://live.example.com".to_owned(),
            api_key: "APIkey".to_owned(),
            version,
            updated_at: "2026-01-10T08:00:00Z".parse().unwrap(),
        }
    }

    #[test]
    fn the_server_is_saved_once_and_its_secret_read_apart() {
        let conn = memory();
        assert_eq!(get(&conn).unwrap(), None);

        save(&conn, &row(1), &Secret::new("first")).unwrap();
        save(&conn, &row(2), &Secret::new("second")).unwrap();

        assert_eq!(get(&conn).unwrap(), Some(row(2)));
        assert_eq!(secret(&conn).unwrap().unwrap().expose(), "second");
        assert!(clear(&conn).unwrap());
        assert_eq!(secret(&conn).unwrap(), None);
        assert!(!clear(&conn).unwrap());
    }
}
