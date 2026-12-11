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

/// The tables that keep rows per server, those that others point at last.
const SERVER_TABLES: [&str; 30] = [
    "role_servers",
    "user_servers",
    "ban",
    "allowlist_approval",
    "allowlist_request",
    "maintenance_pass",
    "player_forgotten",
    "tool_changes",
    "tool_staged",
    "tool_runs",
    "tool_settings",
    "backup_runs",
    "backup_destinations",
    "backup_source_secrets",
    "backup_settings",
    "file_uploads",
    "file_groups",
    "schedule_plan",
    "schedule_settings",
    "artifact_state",
    "artifact_settings",
    "cfg_version",
    "launch_settings",
    "player_open_session",
    "player",
    "tree_process",
    "crash",
    "connection_seen",
    "recording_marks",
    "recordings",
];

/// Removes the server and everything the state database kept for it alone, its settings included.
/// Returns whether there was such a server.
pub fn delete(conn: &Connection, id: &str) -> Result<bool, StoreError> {
    for table in SERVER_TABLES {
        conn.execute(&format!("DELETE FROM {table} WHERE server_id = ?1"), [id])?;
    }
    conn.execute(
        "DELETE FROM settings WHERE key >= ?1 AND key < ?2",
        [format!("server:{id}:"), format!("server:{id};")],
    )?;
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
    }

    #[test]
    fn a_removal_reaches_every_table_that_keeps_rows_per_server() {
        let conn = memory();
        let mut statement = conn
            .prepare(
                "SELECT m.name FROM sqlite_master AS m, pragma_table_info(m.name) AS c
                 WHERE m.type = 'table' AND c.name = 'server_id' ORDER BY m.name",
            )
            .unwrap();
        let mut found: Vec<String> = statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        found.sort();
        let mut listed: Vec<String> = SERVER_TABLES.iter().map(|&table| table.to_owned()).collect();
        listed.sort();
        assert_eq!(found, listed);
    }

    #[test]
    fn a_removed_server_takes_its_rows_and_settings_and_leaves_the_others() {
        let conn = memory();
        insert(&conn, "test", "Test", at()).unwrap().unwrap();
        for server in ["default", "test"] {
            conn.execute(
                "INSERT INTO launch_settings (server_id, data_path, cfg_file, onesync, auto_start,
                     txadmin_events, extra_arguments, version, updated_at)
                 VALUES (?1, 'x', 'server.cfg', 'on', 0, 0, '[]', 1, 'a')",
                [server],
            )
            .unwrap();
            crate::settings::set(&conn, &crate::settings::of_server(server, "map.settings"), "{}").unwrap();
        }
        crate::settings::set(&conn, "server:test-2:map.settings", "{}").unwrap();

        assert!(delete(&conn, "test").unwrap());

        let launches: Vec<String> = conn
            .prepare("SELECT server_id FROM launch_settings")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(launches, ["default"]);
        let keys: Vec<String> = conn
            .prepare("SELECT key FROM settings WHERE key LIKE '%map.settings' ORDER BY key")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(keys, ["map.settings", "server:test-2:map.settings"]);
        assert_eq!(ids(&conn), ["default"]);
    }

    #[test]
    fn a_removed_server_takes_its_players_and_its_own_bans_and_leaves_the_bans_of_every_server() {
        let conn = memory();
        insert(&conn, "test", "Test", at()).unwrap().unwrap();
        conn.execute_batch(
            "INSERT INTO player (id, server_id, license, pseudonym, name, first_seen, last_seen)
                 VALUES (1, 'default', 'license:00000000000000000000000000000000000000a1', zeroblob(16), 'Ada', 'a', 'a'),
                        (2, 'test', 'license:00000000000000000000000000000000000000a1', zeroblob(16), 'Ada', 'a', 'a');
             INSERT INTO player_name (player, name, first_seen, last_seen) VALUES (2, 'Ada', 'a', 'a');
             INSERT INTO ban (code, server_id, player, reason, by_name, created_at)
                 VALUES ('EVRY-ONE1', NULL, 2, 'x', 'maxime', 'a'), ('TEST-ONE1', 'test', 2, 'x', 'maxime', 'a');",
        )
        .unwrap();

        assert!(delete(&conn, "test").unwrap());

        let players: Vec<i64> = conn
            .prepare("SELECT id FROM player")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(players, [1]);
        let names: i64 = conn
            .query_row("SELECT count(*) FROM player_name", [], |row| row.get(0))
            .unwrap();
        assert_eq!(names, 0);
        let bans: Vec<(String, Option<i64>)> = conn
            .prepare("SELECT code, player FROM ban")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(bans, [("EVRY-ONE1".to_owned(), None)]);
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
