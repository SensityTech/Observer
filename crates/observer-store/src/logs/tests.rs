use rusqlite_migration::Migrations;

use super::*;
use crate::database::memory;
use crate::scratch::Scratch;

fn database() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    Migrations::from_slice(MIGRATIONS).to_latest(&mut conn).unwrap();
    conn
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + seconds).unwrap()
}

fn line(seconds: i64, channel: &str, text: &str) -> NewLine {
    NewLine {
        at: at(seconds),
        channel: channel.to_owned(),
        event: None,
        text: text.to_owned(),
        fields: Vec::new(),
        level: LogLevel::Info,
        player: None,
        target: None,
        actor: None,
        resource: Some("bank".to_owned()),
        private: false,
    }
}

fn write(conn: &mut Connection, lines: Vec<NewLine>) -> Vec<LogLine> {
    let tx = conn.transaction().unwrap();
    let written = insert(&tx, lines).unwrap();
    tx.commit().unwrap();
    written
}

fn texts(lines: &[LogLine]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn migrations_are_valid() {
    Migrations::from_slice(MIGRATIONS).validate().unwrap();
}

#[test]
fn lines_come_back_newest_first_as_written() {
    let mut conn = database();
    let mut deposit = line(1, "bank", "Deposit of 500");
    deposit.fields = vec![LogField {
        key: "amount".to_owned(),
        value: "500".to_owned(),
    }];
    deposit.player = Some(LogPlayer {
        license: Some("license:abc".to_owned()),
        name: Some("Ada".to_owned()),
        server_id: Some(12),
        profile: None,
        label: Some("Buyer".to_owned()),
    });
    let mut joined = line(2, "observer.connections", "");
    joined.event = Some(LogEvent::Joined);
    joined.resource = None;

    let written = write(&mut conn, vec![deposit, joined]);
    let read = page(&conn, &LineFilter::default(), 10).unwrap();

    assert_eq!(read, written.into_iter().rev().collect::<Vec<_>>());
    assert_eq!(read[0].event, Some(LogEvent::Joined));
    assert_eq!(read[1].fields[0].value, "500");
    assert_eq!(read[1].player.as_ref().unwrap().server_id, Some(12));
    assert_eq!(latest_id(&conn).unwrap(), Some(read[0].id));
}

#[test]
fn a_search_finds_lines_by_the_starts_of_their_words_in_any_part() {
    let mut conn = database();
    let mut by_field = line(1, "bank", "Transfer");
    by_field.fields = vec![LogField {
        key: "to".to_owned(),
        value: "Grégoire Lambert".to_owned(),
    }];
    let mut by_player = line(2, "garage", "Car stored");
    by_player.resource = Some("garage".to_owned());
    by_player.player = Some(LogPlayer {
        name: Some("Ada Lovelace".to_owned()),
        ..LogPlayer::default()
    });
    write(
        &mut conn,
        vec![by_field, by_player, line(3, "bank", "Deposit of 500")],
    );

    let search = |words: &[&str]| {
        let filter = LineFilter {
            words: words.iter().map(|&word| word.to_owned()).collect(),
            ..LineFilter::default()
        };
        texts(&page(&conn, &filter, 10).unwrap())
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };

    assert_eq!(search(&["gregoire"]), ["Transfer"]);
    assert_eq!(search(&["lamb"]), ["Transfer"]);
    assert_eq!(search(&["love", "car"]), ["Car stored"]);
    assert_eq!(search(&["deposit", "500"]), ["Deposit of 500"]);
    assert_eq!(search(&["bank"]), ["Deposit of 500", "Transfer"]);
    assert_eq!(search(&["nobody"]), Vec::<String>::new());
}

#[test]
fn filters_narrow_by_channel_player_period_and_page() {
    let mut conn = database();
    let mut ada = line(10, "bank", "Ada's");
    ada.player = Some(LogPlayer {
        license: Some("license:ada".to_owned()),
        ..LogPlayer::default()
    });
    let written = write(
        &mut conn,
        vec![
            line(0, "bank", "first"),
            ada,
            line(20, "garage", "garage"),
            line(30, "bank", "last"),
        ],
    );

    let read = |filter: LineFilter, limit| texts(&page(&conn, &filter, limit).unwrap()).join(",");

    assert_eq!(
        read(
            LineFilter {
                channels: vec!["bank".to_owned()],
                ..LineFilter::default()
            },
            10
        ),
        "last,Ada's,first"
    );
    assert_eq!(
        read(
            LineFilter {
                license: Some("license:ada".to_owned()),
                ..LineFilter::default()
            },
            10
        ),
        "Ada's"
    );
    assert_eq!(
        read(
            LineFilter {
                from: Some(at(10)),
                to: Some(at(30)),
                ..LineFilter::default()
            },
            10
        ),
        "garage,Ada's"
    );
    assert_eq!(read(LineFilter::default(), 2), "last,garage");
    assert_eq!(
        read(
            LineFilter {
                before: Some(written[2].id),
                ..LineFilter::default()
            },
            2
        ),
        "Ada's,first"
    );
}

#[test]
fn a_period_is_read_newest_first_without_sorting_its_lines() {
    let mut conn = database();
    write(
        &mut conn,
        [0, 40, 15, 35, 20, 5, 25]
            .into_iter()
            .map(|seconds| line(seconds, "bank", &format!("at {seconds}")))
            .collect(),
    );
    let period = LineFilter {
        from: Some(at(10)),
        to: Some(at(30)),
        ..LineFilter::default()
    };

    assert_eq!(
        texts(&page(&conn, &period, 10).unwrap()),
        ["at 25", "at 20", "at 15"]
    );
    assert_eq!(texts(&page(&conn, &period, 2).unwrap()), ["at 25", "at 20"]);
    let (sql, values) = page_query(&period, 10);
    let plan: Vec<String> = conn
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .unwrap()
        .query_map(params_from_iter(values), |row| row.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(plan.iter().all(|step| !step.contains("TEMP B-TREE")), "{plan:?}");
}

#[test]
fn hiding_the_private_leaves_out_private_channels_and_lines_a_resource_made_private() {
    let mut conn = database();
    let mut secret = line(1, "bank", "secret");
    secret.private = true;
    write(
        &mut conn,
        vec![
            secret,
            line(2, "bank", "public"),
            line(3, "admin", "admin"),
            line(4, "observer.staff", "staff"),
        ],
    );

    let hidden = LineFilter {
        closed: vec!["admin".to_owned(), "observer.staff".to_owned()],
        hide_private_lines: true,
        ..LineFilter::default()
    };
    let closed_only = LineFilter {
        closed: vec!["admin".to_owned()],
        ..LineFilter::default()
    };

    assert_eq!(texts(&page(&conn, &hidden, 10).unwrap()), ["public"]);
    assert_eq!(
        texts(&page(&conn, &closed_only, 10).unwrap()),
        ["staff", "public", "secret"]
    );
    assert_eq!(page(&conn, &LineFilter::default(), 10).unwrap().len(), 4);
}

#[test]
fn channels_count_their_lines_until_the_retention_or_a_forgotten_player_takes_them() {
    let mut conn = database();
    let mut ada = line(5, "garage", "Ada's car");
    ada.player = Some(LogPlayer {
        license: Some("license:ada".to_owned()),
        ..LogPlayer::default()
    });
    write(
        &mut conn,
        vec![line(1, "bank", "old"), line(9, "bank", "new"), ada],
    );

    let listed = channels(&conn).unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|channel| (channel.name.as_str(), channel.lines, channel.last_at))
            .collect::<Vec<_>>(),
        [("bank", 2, Some(at(9))), ("garage", 1, Some(at(5)))]
    );

    let tx = conn.transaction().unwrap();
    assert_eq!(expire(&tx, "garage", at(5)).unwrap(), 0, "only what came before");
    assert_eq!(expire(&tx, "bank", at(2)).unwrap(), 1);
    assert_eq!(forget(&tx, "license:ada").unwrap(), 1);
    tx.commit().unwrap();

    assert_eq!(texts(&page(&conn, &LineFilter::default(), 10).unwrap()), ["new"]);
    assert_eq!(channels(&conn).unwrap().len(), 1);
    let search = LineFilter {
        words: vec!["ada".to_owned()],
        ..LineFilter::default()
    };
    assert_eq!(page(&conn, &search, 10).unwrap(), []);
    let words: i64 = conn
        .query_row("SELECT count(*) FROM line_words", [], |row| row.get(0))
        .unwrap();
    assert_eq!(words, 1);
}

#[test]
fn settings_come_back_as_saved_and_fall_back_to_the_default() {
    let conn = memory();

    assert_eq!(settings(&conn, "default").unwrap(), LogsSettings::default());
    let saved = LogsSettings {
        retention_days: 90,
        private_channels: vec!["admin".to_owned()],
        channels: Vec::new(),
        alerts: Vec::new(),
    };
    save_settings(&conn, "default", &saved).unwrap();
    assert_eq!(settings(&conn, "default").unwrap(), saved);
    settings::set(&conn, SETTINGS, r#"{"retentionDays":4,"privateChannels":[]}"#).unwrap();
    assert_eq!(settings(&conn, "default").unwrap(), LogsSettings::default());
}

#[tokio::test]
async fn the_file_opens_searches_and_shrinks_and_a_corrupt_one_is_set_aside() {
    let dir = Scratch::new();
    let path = dir.path().join("logs.sqlite3");
    std::fs::write(&path, vec![0x42; 8192]).unwrap();

    let db = LogsDatabase::open(&path).await.unwrap();
    assert_eq!(db.set_asides().len(), 1);

    db.write(|tx| insert(tx, vec![line(1, "bank", "Deposit")]))
        .await
        .unwrap();
    let found = db
        .read(|conn| {
            page(
                conn,
                &LineFilter {
                    words: vec!["depo".to_owned()],
                    closed: vec!["admin".to_owned()],
                    hide_private_lines: true,
                    ..LineFilter::default()
                },
                10,
            )
        })
        .await
        .unwrap();
    assert_eq!(texts(&found), ["Deposit"]);
    db.write(|tx| expire(tx, "bank", at(5))).await.unwrap();
    db.maintain(|conn| shrink(conn)).await.unwrap();
    db.close().await.unwrap();
}

#[test]
fn a_search_reads_only_the_lines_of_a_range() {
    let mut conn = database();
    let written = write(
        &mut conn,
        vec![
            line(1, "anticheat", "Aimbot suspected"),
            line(2, "anticheat", "Aimbot confirmed"),
            line(3, "bank", "Deposit"),
            line(4, "anticheat", "aimbot again"),
        ],
    );
    let ids: Vec<i64> = written.iter().map(|line| line.id).collect();

    assert_eq!(
        matching(&conn, &["aim".to_owned()], ids[1], ids[3]).unwrap(),
        [ids[1], ids[3]]
    );
    assert_eq!(
        matching(&conn, &["aimbot".to_owned(), "susp".to_owned()], ids[0], ids[3]).unwrap(),
        [ids[0]]
    );
}

#[test]
fn a_line_keeps_its_level_its_target_and_each_players_label() {
    let mut conn = database();
    let mut kill = line(1, "deaths", "Killed");
    kill.level = LogLevel::Error;
    kill.player = Some(LogPlayer {
        license: Some("license:ada".to_owned()),
        label: Some("Killer".to_owned()),
        ..LogPlayer::default()
    });
    kill.target = Some(LogPlayer {
        license: Some("license:bob".to_owned()),
        name: Some("Bob Marley".to_owned()),
        server_id: Some(4),
        label: Some("Victim".to_owned()),
        ..LogPlayer::default()
    });
    let mut sale = line(2, "shop", "Sold");
    sale.level = LogLevel::Success;
    write(&mut conn, vec![kill.clone(), sale, line(3, "shop", "Opened")]);

    let read = |conn: &Connection, filter: LineFilter| texts(&page(conn, &filter, 10).unwrap()).join(",");
    let all = page(&conn, &LineFilter::default(), 10).unwrap();
    assert_eq!(all[2].level, LogLevel::Error);
    assert_eq!(all[2].target, kill.target);
    assert_eq!(all[2].player.as_ref().unwrap().label.as_deref(), Some("Killer"));
    assert_eq!(all[1].level, LogLevel::Success);
    assert_eq!(all[0].target, None);

    assert_eq!(
        read(
            &conn,
            LineFilter {
                license: Some("license:bob".to_owned()),
                ..LineFilter::default()
            }
        ),
        "Killed"
    );
    assert_eq!(
        read(
            &conn,
            LineFilter {
                words: vec!["marl".to_owned()],
                ..LineFilter::default()
            }
        ),
        "Killed"
    );
    assert_eq!(
        read(
            &conn,
            LineFilter {
                levels: LogLevel::Warning.at_least(),
                ..LineFilter::default()
            }
        ),
        "Killed"
    );
    assert_eq!(
        read(
            &conn,
            LineFilter {
                levels: LogLevel::Info.at_least(),
                after: Some(all[2].id),
                ..LineFilter::default()
            }
        ),
        "Opened,Sold"
    );

    let tx = conn.transaction().unwrap();
    assert_eq!(forget(&tx, "license:bob").unwrap(), 1);
    tx.commit().unwrap();
    assert_eq!(read(&conn, LineFilter::default()), "Opened,Sold");
}
