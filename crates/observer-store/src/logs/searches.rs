//! The Logs page's searches the staff keep, in the state: each an account's own, some shared.

use jiff::Timestamp;
use observer_domain::logs::LogView;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::database::StoreError;
use crate::time::Utc;

/// A search as kept, before it is shown to a caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRow {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub name: String,
    pub view: LogView,
    pub shared: bool,
    pub created_at: Timestamp,
}

const COLUMNS: &str = "s.id, s.user_id, u.username, s.name, s.view, s.shared, s.created_at";

/// The searches of `user_id`, then those the others share, each by name. Without a `user_id`, the
/// shared ones.
pub fn visible(conn: &Connection, user_id: Option<i64>) -> Result<Vec<SearchRow>, StoreError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM log_searches s JOIN users u ON u.id = s.user_id
         WHERE s.user_id = ?1 OR s.shared = 1
         ORDER BY s.user_id != ?1, s.name COLLATE NOCASE, s.id"
    );
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([user_id], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Option<SearchRow>, StoreError> {
    let sql =
        format!("SELECT {COLUMNS} FROM log_searches s JOIN users u ON u.id = s.user_id WHERE s.id = ?1");
    Ok(conn.query_row(&sql, [id], read).optional()?)
}

/// How many searches `user_id` keeps.
pub fn kept_by(conn: &Connection, user_id: i64) -> Result<usize, StoreError> {
    let count: i64 = conn.query_row(
        "SELECT count(*) FROM log_searches WHERE user_id = ?1",
        [user_id],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(usize::MAX))
}

pub fn insert(
    conn: &Connection,
    user_id: i64,
    name: &str,
    view: &LogView,
    shared: bool,
    now: Timestamp,
) -> Result<i64, StoreError> {
    conn.execute(
        "INSERT INTO log_searches (user_id, name, view, shared, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![user_id, name, json(view), shared, Utc(now)],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Whether the search was there to change.
pub fn update(
    conn: &Connection,
    id: i64,
    name: &str,
    view: &LogView,
    shared: bool,
) -> Result<bool, StoreError> {
    Ok(conn.execute(
        "UPDATE log_searches SET name = ?2, view = ?3, shared = ?4 WHERE id = ?1",
        params![id, name, json(view), shared],
    )? == 1)
}

/// Whether the search was there to delete.
pub fn delete(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM log_searches WHERE id = ?1", [id])? == 1)
}

fn read(row: &Row<'_>) -> rusqlite::Result<SearchRow> {
    Ok(SearchRow {
        id: row.get(0)?,
        user_id: row.get(1)?,
        username: row.get(2)?,
        name: row.get(3)?,
        // A view edited by hand that does not read shows every line rather than failing the list.
        view: serde_json::from_str(&row.get::<_, String>(4)?).unwrap_or_default(),
        shared: row.get(5)?,
        created_at: row.get::<_, Utc>(6)?.0,
    })
}

fn json(view: &LogView) -> String {
    serde_json::to_string(view).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use observer_domain::permissions::Permissions;

    use super::*;
    use crate::database::memory;
    use crate::users::{self, NewUser};

    fn at() -> Timestamp {
        "2026-12-07T12:00:00Z".parse().unwrap()
    }

    fn user(conn: &Connection, username: &str) -> i64 {
        users::insert(
            conn,
            &NewUser {
                username,
                password_hash: "",
                is_owner: false,
                permissions: Permissions::LOGS_VIEW,
                must_change_password: false,
                password_expires_at: None,
                created_at: at(),
                discord_id: Some(username),
            },
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn an_account_sees_its_searches_then_those_the_others_share() {
        let conn = memory();
        let ada = user(&conn, "ada");
        let grace = user(&conn, "grace");
        let view = LogView {
            channel: Some("bank".to_owned()),
            ..LogView::default()
        };
        insert(&conn, grace, "Shared by grace", &view, true, at()).unwrap();
        insert(&conn, grace, "Grace alone", &view, false, at()).unwrap();
        let mine = insert(&conn, ada, "zebra", &view, false, at()).unwrap();
        insert(&conn, ada, "Aimbots", &view, false, at()).unwrap();

        let names = |user_id: Option<i64>| -> Vec<String> {
            visible(&conn, user_id)
                .unwrap()
                .into_iter()
                .map(|row| row.name)
                .collect()
        };
        assert_eq!(names(Some(ada)), ["Aimbots", "zebra", "Shared by grace"]);
        assert_eq!(names(None), ["Shared by grace"]);
        assert_eq!(kept_by(&conn, ada).unwrap(), 2);
        assert_eq!(get(&conn, mine).unwrap().unwrap().view, view);

        assert!(update(&conn, mine, "Zebra", &LogView::default(), true).unwrap());
        let changed = get(&conn, mine).unwrap().unwrap();
        assert_eq!((changed.name.as_str(), changed.shared), ("Zebra", true));
        assert!(delete(&conn, mine).unwrap());
        assert!(!delete(&conn, mine).unwrap());

        conn.execute("DELETE FROM users WHERE id = ?1", [grace]).unwrap();
        assert_eq!(names(Some(ada)), ["Aimbots"], "an account's searches go with it");
    }
}
