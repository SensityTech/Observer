//! The log channels' own database, `logs.sqlite3`, and their settings in the state. The lines are
//! not Observer's state: a file that cannot be read is set aside and a new one started, and it is
//! never backed up.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use observer_domain::logs::{LogChannel, LogEvent, LogField, LogLine, LogPlayer, LogsSettings};
use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};
use rusqlite_migration::M;

use crate::database::StoreError;
use crate::settings;
use crate::side::{self, Beside, Shape};

const MIGRATIONS: &[M<'static>] = &[M::up(include_str!("../../migrations/logs/0001_logs.sql"))];

const SHAPE: Shape = Shape {
    name: "logs",
    migrations: MIGRATIONS,
    foreign_keys: false,
};

const SETTINGS: &str = "logs.settings";
/// Lines deleted per statement by the retention, so that writers wait little.
const DELETE_CHUNK: i64 = 5000;

/// The log channels' database. Clones share its connections.
#[derive(Clone)]
pub struct LogsDatabase {
    inner: Beside,
    path: PathBuf,
}

impl LogsDatabase {
    /// Opens or creates the database and migrates it. A corrupt file, or one a newer Observer
    /// wrote, is renamed `logs.sqlite3.set-aside-<time>` with its journal files, and a new one
    /// takes its place.
    pub async fn open(path: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let path = path.into();
        Ok(Self {
            inner: Beside::open(path.clone(), SHAPE).await?,
            path,
        })
    }

    pub async fn write<R, E, F>(&self, function: F) -> Result<R, E>
    where
        R: Send + 'static,
        E: From<StoreError> + Send + 'static,
        F: FnOnce(&Transaction<'_>) -> Result<R, E> + Send + 'static,
    {
        self.inner.write(function).await
    }

    /// Runs `function` on the writing connection outside a transaction: a vacuum, a checkpoint.
    pub async fn maintain<R, E, F>(&self, function: F) -> Result<R, E>
    where
        R: Send + 'static,
        E: From<StoreError> + Send + 'static,
        F: FnOnce(&mut Connection) -> Result<R, E> + Send + 'static,
    {
        self.inner.maintain(function).await
    }

    pub async fn read<R, E, F>(&self, function: F) -> Result<R, E>
    where
        R: Send + 'static,
        E: From<StoreError> + Send + 'static,
        F: FnOnce(&Connection) -> Result<R, E> + Send + 'static,
    {
        self.inner.read(function).await
    }

    pub fn set_asides(&self) -> Vec<PathBuf> {
        side::set_asides(&self.path)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn close(self) -> Result<(), StoreError> {
        self.inner.close().await
    }
}

/// A line to write, with what its search finds it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLine {
    pub at: Timestamp,
    pub channel: String,
    pub event: Option<LogEvent>,
    pub text: String,
    pub fields: Vec<LogField>,
    pub player: Option<LogPlayer>,
    pub actor: Option<String>,
    pub resource: Option<String>,
    pub private: bool,
}

impl NewLine {
    fn words(&self) -> String {
        let mut words = vec![self.channel.as_str(), self.text.as_str()];
        for field in &self.fields {
            words.push(&field.key);
            words.push(&field.value);
        }
        if let Some(player) = &self.player {
            words.extend(player.name.as_deref());
            words.extend(player.license.as_deref());
        }
        words.extend(self.actor.as_deref());
        words.extend(self.resource.as_deref());
        words.join(" ")
    }
}

/// Writes `lines` and returns them with their ids, in the same order.
pub fn insert(tx: &Transaction<'_>, lines: Vec<NewLine>) -> Result<Vec<LogLine>, StoreError> {
    let mut line_statement = tx.prepare_cached(
        "INSERT INTO line (at, channel, event, text, fields, license, player_name, server_id, actor,
                           resource, private)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    let mut words_statement = tx.prepare_cached("INSERT INTO line_words (rowid, words) VALUES (?1, ?2)")?;
    let mut channel_statement = tx.prepare_cached(
        "INSERT INTO channel (name, lines, last_at) VALUES (?1, 1, ?2)
         ON CONFLICT (name) DO UPDATE SET lines = lines + 1, last_at = max(last_at, excluded.last_at)",
    )?;
    let mut written = Vec::with_capacity(lines.len());
    for line in lines {
        let at = line.at.as_millisecond();
        let player = line.player.clone().unwrap_or_default();
        line_statement.execute(params![
            at,
            line.channel,
            line.event.as_ref().map(json),
            line.text,
            json(&line.fields),
            player.license,
            player.name,
            player.server_id,
            line.actor,
            line.resource,
            line.private,
        ])?;
        let id = tx.last_insert_rowid();
        words_statement.execute(params![id, line.words()])?;
        channel_statement.execute(params![line.channel, at])?;
        written.push(LogLine {
            id,
            at: line.at,
            channel: line.channel,
            event: line.event,
            text: line.text,
            fields: line.fields,
            player: line.player,
            actor: line.actor,
            resource: line.resource,
            private: line.private,
        });
    }
    Ok(written)
}

/// Which lines a page holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineFilter {
    /// None for every channel.
    pub channels: Vec<String>,
    pub license: Option<String>,
    /// Each must start a word of the line.
    pub words: Vec<String>,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub before: Option<i64>,
    /// Leaves out these channels and the lines their resource made private.
    pub hide_private: Option<Vec<String>>,
}

/// The lines `filter` keeps, newest first, `limit` at most.
pub fn page(conn: &Connection, filter: &LineFilter, limit: u32) -> Result<Vec<LogLine>, StoreError> {
    let (sql, values) = page_query(filter, limit);
    let mut statement = conn.prepare(&sql)?;
    let lines = statement
        .query_map(params_from_iter(values), line)?
        .collect::<Result<_, _>>()?;
    Ok(lines)
}

fn page_query(filter: &LineFilter, limit: u32) -> (String, Vec<Value>) {
    let mut sql = String::from(
        "SELECT id, at, channel, event, text, fields, license, player_name, server_id, actor, resource, private
         FROM line WHERE 1",
    );
    let mut values: Vec<Value> = Vec::new();
    let mut bind = |sql: &mut String, clause: &str, value: Value| {
        values.push(value);
        sql.push_str(&clause.replace('?', &format!("?{}", values.len())));
        values.len()
    };
    if !filter.channels.is_empty() {
        sql.push_str(" AND channel IN (");
        for (index, channel) in filter.channels.iter().enumerate() {
            bind(
                &mut sql,
                if index == 0 { "?" } else { ", ?" },
                Value::Text(channel.clone()),
            );
        }
        sql.push(')');
    }
    if let Some(license) = &filter.license {
        bind(&mut sql, " AND license = ?", Value::Text(license.clone()));
    }
    let narrowed = !filter.channels.is_empty() || filter.license.is_some();
    match (filter.from, filter.to) {
        // The period's lines lie between its smallest id and its largest, which the index on `at`
        // gives without reading a line; they are then read newest first down to the limit, rather
        // than all read and sorted (`+at` keeps SQLite off that index). A channel's or a player's
        // index already walks their lines newest first.
        (Some(from), Some(to)) if !narrowed => {
            let from = bind(&mut sql, " AND +at >= ?", Value::Integer(from.as_millisecond()));
            let to = bind(&mut sql, " AND +at < ?", Value::Integer(to.as_millisecond()));
            let period = format!("FROM line WHERE at >= ?{from} AND at < ?{to}");
            let _ = write!(
                sql,
                " AND id BETWEEN (SELECT min(id) {period}) AND (SELECT max(id) {period})"
            );
        }
        (from, to) => {
            if let Some(from) = from {
                bind(&mut sql, " AND at >= ?", Value::Integer(from.as_millisecond()));
            }
            if let Some(to) = to {
                bind(&mut sql, " AND at < ?", Value::Integer(to.as_millisecond()));
            }
        }
    }
    if let Some(before) = filter.before {
        bind(&mut sql, " AND id < ?", Value::Integer(before));
    }
    if let Some(hidden) = &filter.hide_private {
        sql.push_str(" AND private = 0");
        if !hidden.is_empty() {
            sql.push_str(" AND channel NOT IN (");
            for (index, channel) in hidden.iter().enumerate() {
                bind(
                    &mut sql,
                    if index == 0 { "?" } else { ", ?" },
                    Value::Text(channel.clone()),
                );
            }
            sql.push(')');
        }
    }
    if !filter.words.is_empty() {
        let terms: Vec<String> = filter.words.iter().map(|word| format!("\"{word}\"*")).collect();
        bind(
            &mut sql,
            " AND id IN (SELECT rowid FROM line_words WHERE line_words MATCH ?)",
            Value::Text(terms.join(" ")),
        );
    }
    bind(
        &mut sql,
        " ORDER BY id DESC LIMIT ?",
        Value::Integer(i64::from(limit)),
    );
    (sql, values)
}

fn line(row: &Row<'_>) -> rusqlite::Result<LogLine> {
    let license: Option<String> = row.get(6)?;
    let name: Option<String> = row.get(7)?;
    let server_id: Option<u32> = row.get(8)?;
    let player = (license.is_some() || name.is_some() || server_id.is_some()).then_some(LogPlayer {
        license,
        name,
        server_id,
        profile: None,
    });
    Ok(LogLine {
        id: row.get(0)?,
        at: Timestamp::from_millisecond(row.get(1)?).unwrap_or(Timestamp::UNIX_EPOCH),
        channel: row.get(2)?,
        event: row
            .get::<_, Option<String>>(3)?
            .and_then(|event| serde_json::from_str(&event).ok()),
        text: row.get(4)?,
        fields: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
        player,
        actor: row.get(9)?,
        resource: row.get(10)?,
        private: row.get(11)?,
    })
}

pub fn latest_id(conn: &Connection) -> Result<Option<i64>, StoreError> {
    Ok(conn.query_row("SELECT max(id) FROM line", [], |row| row.get(0))?)
}

/// Every channel that holds lines, by name, without its privacy, which the settings say.
pub fn channels(conn: &Connection) -> Result<Vec<LogChannel>, StoreError> {
    let mut statement = conn.prepare("SELECT name, lines, last_at FROM channel ORDER BY name")?;
    let channels = statement
        .query_map([], |row| {
            Ok(LogChannel {
                name: row.get(0)?,
                observer: false,
                private: false,
                lines: row.get::<_, i64>(1)?.try_into().unwrap_or(0),
                last_at: Timestamp::from_millisecond(row.get(2)?).ok(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(channels)
}

/// Deletes up to a chunk of the lines written before `before`; returns how many went.
pub fn expire(tx: &Transaction<'_>, before: Timestamp) -> Result<usize, StoreError> {
    let ids: Vec<i64> = {
        let mut statement = tx.prepare_cached("SELECT id FROM line WHERE at < ?1 ORDER BY at LIMIT ?2")?;
        statement
            .query_map(params![before.as_millisecond(), DELETE_CHUNK], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    delete(tx, &ids)?;
    Ok(ids.len())
}

/// Deletes every line about the player of `license`; returns how many went.
pub fn forget(tx: &Transaction<'_>, license: &str) -> Result<usize, StoreError> {
    let ids: Vec<i64> = {
        let mut statement = tx.prepare_cached("SELECT id FROM line WHERE license = ?1")?;
        statement
            .query_map([license], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    delete(tx, &ids)?;
    Ok(ids.len())
}

fn delete(tx: &Transaction<'_>, ids: &[i64]) -> Result<(), StoreError> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut words = tx.prepare_cached("DELETE FROM line_words WHERE rowid = ?1")?;
    let mut lines = tx.prepare_cached("DELETE FROM line WHERE id = ?1")?;
    for id in ids {
        words.execute([id])?;
        lines.execute([id])?;
    }
    tx.execute(
        "UPDATE channel SET lines = (SELECT count(*) FROM line WHERE line.channel = channel.name)",
        [],
    )?;
    tx.execute("DELETE FROM channel WHERE lines = 0", [])?;
    Ok(())
}

/// Gives the pages the retention freed back to the file system.
pub fn shrink(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch("PRAGMA incremental_vacuum; PRAGMA wal_checkpoint(TRUNCATE);")?;
    Ok(())
}

/// The settings, in the state database.
pub fn settings(conn: &Connection, server: &str) -> Result<LogsSettings, StoreError> {
    Ok(settings::get(conn, &settings::of_server(server, SETTINGS))?
        .and_then(|text| serde_json::from_str::<LogsSettings>(&text).ok())
        // A value edited by hand that the panel could not have saved falls back to the default.
        .filter(LogsSettings::is_valid)
        .unwrap_or_default())
}

pub fn save_settings(conn: &Connection, server: &str, saved: &LogsSettings) -> Result<(), StoreError> {
    settings::set(conn, &settings::of_server(server, SETTINGS), &json(saved))
}

/// A stored setting or value that has no reason to fail to serialise.
fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests;
