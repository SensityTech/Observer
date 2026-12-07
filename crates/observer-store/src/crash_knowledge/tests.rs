use super::*;
use crate::database::memory;
use crate::players::{Seen, record_seen};

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn write(conn: &mut Connection) -> i64 {
    let tx = conn.transaction().unwrap();
    let id = insert(
        &tx,
        &NewNote {
            key: KEY,
            origin: "server",
            note: "{}",
            author: "owner",
            written: at("2026-12-07T10:00:00Z"),
            edited_by: None,
            edited: None,
        },
    )
    .unwrap();
    tx.commit().unwrap();
    id
}

fn player(conn: &mut Connection) -> i64 {
    let tx = conn.transaction().unwrap();
    let (id, _) = record_seen(
        &tx,
        &Seen {
            server: "default",
            license: "license:0000000000000000000000000000000000000001",
            name: Some("Ada"),
            others: &[],
            at: at("2026-12-07T09:00:00Z"),
            pseudonym: [7; 16],
        },
    )
    .unwrap();
    tx.commit().unwrap();
    id
}

#[test]
fn an_edit_lands_only_on_the_version_it_was_made_from() {
    let mut conn = memory();
    let id = write(&mut conn);
    let tx = conn.transaction().unwrap();
    assert_eq!(
        update(&tx, id, 1, "{\"a\":1}", "staff", at("2026-12-07T11:00:00Z")).unwrap(),
        Some(2)
    );
    assert_eq!(
        update(&tx, id, 1, "{\"a\":2}", "other", at("2026-12-07T11:01:00Z")).unwrap(),
        None
    );
    tx.commit().unwrap();
    let row = note(&conn, id).unwrap().unwrap();
    assert_eq!(row.note, "{\"a\":1}");
    assert_eq!(row.edited_by.as_deref(), Some("staff"));
    assert_eq!(row.version, 2);
}

#[test]
fn deleting_an_entry_deletes_its_findings_and_forgetting_a_player_deletes_theirs() {
    let mut conn = memory();
    let id = write(&mut conn);
    let ada = player(&mut conn);
    let tx = conn.transaction().unwrap();
    add_finding(
        &tx,
        id,
        Some(ada),
        "The GPU driver was old",
        "staff",
        at("2026-12-07T12:00:00Z"),
    )
    .unwrap();
    add_finding(
        &tx,
        id,
        None,
        "Seen on two other players",
        "staff",
        at("2026-12-07T13:00:00Z"),
    )
    .unwrap();
    tx.commit().unwrap();
    assert_eq!(notes(&conn).unwrap()[0].findings, 2);
    assert_eq!(
        findings(&conn, "default", id).unwrap()[0].text,
        "Seen on two other players"
    );

    conn.execute("DELETE FROM player WHERE id = ?1", [ada]).unwrap();
    let left = findings(&conn, "default", id).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].player, None);

    let tx = conn.transaction().unwrap();
    assert_eq!(delete(&tx, id).unwrap().as_deref(), Some(KEY));
    tx.commit().unwrap();
    let count: i64 = conn
        .query_row("SELECT count(*) FROM crash_finding", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn a_finding_is_deleted_only_from_its_own_entry() {
    let mut conn = memory();
    let id = write(&mut conn);
    let tx = conn.transaction().unwrap();
    let finding = add_finding(&tx, id, None, "text", "staff", at("2026-12-07T12:00:00Z")).unwrap();
    assert!(!delete_finding(&tx, id + 1, finding).unwrap());
    assert!(delete_finding(&tx, id, finding).unwrap());
    tx.commit().unwrap();
}
