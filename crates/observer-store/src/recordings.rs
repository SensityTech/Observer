//! Death recordings and the players marked for them: the rows only, the parts' files are the
//! service's.

use jiff::Timestamp;
use observer_domain::recordings::{
    Recording, RecordingMark, RecordingPlayer, RecordingRole, RecordingsSettings,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::database::StoreError;
use crate::settings;
use crate::time::Utc;

const SETTINGS: &str = "recordings.settings";

pub fn settings(conn: &Connection, server: &str) -> Result<RecordingsSettings, StoreError> {
    Ok(settings::get(conn, &settings::of_server(server, SETTINGS))?
        .and_then(|text| serde_json::from_str::<RecordingsSettings>(&text).ok())
        // A value edited by hand that the panel could not have saved falls back to the default.
        .filter(RecordingsSettings::is_valid)
        .unwrap_or_default())
}

pub fn save_settings(conn: &Connection, server: &str, saved: &RecordingsSettings) -> Result<(), StoreError> {
    let text = serde_json::to_string(saved).expect("numbers and booleans always serialise");
    settings::set(conn, &settings::of_server(server, SETTINGS), &text)
}

/// A recording about to be written, once its parts are on disk.
#[derive(Debug, Clone)]
pub struct NewRecording<'a> {
    pub id: &'a str,
    pub server: &'a str,
    pub at: Timestamp,
    pub victim_license: Option<&'a str>,
    pub victim_name: Option<&'a str>,
    pub killer_license: Option<&'a str>,
    pub killer_name: Option<&'a str>,
    pub cause: Option<&'a str>,
    pub seconds: u32,
    pub bytes: u64,
    pub parts: &'a [RecordingRole],
    pub complete: bool,
}

pub fn insert(tx: &Transaction<'_>, new: &NewRecording<'_>) -> Result<(), StoreError> {
    let parts: Vec<&str> = new.parts.iter().map(|role| role.as_str()).collect();
    tx.execute(
        "INSERT INTO recordings (id, server_id, at, victim_license, victim_name, killer_license,
             killer_name, cause, seconds, bytes, parts, kept, complete)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, ?12)",
        params![
            new.id,
            new.server,
            Utc(new.at),
            new.victim_license,
            new.victim_name,
            new.killer_license,
            new.killer_name,
            new.cause,
            new.seconds,
            i64::try_from(new.bytes).unwrap_or(i64::MAX),
            parts.join(","),
            new.complete,
        ],
    )?;
    Ok(())
}

const RECORDING: &str = "SELECT r.id, r.at, r.victim_license, coalesce(r.victim_name, v.name), v.id,
        r.killer_license, coalesce(r.killer_name, k.name), k.id, r.cause, r.seconds, r.bytes, r.parts,
        r.kept, r.complete
    FROM recordings r
    LEFT JOIN player v ON v.license = r.victim_license AND v.server_id = r.server_id
    LEFT JOIN player k ON k.license = r.killer_license AND k.server_id = r.server_id";

fn recording(row: &Row<'_>) -> rusqlite::Result<Recording> {
    let killer_license: Option<String> = row.get(5)?;
    let killer_name: Option<String> = row.get(6)?;
    let killer_player: Option<i64> = row.get(7)?;
    let parts: String = row.get(11)?;
    Ok(Recording {
        id: row.get(0)?,
        at: row.get::<_, Utc>(1)?.0,
        victim: RecordingPlayer {
            license: row.get(2)?,
            name: row.get(3)?,
            player: row.get(4)?,
        },
        killer: (killer_license.is_some() || killer_name.is_some()).then_some(RecordingPlayer {
            license: killer_license,
            name: killer_name,
            player: killer_player,
        }),
        cause: row.get(8)?,
        seconds: row.get(9)?,
        bytes: u64::try_from(row.get::<_, i64>(10)?).unwrap_or_default(),
        parts: parts.split(',').filter_map(RecordingRole::from_name).collect(),
        kept: row.get(12)?,
        complete: row.get(13)?,
    })
}

/// The server's recordings, newest first.
pub fn list(conn: &Connection, server: &str) -> Result<Vec<Recording>, StoreError> {
    let mut statement = conn.prepare(&format!(
        "{RECORDING} WHERE r.server_id = ?1 ORDER BY r.at DESC, r.id"
    ))?;
    let rows = statement.query_map([server], recording)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, server: &str, id: &str) -> Result<Option<Recording>, StoreError> {
    Ok(conn
        .query_row(
            &format!("{RECORDING} WHERE r.server_id = ?1 AND r.id = ?2"),
            [server, id],
            recording,
        )
        .optional()?)
}

/// What the server's recordings weigh on disk.
pub fn used_bytes(conn: &Connection, server: &str) -> Result<u64, StoreError> {
    let bytes: i64 = conn.query_row(
        "SELECT coalesce(sum(bytes), 0) FROM recordings WHERE server_id = ?1",
        [server],
        |row| row.get(0),
    )?;
    Ok(u64::try_from(bytes).unwrap_or_default())
}

/// Whether there was such a recording.
pub fn set_kept(tx: &Transaction<'_>, server: &str, id: &str, kept: bool) -> Result<bool, StoreError> {
    Ok(tx.execute(
        "UPDATE recordings SET kept = ?3 WHERE server_id = ?1 AND id = ?2",
        params![server, id, kept],
    )? == 1)
}

/// Whether there was such a recording.
pub fn delete(tx: &Transaction<'_>, server: &str, id: &str) -> Result<bool, StoreError> {
    Ok(tx.execute(
        "DELETE FROM recordings WHERE server_id = ?1 AND id = ?2",
        [server, id],
    )? == 1)
}

/// The ids of the oldest recordings not kept by hand that the server holds beyond `keep`, the
/// kept ones counted: those the retention removes.
pub fn beyond(conn: &Connection, server: &str, keep: u16) -> Result<Vec<String>, StoreError> {
    let mut statement = conn.prepare(
        "SELECT id FROM recordings WHERE server_id = ?1 AND kept = 0
         ORDER BY at DESC, id LIMIT -1 OFFSET (
             SELECT max(0, ?2 - count(*)) FROM recordings WHERE server_id = ?1 AND kept = 1
         )",
    )?;
    let rows = statement.query_map(params![server, keep], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// A mark about to be written.
#[derive(Debug, Clone)]
pub struct NewMark<'a> {
    pub server: &'a str,
    pub license: &'a str,
    pub by_user: Option<i64>,
    pub by_name: &'a str,
    pub at: Timestamp,
    pub note: Option<&'a str>,
}

/// Marks the player, or changes the note of their mark, which keeps who marked them and when.
pub fn set_mark(tx: &Transaction<'_>, mark: &NewMark<'_>) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO recording_marks (server_id, license, marked_by, marked_by_name, marked_at, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (server_id, license) DO UPDATE SET note = excluded.note",
        params![
            mark.server,
            mark.license,
            mark.by_user,
            mark.by_name,
            Utc(mark.at),
            mark.note
        ],
    )?;
    Ok(())
}

/// Whether the player was marked.
pub fn remove_mark(tx: &Transaction<'_>, server: &str, license: &str) -> Result<bool, StoreError> {
    Ok(tx.execute(
        "DELETE FROM recording_marks WHERE server_id = ?1 AND license = ?2",
        [server, license],
    )? == 1)
}

const MARK: &str = "SELECT m.license, p.name, p.id, m.marked_by_name, m.marked_at, m.note
    FROM recording_marks m LEFT JOIN player p ON p.license = m.license AND p.server_id = m.server_id";

fn mark(row: &Row<'_>) -> rusqlite::Result<RecordingMark> {
    Ok(RecordingMark {
        license: row.get(0)?,
        name: row.get(1)?,
        player: row.get(2)?,
        marked_by: row.get(3)?,
        marked_at: row.get::<_, Utc>(4)?.0,
        note: row.get(5)?,
    })
}

/// The server's marked players, latest marked first.
pub fn marks(conn: &Connection, server: &str) -> Result<Vec<RecordingMark>, StoreError> {
    let mut statement = conn.prepare(&format!(
        "{MARK} WHERE m.server_id = ?1 ORDER BY m.marked_at DESC, m.license"
    ))?;
    let rows = statement.query_map([server], mark)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn mark_of(conn: &Connection, server: &str, license: &str) -> Result<Option<RecordingMark>, StoreError> {
    Ok(conn
        .query_row(
            &format!("{MARK} WHERE m.server_id = ?1 AND m.license = ?2"),
            [server, license],
            mark,
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;

    const LICENSE: &str = "license:00000000000000000000000000000000000000a1";

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + second).unwrap()
    }

    fn add(conn: &mut Connection, server: &str, id: &str, second: i64) {
        let tx = conn.transaction().unwrap();
        insert(
            &tx,
            &NewRecording {
                id,
                server,
                at: at(second),
                victim_license: Some(LICENSE),
                victim_name: Some("Kaito"),
                killer_license: None,
                killer_name: None,
                cause: Some("453432689"),
                seconds: 120,
                bytes: 1000,
                parts: &[RecordingRole::Victim],
                complete: true,
            },
        )
        .unwrap();
        tx.commit().unwrap();
    }

    #[test]
    fn a_recording_comes_back_with_its_victim_s_profile() {
        let mut conn = memory();
        conn.execute(
            "INSERT INTO player (server_id, license, pseudonym, name, first_seen, last_seen)
             VALUES ('default', ?1, zeroblob(16), 'Kaito Sato', '2026-12-01T00:00:00.000Z', '2026-12-01T00:00:00.000Z')",
            [LICENSE],
        )
        .unwrap();
        add(&mut conn, "default", "a1", 0);

        let found = get(&conn, "default", "a1").unwrap().unwrap();
        assert_eq!(found.victim.name.as_deref(), Some("Kaito"));
        assert!(found.victim.player.is_some());
        assert_eq!(found.killer, None);
        assert_eq!(found.parts, [RecordingRole::Victim]);
        assert_eq!(found.cause.as_deref(), Some("453432689"));
        assert!(get(&conn, "other", "a1").unwrap().is_none());
        assert_eq!(used_bytes(&conn, "default").unwrap(), 1000);
    }

    #[test]
    fn the_retention_takes_the_oldest_not_kept_beyond_what_the_server_keeps() {
        let mut conn = memory();
        for (id, second) in [("a", 1), ("b", 2), ("c", 3), ("d", 4), ("e", 5)] {
            add(&mut conn, "default", id, second);
        }
        add(&mut conn, "other", "z", 0);
        let tx = conn.transaction().unwrap();
        assert!(set_kept(&tx, "default", "a", true).unwrap());
        tx.commit().unwrap();

        assert_eq!(beyond(&conn, "default", 3).unwrap(), ["c", "b"]);
        assert_eq!(beyond(&conn, "default", 5).unwrap(), Vec::<String>::new());
        assert_eq!(beyond(&conn, "other", 1).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_mark_keeps_who_set_it_when_its_note_changes() {
        let mut conn = memory();
        let tx = conn.transaction().unwrap();
        let mark = NewMark {
            server: "default",
            license: LICENSE,
            by_user: Some(1),
            by_name: "maxime",
            at: at(0),
            note: None,
        };
        set_mark(&tx, &mark).unwrap();
        set_mark(
            &tx,
            &NewMark {
                by_name: "hopper",
                at: at(9),
                note: Some("watch him"),
                ..mark
            },
        )
        .unwrap();
        tx.commit().unwrap();

        let found = mark_of(&conn, "default", LICENSE).unwrap().unwrap();
        assert_eq!(found.marked_by, "maxime");
        assert_eq!(found.marked_at, at(0));
        assert_eq!(found.note.as_deref(), Some("watch him"));
        assert_eq!(marks(&conn, "other").unwrap(), []);

        let tx = conn.transaction().unwrap();
        assert!(remove_mark(&tx, "default", LICENSE).unwrap());
        assert!(!remove_mark(&tx, "default", LICENSE).unwrap());
        tx.commit().unwrap();
        assert_eq!(marks(&conn, "default").unwrap(), []);
    }

    #[test]
    fn settings_come_back_as_saved_and_fall_back_to_the_default() {
        let conn = memory();
        assert_eq!(settings(&conn, "default").unwrap(), RecordingsSettings::default());
        let saved = RecordingsSettings {
            minutes: 5,
            keep: 10,
            killer: false,
        };
        save_settings(&conn, "default", &saved).unwrap();
        assert_eq!(settings(&conn, "default").unwrap(), saved);
        settings::set(&conn, SETTINGS, r#"{"minutes":9,"keep":100,"killer":true}"#).unwrap();
        assert_eq!(settings(&conn, "default").unwrap(), RecordingsSettings::default());
    }
}
