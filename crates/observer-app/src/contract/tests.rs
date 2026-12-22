use observer_domain::allowlist::AllowlistStatus;
use observer_domain::maintenance::MaintenanceStatus;
use observer_domain::schedule::{NextRestart, OneOffRestart, RestartSource, ScheduleSettings};
use observer_fxserver::bridge::{FileChangeKind, HealthProblem};
use observer_fxserver::health::Problem;

use super::*;

const STARTED: i64 = 1_793_000_000_000;

fn status(state: State) -> Status {
    Status {
        state,
        generation: 2,
        pid: Some(4242),
        since_ms: STARTED + 30_000,
        problems: vec![Problem::HttpLate],
        started_ms: Some(STARTED),
        players: None,
        build: Some(26100),
        game_build: None,
        name: None,
        port: Some(30120),
        bridge: Some("sys_k3jx7qmw2pza".to_owned()),
        txadmin_events: Some(false),
        start: None,
        holders: Vec::new(),
        stop: None,
    }
}

fn at(millisecond: i64) -> Timestamp {
    Timestamp::from_millisecond(millisecond).unwrap()
}

fn schedule(next: Option<NextRestart>) -> ScheduleStatus {
    ScheduleStatus {
        settings: ScheduleSettings {
            warnings: vec![5, 30, 1, 15, 5],
            ..ScheduleSettings::default()
        },
        version: Some(1),
        zone: "Europe/Paris".to_owned(),
        next,
        upcoming: Vec::new(),
        one_off: None,
    }
}

fn admission(maintenance: bool, allowlist: bool) -> AdmissionStatus {
    AdmissionStatus {
        allowlist: AllowlistStatus {
            enabled: allowlist,
            waiting: 2,
            approved: 10,
        },
        maintenance: MaintenanceStatus {
            on: maintenance,
            since: Some(at(STARTED + 60_000)),
            by: Some("ada".to_owned()),
            passes: 3,
        },
    }
}

#[test]
fn the_bridge_is_told_nothing_while_the_server_is_not_up() {
    for state in [
        State::Stopped,
        State::Starting,
        State::Stopping,
        State::Hung,
        State::Crashed,
        State::CrashLoop,
    ] {
        assert_eq!(
            contract_state(&status(state), &schedule(None), &admission(false, false)),
            None,
            "{state:?}"
        );
    }
}

#[test]
fn the_state_says_the_server_s_health_its_next_restart_maintenance_and_the_allowlist() {
    let next = NextRestart {
        at: at(STARTED + 3_600_000),
        source: RestartSource::Schedule,
        by: Some("grace".to_owned()),
        delayed_from: Some(at(STARTED + 3_000_000)),
    };

    let state = contract_state(
        &status(State::Degraded),
        &schedule(Some(next)),
        &admission(true, true),
    )
    .unwrap();

    assert_eq!(
        state,
        ContractState {
            server: ServerHealth {
                state: HealthState::Degraded,
                since: STARTED + 30_000,
                started_at: STARTED,
                problems: vec![HealthProblem::HttpLate],
            },
            next_restart: Some(UpcomingRestart {
                at: STARTED + 3_600_000,
                reason: RestartSource::Schedule,
                warnings: vec![30, 15, 5, 1],
                by: Some("grace".to_owned()),
                delayed_from: Some(STARTED + 3_000_000),
                message: None,
            }),
            maintenance: MaintenanceState {
                on: true,
                at: Some(STARTED + 60_000),
                by: Some("ada".to_owned()),
            },
            allowlist: AllowlistState { on: true },
        }
    );
}

#[test]
fn the_next_restart_says_why_only_when_it_is_the_single_one_someone_gave_a_reason_for() {
    let next = |source| NextRestart {
        at: at(STARTED + 3_600_000),
        source,
        by: None,
        delayed_from: None,
    };
    let told = |source| {
        let mut schedule = schedule(Some(next(source)));
        schedule.one_off = Some(OneOffRestart {
            at: at(STARTED + 3_600_000),
            by: "ada".to_owned(),
            memory: None,
            replaces: None,
            message: Some("Garage update".to_owned()),
        });
        contract_state(&status(State::Online), &schedule, &admission(false, false))
            .unwrap()
            .next_restart
            .unwrap()
            .message
    };

    assert_eq!(told(RestartSource::OneOff).as_deref(), Some("Garage update"));
    assert_eq!(told(RestartSource::Schedule), None);
}

#[test]
fn an_online_server_has_no_problem_and_an_ended_maintenance_no_time_nor_author() {
    let state = contract_state(&status(State::Online), &schedule(None), &admission(false, false)).unwrap();

    assert_eq!(state.server.state, HealthState::Online);
    assert_eq!(state.server.problems, []);
    assert_eq!(state.next_restart, None);
    assert_eq!(
        state.maintenance,
        MaintenanceState {
            on: false,
            at: None,
            by: None,
        }
    );
    assert!(!state.allowlist.on);
}

fn commit(login: &str, path: &str, second: i64) -> FileChange {
    FileChange {
        server: "default".to_owned(),
        login: login.to_owned(),
        at: at(STARTED + second * 1000),
        change: FolderChange {
            kind: FileChangeKind::Written,
            path: path.split('/').map(str::to_owned).collect(),
            to: None,
        },
    }
}

#[test]
fn a_login_s_commits_go_out_once_it_is_quiet_or_after_the_longest_wait() {
    let origin = Instant::now();
    let mut batches = Batches::default();
    batches.add(commit("ada", "resources/chat/a.lua", 0), origin);
    batches.add(commit("+deploy", "resources/chat/b.lua", 0), origin);

    for second in 1..14 {
        let now = origin + Duration::from_secs(second);
        batches.add(commit("+deploy", "resources/chat/c.lua", 1), now);
        let logins: Vec<String> = batches.due(now).into_iter().map(|(login, _)| login).collect();
        let expected: &[&str] = if second == 3 { &["ada"] } else { &[] };
        assert_eq!(logins, expected, "{second}");
    }
    assert_eq!(batches.due_at(), Some(origin + LONGEST));
    let due = batches.due(origin + LONGEST);
    assert_eq!(due.len(), 1);
    let (login, batch) = &due[0];
    assert_eq!(login, "+deploy");
    assert_eq!(batch.changes.len(), 14);
    assert_eq!((batch.since, batch.at), (at(STARTED), at(STARTED + 1000)));
    assert_eq!(batches.due_at(), None);
}

#[test]
fn a_full_batch_goes_out_at_once() {
    let origin = Instant::now();
    let mut batches = Batches::default();

    for _ in 0..MOST_CHANGES {
        batches.add(commit("+deploy", "resources/chat/a.lua", 0), origin);
    }

    assert_eq!(batches.due_at(), Some(origin));
    assert_eq!(batches.due(origin)[0].1.changes.len(), MOST_CHANGES);
}
