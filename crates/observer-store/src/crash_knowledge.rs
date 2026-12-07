//! The crash knowledge base's entries and the findings the staff adds to them. An entry's words
//! and match are one JSON document the service writes and checks.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::database::StoreError;
use crate::time::Utc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRow {
    pub id: i64,
    pub key: String,
    /// `server` or `imported`.
    pub origin: String,
    pub note: String,
    pub author: String,
    pub written: Timestamp,
    pub edited_by: Option<String>,
    pub edited: Option<Timestamp>,
    pub version: i64,
    pub findings: i64,
}

/// What a new entry is written with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote<'a> {
    pub key: &'a str,
    pub origin: &'a str,
    pub note: &'a str,
    pub author: &'a str,
    pub written: Timestamp,
    pub edited_by: Option<&'a str>,
    pub edited: Option<Timestamp>,
}

const COLUMNS: &str = "n.id, n.key, n.origin, n.note, n.author, n.written, n.edited_by, n.edited, n.version,
     (SELECT count(*) FROM crash_finding f WHERE f.note = n.id)";

fn note_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<NoteRow> {
    Ok(NoteRow {
        id: row.get(0)?,
        key: row.get(1)?,
        origin: row.get(2)?,
        note: row.get(3)?,
        author: row.get(4)?,
        written: row.get::<_, Utc>(5)?.0,
        edited_by: row.get(6)?,
        edited: row.get::<_, Option<Utc>>(7)?.map(|at| at.0),
        version: row.get(8)?,
        findings: row.get(9)?,
    })
}

pub fn notes(conn: &Connection) -> Result<Vec<NoteRow>, StoreError> {
    let mut statement = conn.prepare_cached(&format!("SELECT {COLUMNS} FROM crash_note n ORDER BY n.id"))?;
    let rows = statement.query_map([], note_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn note(conn: &Connection, id: i64) -> Result<Option<NoteRow>, StoreError> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM crash_note n WHERE n.id = ?1"),
            [id],
            note_row,
        )
        .optional()?)
}

pub fn count(conn: &Connection) -> Result<i64, StoreError> {
    Ok(conn.query_row("SELECT count(*) FROM crash_note", [], |row| row.get(0))?)
}

pub fn insert(tx: &Transaction<'_>, note: &NewNote<'_>) -> Result<i64, StoreError> {
    tx.execute(
        "INSERT INTO crash_note (key, origin, note, author, written, edited_by, edited)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            note.key,
            note.origin,
            note.note,
            note.author,
            Utc(note.written),
            note.edited_by,
            note.edited.map(Utc),
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Rewrites an entry's words if it is still at `version`; its new version, or `None` when it moved
/// or is gone.
pub fn update(
    tx: &Transaction<'_>,
    id: i64,
    version: i64,
    note: &str,
    by: &str,
    at: Timestamp,
) -> Result<Option<i64>, StoreError> {
    Ok(tx
        .query_row(
            "UPDATE crash_note SET note = ?3, edited_by = ?4, edited = ?5, version = version + 1
             WHERE id = ?1 AND version = ?2 RETURNING version",
            params![id, version, note, by, Utc(at)],
            |row| row.get(0),
        )
        .optional()?)
}

/// Replaces an entry by a file's: its words, author and times, which the file gives.
pub fn replace(tx: &Transaction<'_>, id: i64, note: &NewNote<'_>) -> Result<(), StoreError> {
    tx.execute(
        "UPDATE crash_note SET key = ?2, origin = ?3, note = ?4, author = ?5, written = ?6,
             edited_by = ?7, edited = ?8, version = version + 1
         WHERE id = ?1",
        params![
            id,
            note.key,
            note.origin,
            note.note,
            note.author,
            Utc(note.written),
            note.edited_by,
            note.edited.map(Utc),
        ],
    )?;
    Ok(())
}

/// Deletes an entry and its findings; its key, or `None` when it was gone.
pub fn delete(tx: &Transaction<'_>, id: i64) -> Result<Option<String>, StoreError> {
    Ok(tx
        .query_row(
            "DELETE FROM crash_note WHERE id = ?1 RETURNING key",
            [id],
            |row| row.get(0),
        )
        .optional()?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingRow {
    pub id: i64,
    /// While it is a profile of the server that reads the finding.
    pub player: Option<i64>,
    /// The player's licence and latest name.
    pub license: Option<String>,
    pub name: Option<String>,
    pub text: String,
    pub by: String,
    pub at: Timestamp,
}

/// An entry's findings, newest first, as `server` reads them: the entries are shared, the profiles
/// are each server's.
pub fn findings(conn: &Connection, server: &str, note: i64) -> Result<Vec<FindingRow>, StoreError> {
    let mut statement = conn.prepare_cached(
        "SELECT f.id, CASE WHEN p.server_id = ?2 THEN f.player END, p.license, p.name, f.text, f.by, f.at
         FROM crash_finding f LEFT JOIN player p ON p.id = f.player
         WHERE f.note = ?1 ORDER BY f.at DESC, f.id DESC",
    )?;
    let rows = statement.query_map(params![note, server], |row| {
        Ok(FindingRow {
            id: row.get(0)?,
            player: row.get(1)?,
            license: row.get(2)?,
            name: row.get(3)?,
            text: row.get(4)?,
            by: row.get(5)?,
            at: row.get::<_, Utc>(6)?.0,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn add_finding(
    tx: &Transaction<'_>,
    note: i64,
    player: Option<i64>,
    text: &str,
    by: &str,
    at: Timestamp,
) -> Result<i64, StoreError> {
    tx.execute(
        "INSERT INTO crash_finding (note, player, text, by, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![note, player, text, by, Utc(at)],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Deletes a finding of the entry; whether there was one.
pub fn delete_finding(tx: &Transaction<'_>, note: i64, id: i64) -> Result<bool, StoreError> {
    Ok(tx.execute(
        "DELETE FROM crash_finding WHERE id = ?1 AND note = ?2",
        params![id, note],
    )? == 1)
}

/// Whether the server has the profile.
pub fn player_exists(conn: &Connection, server: &str, player: i64) -> Result<bool, StoreError> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM player WHERE id = ?1 AND server_id = ?2",
            params![player, server],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

#[cfg(test)]
mod tests;
