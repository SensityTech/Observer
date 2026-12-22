use std::net::SocketAddr;

use observer_domain::edition::Edition;
use observer_domain::schedule::ScheduleSettings;
use observer_store::metrics::runs::{self, StartCause};
use observer_store::metrics::sessions::NewSession;
use observer_store::scratch::Scratch;

use super::*;
use crate::{Accounts, MetricsSetup, PasswordCost, Running, Servers, Setup};

const ADA: &str = "license:0123456789abcdef0123456789abcdef01234567";
/// A run of an earlier Observer, and when its last sample was taken.
const EARLIER: RunKey = RunKey {
    observer_started: 1_761_900_000_000,
    generation: 1,
};
const LAST_SAMPLE_MS: i64 = 1_761_900_000_000 + 2 * 3_600_000;

/// Observer's databases in a temporary folder, with the services the players service stands on.
struct Lab {
    dir: Scratch,
    db: Database,
    metrics: Metrics,
    supervision: Supervision,
    _running: Running,
}

impl Lab {
    async fn new() -> Self {
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-10-31T10:00:00Z".parse().unwrap());
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let data_dir = dir.path().join("data");
        let (supervision, running) = Supervision::start(
            Setup {
                servers: Servers::new(db.clone(), clock.clone()),
                db: db.clone(),
                clock: clock.clone(),
                accounts,
                data_dir: data_dir.clone(),
                panel: SocketAddr::from(([127, 0, 0, 1], 41975)),
                artifacts: data_dir.join("artifacts"),
                console_logs: data_dir.join("logs/console"),
                log: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let metrics = Metrics::open(MetricsSetup {
            path: dir.path().join("metrics.sqlite3"),
            clock,
        })
        .await
        .unwrap();
        dir.closes(metrics.clone().close());
        Self {
            dir,
            db,
            metrics,
            supervision,
            _running: running,
        }
    }

    async fn players(&self) -> (Players, PlayersTask) {
        let status = ScheduleStatus {
            settings: ScheduleSettings::default(),
            version: None,
            zone: "Europe/Paris".to_owned(),
            next: None,
            upcoming: Vec::new(),
            one_off: None,
        };
        Players::start(PlayersSetup {
            db: self.db.clone(),
            metrics: self.metrics.clone(),
            clock: Clock::manual("2026-10-31T10:00:00Z".parse().unwrap()),
            supervision: self.supervision.clone(),
            schedule: watch::channel(status).1,
            data_dir: self.dir.path().join("data"),
            server_dir: self.dir.path().join("data"),
        })
        .await
        .unwrap()
    }

    /// Ada as a confirmed join wrote her, an hour into a run of an earlier Observer that died with
    /// her session open: the run was closed as lost at its last sample, her session was not.
    async fn left_open(&self) -> i64 {
        let at = Timestamp::from_millisecond(EARLIER.observer_started + 3_600_000).unwrap();
        let player = self
            .db
            .write(move |tx| -> Result<i64, StoreError> {
                let (player, _) = stored::record_seen(
                    tx,
                    &Seen {
                        server: "default",
                        license: ADA,
                        name: Some("Ada"),
                        others: &[],
                        at,
                        pseudonym: [7; 16],
                    },
                )?;
                stored::open_credit(tx, "default", [9; 16], player, at, 1)?;
                Ok(player)
            })
            .await
            .unwrap();
        self.metrics
            .database()
            .write(move |tx| -> Result<(), StoreError> {
                runs::start(tx, EARLIER, EARLIER.observer_started, StartCause::Requested)?;
                stored_sessions::insert(
                    tx,
                    &NewSession {
                        id: 1,
                        run: EARLIER,
                        net_id: 3,
                        joined_ms: Some(at.as_millisecond()),
                        seen_ms: at.as_millisecond(),
                    },
                )?;
                stored_sessions::attach(tx, 1, [7; 16], [9; 16])?;
                tx.execute(
                    "UPDATE server_run SET ended_ms = ?1, end_cause = 'lost'",
                    [LAST_SAMPLE_MS],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        player
    }

    async fn play_ms(&self, player: i64) -> Option<i64> {
        self.db
            .read(move |conn| stored::profile(conn, "default", player, ""))
            .await
            .unwrap()
            .map(|profile| profile.summary.play_ms)
    }
}

#[tokio::test]
async fn a_session_a_dead_observer_left_open_is_credited_once_and_closed_as_lost() {
    let lab = Lab::new().await;
    let player = lab.left_open().await;

    let (_, playing) = lab.players().await;
    playing.close().await;
    let credited = lab.play_ms(player).await;
    let (_, playing) = lab.players().await;
    playing.close().await;

    assert_eq!(credited, Some(3_600_000));
    assert_eq!(lab.play_ms(player).await, Some(3_600_000));
    let closed = lab
        .metrics
        .database()
        .read(|conn| {
            conn.query_row(
                "SELECT category, kind, ended_ms, length_ms, synthesized FROM player_session",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, bool>(4)?,
                    ))
                },
            )
            .map_err(StoreError::from)
        })
        .await
        .unwrap();
    assert_eq!(
        closed,
        (
            "unknown".to_owned(),
            "lost".to_owned(),
            LAST_SAMPLE_MS,
            3_600_000,
            true
        )
    );
    assert_eq!(
        lab.db
            .read(|conn| stored::open_records(conn, "default"))
            .await
            .unwrap(),
        []
    );
}

#[tokio::test]
async fn a_session_whose_credit_was_written_is_not_credited_again() {
    let lab = Lab::new().await;
    let player = lab.left_open().await;
    // Observer died between the two transactions: the state database credited and deleted the
    // record, the metrics database never closed the session.
    lab.db.write(|tx| stored::drop_record(tx, [9; 16])).await.unwrap();

    let (_, playing) = lab.players().await;
    playing.close().await;

    assert_eq!(lab.play_ms(player).await, Some(0));
    let open: i64 = lab
        .metrics
        .database()
        .read(|conn| {
            conn.query_row(
                "SELECT count(*) FROM player_session WHERE ended_ms IS NULL",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::from)
        })
        .await
        .unwrap();
    assert_eq!(open, 0);
}

#[tokio::test]
async fn a_record_is_not_credited_to_a_session_that_carries_another_key() {
    let lab = Lab::new().await;
    let player = lab.left_open().await;
    lab.metrics
        .database()
        .write(|tx| stored_sessions::attach(tx, 1, [7; 16], [8; 16]))
        .await
        .unwrap();

    let (_, playing) = lab.players().await;
    playing.close().await;

    assert_eq!(lab.play_ms(player).await, Some(0));
    assert_eq!(
        lab.db
            .read(|conn| stored::open_records(conn, "default"))
            .await
            .unwrap(),
        []
    );
}

#[test]
fn the_writes_of_a_run_never_recorded_are_set_aside_and_the_others_kept() {
    let lost = RunKey {
        generation: 2,
        ..EARLIER
    };
    let open = |id, run| {
        SessionWrite::Open(NewSession {
            id,
            run,
            net_id: 1,
            joined_ms: None,
            seen_ms: 0,
        })
    };
    let close = |id| SessionWrite::Close {
        closure: Closure {
            id,
            ended_ms: 0,
            length_ms: Some(0),
            category: DropCategory::Quit,
            kind: None,
            native: None,
            resource: None,
            crash_text: None,
            reason_text: None,
            loading: None,
            synthesized: false,
        },
        credit: None,
    };
    let mut later = Later {
        sessions: vec![open(1, lost), open(2, EARLIER), close(1), close(2)],
        attaches: vec![(1, [7; 16], [9; 16]), (2, [7; 16], [8; 16])],
        ..Later::default()
    };

    let set_aside = later.set_aside(lost);

    assert_eq!(set_aside, 1);
    assert_eq!(later.sessions, [open(2, EARLIER), close(2)]);
    assert_eq!(later.attaches, [(2, [7; 16], [8; 16])]);
    assert!(later.lost_runs.contains(&lost));
}

#[test]
fn a_run_is_written_with_its_spawn_so_a_start_stopped_or_restarted_before_it_writes_none() {
    const AT: i64 = 1_761_642_000_000;
    let run = |generation| RunKey {
        generation,
        ..EARLIER
    };
    let state = |generation, at_ms, to, cause| Event {
        at_ms,
        generation,
        kind: EventKind::State {
            from: State::Stopped,
            to,
            cause,
        },
    };
    let ada = || Cause::Requested { by: "ada".to_owned() };
    let restart = || Cause::Restart {
        by: "grace".to_owned(),
    };
    let spawned = Event {
        at_ms: AT + 20_000,
        generation: 3,
        kind: EventKind::Spawned {
            pid: 1,
            probe: "127.0.0.1:30120".parse().unwrap(),
            build: "builds/1".into(),
            launch: Box::new(observer_domain::launch::LaunchSettings {
                edition: Edition::FivemLegacy,
                data_path: "/srv/fivem".to_owned(),
                cfg_file: "server.cfg".to_owned(),
                onesync: observer_domain::launch::OneSync::On,
                auto_start: false,
                txadmin_events: false,
                extra_arguments: Vec::new(),
                hang_detection: true,
                hang_timeout_seconds: 360,
                stop_hold_seconds: 60,
            }),
        },
    };
    let mut later = Later::default();

    for event in [
        state(1, AT, State::Starting, ada()),
        state(1, AT + 1_000, State::Stopping, ada()),
        state(1, AT + 2_000, State::Stopped, ada()),
        state(2, AT + 10_000, State::Starting, ada()),
        state(2, AT + 11_000, State::Stopping, restart()),
        state(3, AT + 12_000, State::Starting, restart()),
    ] {
        later.follow(run(event.generation), &event);
    }
    let before_the_spawn = later.runs.clone();
    later.follow(run(3), &spawned);

    assert_eq!(before_the_spawn, []);
    assert_eq!(later.runs, [(run(3), AT + 12_000, StartCause::Restart)]);
    assert_eq!(later.starting, None);
}

#[tokio::test]
async fn a_forgotten_licence_a_restored_backup_brought_back_is_forgotten_again_at_start() {
    let lab = Lab::new().await;
    let (_, playing) = lab.players().await;
    playing.close().await;
    let player = lab.left_open().await;
    let key = lab
        .db
        .write(|tx| stored::fingerprint_key(tx, [0; 32]))
        .await
        .unwrap();
    let fingerprint = Fingerprints::new(key).license(ADA);
    fs::create_dir_all(lab.dir.path().join("data")).unwrap();
    append_forgotten(
        &lab.dir.path().join("data").join(FORGOTTEN_FILE),
        fingerprint,
        "2026-10-31T09:00:00Z".parse().unwrap(),
    )
    .unwrap();

    let (_, playing) = lab.players().await;
    playing.close().await;

    assert_eq!(lab.play_ms(player).await, None);
    let pseudonyms: i64 = lab
        .metrics
        .database()
        .read(|conn| {
            conn.query_row("SELECT count(player) FROM player_session", [], |row| row.get(0))
                .map_err(StoreError::from)
        })
        .await
        .unwrap();
    assert_eq!(pseudonyms, 0);
    assert_eq!(
        lab.db
            .read(|conn| stored::forgotten(conn, "default"))
            .await
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        [&fingerprint]
    );
}

#[test]
fn the_forgotten_file_reads_back_what_was_written_and_skips_what_it_cannot_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(FORGOTTEN_FILE);
    let at: Timestamp = "2026-10-31T09:00:00Z".parse().unwrap();

    append_forgotten(&file, [1; 16], at).unwrap();
    fs::write(&file, format!("{}garbage\n", fs::read_to_string(&file).unwrap())).unwrap();
    append_forgotten(&file, [2; 16], at).unwrap();

    assert_eq!(read_forgotten(&file).unwrap(), [([1; 16], at), ([2; 16], at)]);
    assert_eq!(read_forgotten(&dir.path().join("none")).unwrap(), []);
}

#[tokio::test]
async fn a_departure_names_its_player_by_the_last_label_the_resources_gave() {
    let lab = Lab::new().await;
    lab.left_open().await;
    let (players, _task) = lab.players().await;
    let label = |name: &str| PlayerLabel::clean(Some(name), Some("104"), Some("esx_identity")).unwrap();
    let unnamed = players.identities(vec![[7; 16]]).await.unwrap()[&[7; 16]].clone();
    for (hour, name) in [(9, "Ada Benali"), (10, "Ada Kovač")] {
        let at = format!("2026-10-31T{hour:02}:00:00Z").parse().unwrap();
        let label = label(name);
        lab.db
            .write(move |tx| stored::record_label(tx, "default", ADA, &label, at))
            .await
            .unwrap();
    }

    let named = players.identities(vec![[7; 16]]).await.unwrap()[&[7; 16]].clone();

    assert_eq!((unnamed.name.as_deref(), unnamed.label), (Some("Ada"), None));
    assert_eq!(
        (named.name.as_deref(), named.label),
        (Some("Ada"), Some(label("Ada Kovač")))
    );
}
