use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::database::StoreError;
use crate::time::Utc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRow {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub version: i64,
    pub created_at: Timestamp,
}

/// What stopped an insert or a rename.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Id,
    Name,
}

const COLUMNS: &str = "id, name, position, version, created_at";

/// Every server, in the panel's order.
pub fn list(conn: &Connection) -> Result<Vec<ServerRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM servers ORDER BY position, id");
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<ServerRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM servers WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], read).optional()?)
}

/// Adds a server after the others.
pub fn insert(
    conn: &Connection,
    id: &str,
    name: &str,
    created_at: Timestamp,
) -> Result<Result<(), Taken>, StoreError> {
    if let Some(taken) = taken(conn, id, name, None)? {
        return Ok(Err(taken));
    }
    conn.execute(
        "INSERT INTO servers (id, name, position, created_at)
         VALUES (?1, ?2, (SELECT coalesce(max(position), -1) + 1 FROM servers), ?3)",
        params![id, name, Utc(created_at)],
    )?;
    Ok(Ok(()))
}

/// Gives the server its new name under the next version.
pub fn rename(
    conn: &Connection,
    id: &str,
    name: &str,
    version: i64,
) -> Result<Result<(), Taken>, StoreError> {
    if let Some(taken) = taken(conn, id, name, Some(id))? {
        return Ok(Err(taken));
    }
    conn.execute(
        "UPDATE servers SET name = ?2, version = ?3 WHERE id = ?1",
        params![id, name, version],
    )?;
    Ok(Ok(()))
}

/// Puts the servers in the order of `ids`, which names each of them once.
pub fn set_order(conn: &Connection, ids: &[String]) -> Result<(), StoreError> {
    let mut statement = conn.prepare("UPDATE servers SET position = ?2 WHERE id = ?1")?;
    for (position, id) in (0_i64..).zip(ids) {
        statement.execute(params![id, position])?;
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM servers WHERE id = ?1", [id])? == 1)
}

/// Whether another server than `except` already has the id or, whatever the case, the name.
fn taken(conn: &Connection, id: &str, name: &str, except: Option<&str>) -> Result<Option<Taken>, StoreError> {
    if except.is_none() && get(conn, id)?.is_some() {
        return Ok(Some(Taken::Id));
    }
    let name_taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM servers WHERE name = ?1 AND id IS NOT ?2)",
        params![name, except],
        |row| row.get(0),
    )?;
    Ok(name_taken.then_some(Taken::Name))
}

fn read(row: &Row<'_>) -> rusqlite::Result<ServerRow> {
    Ok(ServerRow {
        id: row.get(0)?,
        name: row.get(1)?,
        position: row.get(2)?,
        version: row.get(3)?,
        created_at: row.get::<_, Utc>(4)?.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::memory;

    fn at() -> Timestamp {
        "2026-12-07T08:00:00Z".parse().unwrap()
    }

    fn ids(conn: &Connection) -> Vec<String> {
        list(conn).unwrap().into_iter().map(|server| server.id).collect()
    }

    #[test]
    fn every_database_starts_with_the_default_server() {
        let conn = memory();
        let servers = list(&conn).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(
            (
                servers[0].id.as_str(),
                servers[0].name.as_str(),
                servers[0].version
            ),
            ("default", "Server", 1)
        );
    }

    #[test]
    fn a_server_goes_after_the_others_and_keeps_its_id_and_name_to_itself() {
        let conn = memory();
        insert(&conn, "los-santos", "Los Santos", at()).unwrap().unwrap();
        insert(&conn, "test", "Test", at()).unwrap().unwrap();

        assert_eq!(ids(&conn), ["default", "los-santos", "test"]);
        assert_eq!(insert(&conn, "test", "Another", at()).unwrap(), Err(Taken::Id));
        assert_eq!(
            insert(&conn, "other", "los santos", at()).unwrap(),
            Err(Taken::Name)
        );
        assert_eq!(get(&conn, "test").unwrap().unwrap().created_at, at());
    }

    #[test]
    fn a_rename_may_keep_its_own_name_but_not_take_another() {
        let conn = memory();
        insert(&conn, "test", "Test", at()).unwrap().unwrap();

        assert_eq!(rename(&conn, "test", "TEST", 2).unwrap(), Ok(()));
        assert_eq!(rename(&conn, "test", "server", 3).unwrap(), Err(Taken::Name));
        let test = get(&conn, "test").unwrap().unwrap();
        assert_eq!((test.name.as_str(), test.version), ("TEST", 2));
    }

    #[test]
    fn an_order_moves_every_server() {
        let conn = memory();
        insert(&conn, "a", "A", at()).unwrap().unwrap();
        insert(&conn, "b", "B", at()).unwrap().unwrap();

        set_order(&conn, &["b".to_owned(), "default".to_owned(), "a".to_owned()]).unwrap();

        assert_eq!(ids(&conn), ["b", "default", "a"]);
        assert!(delete(&conn, "b").unwrap());
        assert!(!delete(&conn, "b").unwrap());
    }

    #[test]
    fn the_schema_refuses_an_id_that_could_not_go_in_a_path() {
        let conn = memory();
        for id in ["", "A", "a/b", "-a", "a-", "a.b", &"a".repeat(33)] {
            assert!(
                conn.execute(
                    "INSERT INTO servers (id, name, position, created_at) VALUES (?1, ?1 || 'x', 9, 'a')",
                    [id],
                )
                .is_err(),
                "{id}"
            );
        }
    }
}
