//! A hub's nodes, and a node's hub. The keys stored here are public: each side's private key lives
//! in a file of its own, outside the database and its backups.

use jiff::Timestamp;
use observer_domain::nodes::{NodeAuditEntry, NodeAuditFilter};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params, params_from_iter};
use serde_json::Value;

use crate::database::StoreError;
use crate::servers::Taken;
use crate::time::Utc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRow {
    pub id: String,
    pub name: String,
    pub public_key: Option<[u8; 32]>,
    pub pairing_expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub paired_at: Option<Timestamp>,
    pub last_seen_at: Option<Timestamp>,
    pub version: Option<String>,
    /// Its servers as it last said, as JSON.
    pub servers: String,
    pub audit_seq: i64,
    pub update_requested_at: Option<Timestamp>,
    /// The hub's account that asked.
    pub update_requested_by: Option<String>,
}

const COLUMNS: &str = "id, name, public_key, pairing_expires_at, created_at, paired_at, last_seen_at, version, \
                       servers, audit_seq, update_requested_at, update_requested_by";

pub fn list(conn: &Connection) -> Result<Vec<NodeRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM hub_nodes ORDER BY name, id");
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], read)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<NodeRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM hub_nodes WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], read).optional()?)
}

/// A node waiting for its pairing string, whose code hashes to `pairing`.
pub fn insert(
    conn: &Connection,
    id: &str,
    name: &str,
    pairing: [u8; 32],
    expires_at: Timestamp,
    created_at: Timestamp,
) -> Result<Result<(), Taken>, StoreError> {
    if get(conn, id)?.is_some() {
        return Ok(Err(Taken::Id));
    }
    let named: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM hub_nodes WHERE name = ?1)",
        [name],
        |row| row.get(0),
    )?;
    if named {
        return Ok(Err(Taken::Name));
    }
    conn.execute(
        "INSERT INTO hub_nodes (id, name, pairing_hash, pairing_expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, name, pairing, Utc(expires_at), Utc(created_at)],
    )?;
    Ok(Ok(()))
}

/// A new pairing string for the node: the one before no longer works.
pub fn renew_pairing(
    conn: &Connection,
    id: &str,
    pairing: [u8; 32],
    expires_at: Timestamp,
) -> Result<bool, StoreError> {
    let changed = conn.execute(
        "UPDATE hub_nodes SET pairing_hash = ?2, pairing_expires_at = ?3 WHERE id = ?1",
        params![id, pairing, Utc(expires_at)],
    )?;
    Ok(changed == 1)
}

/// The node whose pairing string's code hashes to `pairing`, whether it expired or not.
pub fn by_pairing(conn: &Connection, pairing: [u8; 32]) -> Result<Option<NodeRow>, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM hub_nodes WHERE pairing_hash = ?1");
    Ok(conn.query_row(&sql, [pairing], read).optional()?)
}

/// Pins the node's key and spends its pairing string. A key another node holds is refused.
pub fn pair(conn: &Connection, id: &str, key: [u8; 32], at: Timestamp) -> Result<bool, StoreError> {
    let held: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM hub_nodes WHERE public_key = ?1 AND id <> ?2)",
        params![key, id],
        |row| row.get(0),
    )?;
    if held {
        return Ok(false);
    }
    let changed = conn.execute(
        "UPDATE hub_nodes SET public_key = ?2, paired_at = ?3, pairing_hash = NULL, pairing_expires_at = NULL
         WHERE id = ?1",
        params![id, key, Utc(at)],
    )?;
    Ok(changed == 1)
}

/// What a node said as it connected, or since.
pub fn seen(
    conn: &Connection,
    id: &str,
    at: Timestamp,
    version: Option<&str>,
    servers: Option<&str>,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE hub_nodes SET last_seen_at = ?2, version = coalesce(?3, version), servers = coalesce(?4, servers)
         WHERE id = ?1",
        params![id, Utc(at), version, servers],
    )?;
    Ok(())
}

/// Forgets the node, its key and the audit entries it copied here, and takes its servers out of
/// the roles' and the accounts' lists, which never widens one to every server.
pub fn remove(conn: &Connection, id: &str) -> Result<bool, StoreError> {
    let removed = conn.execute("DELETE FROM hub_nodes WHERE id = ?1", [id])?;
    conn.execute("DELETE FROM hub_node_audit WHERE node_id = ?1", [id])?;
    let prefix = format!("{id}/");
    for table in ["role_servers", "user_servers"] {
        conn.execute(
            &format!("DELETE FROM {table} WHERE substr(server_id, 1, length(?1)) = ?1"),
            [&prefix],
        )?;
    }
    Ok(removed == 1)
}

/// One entry of a node's audit log, as the node sent it.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedEntry {
    pub seq: i64,
    pub at: Timestamp,
    pub actor_kind: String,
    pub actor_id: Option<i64>,
    pub actor_name: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub action: String,
    pub target: Option<String>,
    pub outcome: String,
    pub details: Value,
    pub server: Option<String>,
}

/// Keeps the entries that follow what is copied already, in order, and returns the highest entry
/// now copied with all below it. An entry already there is skipped.
pub fn copy_audit(
    conn: &Connection,
    node: &str,
    entries: &[CopiedEntry],
    received_at: Timestamp,
) -> Result<i64, StoreError> {
    let mut seq: i64 = conn.query_row("SELECT audit_seq FROM hub_nodes WHERE id = ?1", [node], |row| {
        row.get(0)
    })?;
    let mut statement = conn.prepare(
        "INSERT INTO hub_node_audit (node_id, seq, at, actor_kind, actor_id, actor_name, ip, user_agent, action,
             target, outcome, details, server, received_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
    )?;
    for entry in entries {
        if entry.seq <= seq {
            continue;
        }
        statement.execute(params![
            node,
            entry.seq,
            Utc(entry.at),
            entry.actor_kind,
            entry.actor_id,
            entry.actor_name,
            entry.ip,
            entry.user_agent,
            entry.action,
            entry.target,
            entry.outcome,
            entry.details.to_string(),
            entry.server,
            Utc(received_at),
        ])?;
        seq = entry.seq;
    }
    conn.execute(
        "UPDATE hub_nodes SET audit_seq = ?2 WHERE id = ?1",
        params![node, seq],
    )?;
    Ok(seq)
}

/// The node's entries copied here, oldest first.
pub fn copies(conn: &Connection, node: &str) -> Result<Vec<CopiedEntry>, StoreError> {
    let mut statement = conn.prepare(
        "SELECT seq, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target, outcome, details, server
         FROM hub_node_audit WHERE node_id = ?1 ORDER BY seq",
    )?;
    let rows = statement.query_map([node], |row| {
        let details: String = row.get(10)?;
        Ok(CopiedEntry {
            seq: row.get(0)?,
            at: row.get::<_, Utc>(1)?.0,
            actor_kind: row.get(2)?,
            actor_id: row.get(3)?,
            actor_name: row.get(4)?,
            ip: row.get(5)?,
            user_agent: row.get(6)?,
            action: row.get(7)?,
            target: row.get(8)?,
            outcome: row.get(9)?,
            details: serde_json::from_str(&details).unwrap_or(Value::Null),
            server: row.get(11)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every node's copied entries that `filter` keeps, latest first, from below the copy `before`.
pub fn audit_page(
    conn: &Connection,
    filter: &NodeAuditFilter,
    before: Option<i64>,
    limit: u32,
) -> Result<Vec<NodeAuditEntry>, StoreError> {
    let mut clauses = String::new();
    let mut values: Vec<Box<dyn ToSql>> = Vec::new();
    let mut add = |clause: &str, value: Box<dyn ToSql>| {
        values.push(value);
        clauses.push_str(" AND ");
        clauses.push_str(&clause.replace('?', &format!("?{}", values.len())));
    };
    if let Some(node) = &filter.node {
        add("node_id = ?", Box::new(node.clone()));
    }
    if let Some(server) = &filter.server {
        add("server = ?", Box::new(server.clone()));
    }
    if let Some(actor) = &filter.actor {
        add("actor_name = ? COLLATE NOCASE", Box::new(actor.clone()));
    }
    if let Some(action) = filter.action {
        add("action = ?", Box::new(action.as_str()));
    }
    if let Some(outcome) = filter.outcome {
        add("outcome = ?", Box::new(outcome.as_str()));
    }
    if let Some(from) = filter.from {
        add("at >= ?", Box::new(Utc(from)));
    }
    if let Some(to) = filter.to {
        add("at < ?", Box::new(Utc(to)));
    }
    if let Some(before) = before {
        add(
            "(at, rowid) < (SELECT b.at, b.rowid FROM hub_node_audit b WHERE b.rowid = ?)",
            Box::new(before),
        );
    }
    values.push(Box::new(limit));
    let sql = format!(
        "SELECT rowid, node_id, seq, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target, outcome,
             details, server, received_at
         FROM hub_node_audit WHERE 1{clauses} ORDER BY at DESC, rowid DESC LIMIT ?{}",
        values.len()
    );
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map(params_from_iter(values), |row| {
        let details: String = row.get(12)?;
        Ok(NodeAuditEntry {
            id: row.get(0)?,
            node: row.get(1)?,
            seq: row.get(2)?,
            at: row.get::<_, Utc>(3)?.0,
            actor_kind: row.get(4)?,
            actor_id: row.get(5)?,
            actor_name: row.get(6)?,
            ip: row.get(7)?,
            user_agent: row.get(8)?,
            action: row.get(9)?,
            target: row.get(10)?,
            outcome: row.get(11)?,
            details: serde_json::from_str(&details).unwrap_or(Value::Null),
            server: row.get(13)?,
            received_at: row.get::<_, Utc>(14)?.0,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn read(row: &Row<'_>) -> rusqlite::Result<NodeRow> {
    Ok(NodeRow {
        id: row.get(0)?,
        name: row.get(1)?,
        public_key: row.get(2)?,
        pairing_expires_at: row.get::<_, Option<Utc>>(3)?.map(|at| at.0),
        created_at: row.get::<_, Utc>(4)?.0,
        paired_at: row.get::<_, Option<Utc>>(5)?.map(|at| at.0),
        last_seen_at: row.get::<_, Option<Utc>>(6)?.map(|at| at.0),
        version: row.get(7)?,
        servers: row.get(8)?,
        audit_seq: row.get(9)?,
        update_requested_at: row.get::<_, Option<Utc>>(10)?.map(|at| at.0),
        update_requested_by: row.get(11)?,
    })
}

/// Asks the node to run the hub's version for the account `by`, or forgets the request with
/// `None`.
pub fn request_update(
    conn: &Connection,
    id: &str,
    asked: Option<(Timestamp, &str)>,
) -> Result<bool, StoreError> {
    let changed = conn.execute(
        "UPDATE hub_nodes SET update_requested_at = ?2, update_requested_by = ?3 WHERE id = ?1",
        params![id, asked.map(|(at, _)| Utc(at)), asked.map(|(_, by)| by)],
    )?;
    Ok(changed == 1)
}

/// The hub a node paired with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubRow {
    pub url: String,
    pub node_id: String,
    pub hub_key: [u8; 32],
    pub certificate: Option<[u8; 32]>,
    pub node_key: [u8; 32],
    pub paired_at: Timestamp,
    pub audit_acked: i64,
}

pub fn hub(conn: &Connection) -> Result<Option<HubRow>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT url, node_id, hub_key, certificate, node_key, paired_at, audit_acked FROM node_hub WHERE id = 1",
            [],
            |row| {
                Ok(HubRow {
                    url: row.get(0)?,
                    node_id: row.get(1)?,
                    hub_key: row.get(2)?,
                    certificate: row.get(3)?,
                    node_key: row.get(4)?,
                    paired_at: row.get::<_, Utc>(5)?.0,
                    audit_acked: row.get(6)?,
                })
            },
        )
        .optional()?)
}

/// Pairs with `hub`, in place of none. `audit_acked` is where the copy to the hub starts.
pub fn set_hub(conn: &Connection, hub: &HubRow) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO node_hub (id, url, node_id, hub_key, certificate, node_key, paired_at, audit_acked)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            hub.url,
            hub.node_id,
            hub.hub_key,
            hub.certificate,
            hub.node_key,
            Utc(hub.paired_at),
            hub.audit_acked
        ],
    )?;
    Ok(())
}

pub fn clear_hub(conn: &Connection) -> Result<bool, StoreError> {
    Ok(conn.execute("DELETE FROM node_hub WHERE id = 1", [])? == 1)
}

/// The hub acknowledged every entry up to `seq`; an older acknowledgement changes nothing.
pub fn acknowledge(conn: &Connection, seq: i64) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE node_hub SET audit_acked = max(audit_acked, ?1) WHERE id = 1",
        [seq],
    )?;
    Ok(())
}

/// The entries of this Observer's audit log its hub has not acknowledged.
pub fn pending_audit(conn: &Connection) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT count(*) FROM audit_log WHERE id > (SELECT audit_acked FROM node_hub WHERE id = 1)",
        [],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::database::memory;

    fn migrated() -> Connection {
        memory()
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn entry(seq: i64) -> CopiedEntry {
        CopiedEntry {
            seq,
            at: at("2026-12-07T10:00:00Z"),
            actor_kind: "hub".to_owned(),
            actor_id: Some(1),
            actor_name: Some("hub:ada".to_owned()),
            ip: None,
            user_agent: None,
            action: "server_started".to_owned(),
            target: None,
            outcome: "success".to_owned(),
            details: json!({}),
            server: Some("default".to_owned()),
        }
    }

    #[test]
    fn a_pairing_string_is_spent_once_its_node_pins_a_key() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        insert(&conn, "paris", "Paris", [7; 32], now, now)
            .unwrap()
            .unwrap();
        assert_eq!(by_pairing(&conn, [7; 32]).unwrap().unwrap().id, "paris");

        assert!(pair(&conn, "paris", [1; 32], now).unwrap());

        assert!(by_pairing(&conn, [7; 32]).unwrap().is_none());
        let node = get(&conn, "paris").unwrap().unwrap();
        assert_eq!(node.public_key, Some([1; 32]));
        assert_eq!(node.pairing_expires_at, None);
    }

    #[test]
    fn a_key_another_node_holds_is_refused() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        insert(&conn, "paris", "Paris", [7; 32], now, now)
            .unwrap()
            .unwrap();
        insert(&conn, "lyon", "Lyon", [8; 32], now, now).unwrap().unwrap();
        assert!(pair(&conn, "paris", [1; 32], now).unwrap());

        assert!(!pair(&conn, "lyon", [1; 32], now).unwrap());
    }

    #[test]
    fn an_id_or_a_name_taken_is_said() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        insert(&conn, "paris", "Paris", [7; 32], now, now)
            .unwrap()
            .unwrap();

        assert_eq!(
            insert(&conn, "paris", "Other", [8; 32], now, now).unwrap(),
            Err(Taken::Id)
        );
        assert_eq!(
            insert(&conn, "lyon", "PARIS", [8; 32], now, now).unwrap(),
            Err(Taken::Name)
        );
    }

    #[test]
    fn audit_copies_follow_on_skip_what_is_there_and_go_only_with_their_node() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        insert(&conn, "paris", "Paris", [7; 32], now, now)
            .unwrap()
            .unwrap();

        assert_eq!(copy_audit(&conn, "paris", &[entry(1), entry(2)], now).unwrap(), 2);
        assert_eq!(copy_audit(&conn, "paris", &[entry(2), entry(3)], now).unwrap(), 3);
        assert_eq!(copies(&conn, "paris").unwrap().len(), 3);

        let update = conn.execute("UPDATE hub_node_audit SET action = 'x'", []);
        assert!(update.unwrap_err().to_string().contains("append-only"));
        let delete = conn.execute("DELETE FROM hub_node_audit WHERE seq = 1", []);
        assert!(delete.unwrap_err().to_string().contains("only with their node"));

        assert!(remove(&conn, "paris").unwrap());
        assert_eq!(copies(&conn, "paris").unwrap(), []);
    }

    #[test]
    fn a_node_pairs_with_one_hub_and_its_acknowledgements_only_move_forward() {
        let conn = migrated();
        let hub_row = HubRow {
            url: "wss://hub.example:40131".to_owned(),
            node_id: "paris".to_owned(),
            hub_key: [2; 32],
            certificate: Some([3; 32]),
            node_key: [4; 32],
            paired_at: at("2026-12-07T10:00:00Z"),
            audit_acked: 10,
        };
        set_hub(&conn, &hub_row).unwrap();
        assert!(set_hub(&conn, &hub_row).is_err(), "one hub at most");

        acknowledge(&conn, 12).unwrap();
        acknowledge(&conn, 11).unwrap();
        assert_eq!(hub(&conn).unwrap().unwrap().audit_acked, 12);

        assert!(clear_hub(&conn).unwrap());
        assert!(hub(&conn).unwrap().is_none());
    }

    #[test]
    fn every_node_s_copies_read_latest_first_by_node_server_action_and_time_a_page_at_a_time() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        for node in ["paris", "lyon"] {
            let pairing = if node == "paris" { [1; 32] } else { [2; 32] };
            insert(&conn, node, &node.to_uppercase(), pairing, now, now)
                .unwrap()
                .unwrap();
        }
        let copied = |seq: i64, minute: u8, server: Option<&str>, action: &str| CopiedEntry {
            at: at(&format!("2026-12-07T10:{minute:02}:00Z")),
            server: server.map(str::to_owned),
            action: action.to_owned(),
            ..entry(seq)
        };
        copy_audit(
            &conn,
            "paris",
            &[
                copied(1, 1, Some("default"), "server_started"),
                copied(2, 5, None, "node_settings_changed"),
            ],
            now,
        )
        .unwrap();
        copy_audit(
            &conn,
            "lyon",
            &[copied(1, 3, Some("default"), "server_started")],
            now,
        )
        .unwrap();
        let read = |filter: NodeAuditFilter, before: Option<i64>| -> Vec<(String, i64)> {
            audit_page(&conn, &filter, before, 2)
                .unwrap()
                .into_iter()
                .map(|entry| (entry.node, entry.seq))
                .collect()
        };

        let first = audit_page(&conn, &NodeAuditFilter::default(), None, 2).unwrap();
        let next = read(NodeAuditFilter::default(), first.last().map(|entry| entry.id));

        let names = |entries: &[NodeAuditEntry]| -> Vec<(String, i64)> {
            entries
                .iter()
                .map(|entry| (entry.node.clone(), entry.seq))
                .collect()
        };
        assert_eq!(names(&first), [("paris".to_owned(), 2), ("lyon".to_owned(), 1)]);
        assert_eq!(next, [("paris".to_owned(), 1)]);
        let paris = NodeAuditFilter {
            node: Some("paris".to_owned()),
            server: Some("default".to_owned()),
            ..NodeAuditFilter::default()
        };
        assert_eq!(read(paris, None), [("paris".to_owned(), 1)]);
        let started = NodeAuditFilter {
            action: Some(observer_domain::audit::AuditAction::ServerStarted),
            from: Some(at("2026-12-07T10:02:00Z")),
            ..NodeAuditFilter::default()
        };
        assert_eq!(read(started, None), [("lyon".to_owned(), 1)]);
    }

    #[test]
    fn removing_a_node_takes_its_servers_out_of_the_lists_and_leaves_the_others() {
        let conn = migrated();
        let now = at("2026-12-07T10:00:00Z");
        insert(&conn, "paris", "Paris", [7; 32], now, now)
            .unwrap()
            .unwrap();
        conn.execute_batch(
            "INSERT INTO roles (id, name, created_at, every_server) VALUES (1, 'Staff', '2026-12-07T10:00:00Z', 0);
             INSERT INTO role_servers (role_id, server_id) VALUES
                 (1, 'paris/default'), (1, 'paris/*'), (1, 'parisien/default'), (1, 'default');",
        )
        .unwrap();

        assert!(remove(&conn, "paris").unwrap());

        let mut kept = conn
            .prepare("SELECT server_id FROM role_servers ORDER BY server_id")
            .unwrap();
        let kept: Vec<String> = kept
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(kept, ["default", "parisien/default"]);
    }
}
