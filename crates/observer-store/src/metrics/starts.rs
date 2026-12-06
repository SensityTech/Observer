//! How long each start of FXServer took for each resource, kept for the latest starts.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::database::StoreError;
use crate::metrics::runs::RunKey;

/// The starts whose times are kept.
pub const KEPT: i64 = 60;

/// One resource of a start: `ms` is `None` for one FXServer could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTime {
    pub resource: String,
    pub ms: Option<u64>,
}

/// A start whose times were written, with its run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredStart {
    /// The run's id in `server_run`.
    pub id: i64,
    pub started_ms: i64,
    pub spawned_ms: Option<i64>,
    pub ready_ms: Option<i64>,
    pub build: Option<u32>,
    pub start_cause: String,
    pub started: u32,
    pub failed: u32,
    /// The times of the resources started, added up.
    pub timed_ms: u64,
    /// The resource that took longest, and how long.
    pub slowest: Option<(String, u64)>,
    pub cut: bool,
}

/// Writes the times of `run`'s start, once: the first that comes is kept. A run that was not
/// written is left alone. The starts beyond the latest [`KEPT`] lose their times.
pub fn record(
    tx: &Transaction<'_>,
    run: RunKey,
    recorded_ms: i64,
    started: &[(String, u64)],
    failed: &[String],
    cut: bool,
) -> Result<bool, StoreError> {
    let id: Option<i64> = tx
        .query_row(
            "SELECT id FROM server_run WHERE observer_started = ?1 AND generation = ?2",
            params![run.observer_started, run.generation],
            |row| row.get(0),
        )
        .optional()?;
    let Some(id) = id else {
        return Ok(false);
    };
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO start_record (run, recorded_ms, cut) VALUES (?1, ?2, ?3)",
        params![id, recorded_ms, cut],
    )?;
    if inserted == 0 {
        return Ok(false);
    }
    let mut insert =
        tx.prepare_cached("INSERT INTO start_time (run, position, resource, ms) VALUES (?1, ?2, ?3, ?4)")?;
    let times = started
        .iter()
        .map(|(resource, ms)| (resource.as_str(), Some(i64::try_from(*ms).unwrap_or(i64::MAX))))
        .chain(failed.iter().map(|resource| (resource.as_str(), None)));
    for (position, (resource, ms)) in times.enumerate() {
        insert.execute(params![
            id,
            i64::try_from(position).unwrap_or(i64::MAX),
            resource,
            ms
        ])?;
    }
    tx.execute(
        "DELETE FROM start_time WHERE run NOT IN (SELECT run FROM start_record ORDER BY run DESC LIMIT ?1)",
        params![KEPT],
    )?;
    tx.execute(
        "DELETE FROM start_record WHERE run NOT IN (SELECT run FROM start_record ORDER BY run DESC LIMIT ?1)",
        params![KEPT],
    )?;
    Ok(true)
}

const SUMMARY: &str = "SELECT r.id, r.started_ms, r.spawned_ms, r.ready_ms, r.build, r.start_cause, s.cut, \
     (SELECT count(*) FROM start_time t WHERE t.run = r.id AND t.ms IS NOT NULL), \
     (SELECT count(*) FROM start_time t WHERE t.run = r.id AND t.ms IS NULL), \
     (SELECT coalesce(sum(t.ms), 0) FROM start_time t WHERE t.run = r.id), \
     (SELECT t.resource FROM start_time t WHERE t.run = r.id AND t.ms IS NOT NULL ORDER BY t.ms DESC, t.position LIMIT 1), \
     (SELECT max(t.ms) FROM start_time t WHERE t.run = r.id) \
     FROM start_record s JOIN server_run r ON r.id = s.run";

fn summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredStart> {
    let slowest: Option<String> = row.get(10)?;
    let slowest_ms: Option<i64> = row.get(11)?;
    let count = |at: usize| -> rusqlite::Result<u32> {
        Ok(u32::try_from(row.get::<_, i64>(at)?).unwrap_or(u32::MAX))
    };
    Ok(StoredStart {
        id: row.get(0)?,
        started_ms: row.get(1)?,
        spawned_ms: row.get(2)?,
        ready_ms: row.get(3)?,
        build: row.get(4)?,
        start_cause: row.get(5)?,
        cut: row.get(6)?,
        started: count(7)?,
        failed: count(8)?,
        timed_ms: u64::try_from(row.get::<_, i64>(9)?).unwrap_or(0),
        slowest: slowest.zip(slowest_ms.and_then(|ms| u64::try_from(ms).ok())),
    })
}

/// The starts whose times are kept, newest first.
pub fn list(conn: &Connection) -> Result<Vec<StoredStart>, StoreError> {
    let mut statement = conn.prepare_cached(&format!("{SUMMARY} ORDER BY r.id DESC"))?;
    let starts = statement.query_map([], summary)?.collect::<Result<Vec<_>, _>>()?;
    Ok(starts)
}

pub fn find(conn: &Connection, id: i64) -> Result<Option<StoredStart>, StoreError> {
    let mut statement = conn.prepare_cached(&format!("{SUMMARY} WHERE r.id = ?1"))?;
    Ok(statement.query_row(params![id], summary).optional()?)
}

/// The start kept just before `id`.
pub fn previous(conn: &Connection, id: i64) -> Result<Option<i64>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT max(run) FROM start_record WHERE run < ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

/// The resources of start `id`, started ones first in the order FXServer started them.
pub fn times(conn: &Connection, id: i64) -> Result<Vec<StoredTime>, StoreError> {
    let mut statement =
        conn.prepare_cached("SELECT resource, ms FROM start_time WHERE run = ?1 ORDER BY position")?;
    let times = statement
        .query_map(params![id], |row| {
            Ok(StoredTime {
                resource: row.get(0)?,
                ms: row
                    .get::<_, Option<i64>>(1)?
                    .and_then(|ms| u64::try_from(ms).ok()),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::memory;
    use crate::metrics::runs::{self, StartCause};

    const OBSERVER: i64 = 1_761_600_000_000;
    const T: i64 = 1_761_642_000_000;

    fn key(generation: u32) -> RunKey {
        RunKey {
            observer_started: OBSERVER,
            generation,
        }
    }

    fn started(times: &[(&str, u64)]) -> Vec<(String, u64)> {
        times.iter().map(|(name, ms)| ((*name).to_owned(), *ms)).collect()
    }

    #[test]
    fn a_starts_times_are_written_once_and_read_back_in_order_with_its_run() {
        let mut conn = memory();
        let tx = conn.transaction().unwrap();
        runs::start(&tx, key(1), T, StartCause::Requested).unwrap();
        runs::spawned(&tx, key(1), T + 2000).unwrap();
        runs::ready(&tx, key(1), T + 32_000).unwrap();
        runs::build(&tx, key(1), 35245).unwrap();
        let written = started(&[("chat", 300), ("garage", 9000), ("hud", 1200)]);
        assert!(record(&tx, key(1), T + 32_000, &written, &["broken".to_owned()], false).unwrap());
        assert!(
            !record(&tx, key(1), T + 40_000, &started(&[("late", 1)]), &[], false).unwrap(),
            "once"
        );
        assert!(
            !record(&tx, key(9), T, &written, &[], false).unwrap(),
            "a run never written"
        );
        tx.commit().unwrap();

        let list = list(&conn).unwrap();
        assert_eq!(list.len(), 1);
        let start = &list[0];
        assert_eq!(
            (start.started_ms, start.spawned_ms, start.ready_ms),
            (T, Some(T + 2000), Some(T + 32_000))
        );
        assert_eq!(
            (start.build, start.start_cause.as_str()),
            (Some(35245), "requested")
        );
        assert_eq!((start.started, start.failed, start.timed_ms), (3, 1, 10_500));
        assert_eq!(start.slowest, Some(("garage".to_owned(), 9000)));
        assert_eq!(find(&conn, start.id).unwrap().as_ref(), Some(start));
        let read: Vec<(String, Option<u64>)> = times(&conn, start.id)
            .unwrap()
            .into_iter()
            .map(|time| (time.resource, time.ms))
            .collect();
        assert_eq!(
            read,
            [
                ("chat".to_owned(), Some(300)),
                ("garage".to_owned(), Some(9000)),
                ("hud".to_owned(), Some(1200)),
                ("broken".to_owned(), None),
            ]
        );
        assert_eq!(previous(&conn, start.id).unwrap(), None);
    }

    #[test]
    fn only_the_latest_starts_keep_their_times_and_each_knows_the_one_before() {
        let mut conn = memory();
        let tx = conn.transaction().unwrap();
        let count = u32::try_from(KEPT).unwrap() + 3;
        for generation in 1..=count {
            let at = T + i64::from(generation) * 60_000;
            runs::start(&tx, key(generation), at, StartCause::Restart).unwrap();
            record(
                &tx,
                key(generation),
                at,
                &started(&[("chat", u64::from(generation))]),
                &[],
                false,
            )
            .unwrap();
        }
        tx.commit().unwrap();

        let list = list(&conn).unwrap();
        assert_eq!(list.len(), usize::try_from(KEPT).unwrap());
        let (newest, oldest) = (list[0].id, list[list.len() - 1].id);
        assert_eq!(previous(&conn, newest).unwrap(), Some(list[1].id));
        assert_eq!(previous(&conn, oldest).unwrap(), None, "the one before is gone");
        let kept: i64 = conn
            .query_row("SELECT count(DISTINCT run) FROM start_time", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept, KEPT);
    }
}
