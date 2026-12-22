use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use observer_domain::audit::{ActorKind, AuditFilter, Outcome};
use observer_domain::findings::ConsoleRule;
use observer_domain::logs::{LogAlertRule, LogChannelSettings, LogEvent, LogLine, MAX_TEXT_CHARS};
use observer_fxserver::logs::{ReportedLine, ReportedPlayer};
use observer_fxserver::players::{Dropped, Joined, PlayerReportKind, Shown};
use observer_fxserver::supervisor::EventKind;
use observer_store::scratch::Scratch;
use serde_json::{Value, json};

use super::*;
use crate::{Accounts, Client, FeaturesSetup, PasswordCost, Running, Servers, Setup};

const LICENSE: &str = "license:0123456789abcdef0123456789abcdef01234567";

/// The state and the logs in a temporary folder, with a supervision that runs no server.
struct Lab {
    _dir: Scratch,
    db: Database,
    clock: Clock,
    logs: Logs,
    audit: AuditLog,
    sessions: watch::Sender<()>,
    _task: LogsTask,
    _running: Running,
}

impl Lab {
    async fn new() -> Self {
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-12-06T20:00:00Z".parse().unwrap());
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
                panel: SocketAddr::from(([127, 0, 0, 1], 41977)),
                artifacts: data_dir.join("artifacts"),
                console_logs: data_dir.join("logs/console"),
                log: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let features = Features::load(FeaturesSetup {
            db: db.clone(),
            clock: clock.clone(),
            host_off: BTreeSet::new(),
            sftp: None,
            hub: None,
            data_dir,
        })
        .await
        .unwrap();
        let audit = AuditLog::new(db.clone(), clock.clone());
        let logs_db = LogsDatabase::open(dir.path().join("logs.sqlite3")).await.unwrap();
        dir.closes(logs_db.clone().close());
        let (sessions, changes) = watch::channel(());
        let (logs, task) = Logs::start(LogsSetup {
            db: db.clone(),
            logs: logs_db,
            clock: clock.clone(),
            supervision,
            audit: audit.clone(),
            features,
            sessions: changes,
        })
        .await
        .unwrap();
        Self {
            _dir: dir,
            db,
            clock,
            logs,
            audit,
            sessions,
            _task: task,
            _running: running,
        }
    }

    fn writer(&self) -> Writer {
        Writer::new(self.logs.clone())
    }

    async fn all(&self) -> Vec<LogLine> {
        self.logs
            .page(LogQuery::default(), &LogReader::OWNER)
            .await
            .unwrap()
            .lines
    }

    /// An account of the staff holding `permissions` and a new role, which it is given.
    async fn staff(&self, permissions: Permissions) -> (Caller, i64) {
        let now = self.clock.now();
        let (user_id, role) = self
            .db
            .write(move |tx| -> Result<(i64, i64), StoreError> {
                let user_id = observer_store::users::insert(
                    tx,
                    &observer_store::users::NewUser {
                        username: "grace",
                        password_hash: "",
                        is_owner: false,
                        permissions,
                        must_change_password: false,
                        password_expires_at: None,
                        created_at: now,
                        discord_id: Some("1"),
                    },
                )?
                .unwrap_or_default();
                let role = roles::insert(tx, "Anticheat", Permissions::NONE, now)?.unwrap_or_default();
                Ok((user_id, role))
            })
            .await
            .unwrap();
        let mut staff = caller(permissions);
        staff.user_id = user_id;
        (staff, role)
    }

    /// An account of the staff and the role that opens the channel `anticheat`, which it does not
    /// hold yet, with a rule that raises an alert on an aimbot in any channel.
    async fn guarded(&self) -> (Caller, i64) {
        let (staff, role) = self.staff(Permissions::LOGS_VIEW).await;
        self.logs
            .change_settings(
                &caller(Permissions::all()),
                LogsSettings {
                    channels: vec![LogChannelSettings {
                        name: "anticheat".to_owned(),
                        retention_days: None,
                        roles: vec![role],
                    }],
                    alerts: vec![alert_rule(1, "Aimbot", "aimbot", None, false)],
                    ..LogsSettings::default()
                },
            )
            .await
            .unwrap();
        (staff, role)
    }

    /// Gives `role` to the account `user_id`, which changes its sessions.
    async fn give(&self, user_id: i64, role: i64) {
        self.db
            .write(move |tx| roles::set_held(tx, user_id, roles::Source::Manual, &[role]))
            .await
            .unwrap();
        self.sessions.send_replace(());
    }

    /// An aimbot in a channel open to everyone, then one in `anticheat`.
    async fn two_aimbots(&self) {
        let mut writer = self.writer();
        writer.reported(report(vec![
            reported("bank", "Aimbot suspected"),
            reported("anticheat", "Aimbot seen"),
        ]));
        writer.flush().await;
    }

    /// The texts of the page `caller` reads.
    async fn read_by(&self, caller: &Caller) -> Vec<String> {
        let reader = self.logs.reader(caller).await.unwrap();
        let page = self.logs.page(LogQuery::default(), &reader).await.unwrap();
        page.lines.into_iter().map(|line| line.text).collect()
    }
}

/// A reader who holds `permissions` and no role.
fn reader(permissions: Permissions) -> LogReader {
    LogReader {
        owner: false,
        private: permissions.contains(Permissions::LOGS_PRIVATE),
        roles: Vec::new(),
    }
}

/// The texts of the next batch `follower` gets.
async fn next_texts(follower: &mut LogFollower) -> Vec<String> {
    match follower.next().await {
        Some(Followed::Lines(batch)) => batch.lines.into_iter().map(|line| line.text).collect(),
        _ => panic!("no lines"),
    }
}

/// The name, the count and the newest line of each alert `follower` gets next.
async fn next_alerts(follower: &mut LogFollower) -> Vec<(String, u32, String)> {
    match follower.next().await {
        Some(Followed::Alerts(alerts)) => alerts
            .alerts
            .into_iter()
            .map(|alert| (alert.name, alert.count, alert.line.text))
            .collect(),
        _ => panic!("no alerts"),
    }
}

fn caller(permissions: Permissions) -> Caller {
    Caller {
        session_id: 1,
        user_id: 1,
        username: "ada".to_owned(),
        is_owner: false,
        permissions,
        must_change_password: false,
        discord: false,
        two_factor: false,
        must_set_up_two_factor: false,
        reauthenticated_at: None,
        client: Client {
            ip: IpAddr::from([127, 0, 0, 1]),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    }
}

/// A user of the hub, through it, whose account there has the number `user_id`.
fn from_hub(user_id: i64, owner: bool) -> Caller {
    Caller::relayed(
        user_id,
        "hopper",
        owner,
        Permissions::LOGS_VIEW,
        Some("default"),
        None,
        Client::new(IpAddr::from([127, 0, 0, 1]), None),
    )
    .on("default")
}

/// A rule that reads every channel and tells the staff who read the lines it matched.
fn alert_rule(id: u32, name: &str, search: &str, level: Option<LogLevel>, finding: bool) -> LogAlertRule {
    LogAlertRule {
        id,
        name: name.to_owned(),
        enabled: true,
        channels: Vec::new(),
        search: search.to_owned(),
        level,
        notify: true,
        finding,
    }
}

fn reported(channel: &str, text: &str) -> ReportedLine {
    ReportedLine {
        channel: channel.to_owned(),
        text: text.to_owned(),
        resource: Some("sensity".to_owned()),
        ..ReportedLine::default()
    }
}

fn report(lines: Vec<ReportedLine>) -> LogReport {
    LogReport {
        generation: 1,
        at_ms: 1_796_587_200_000,
        lines,
        dropped: Vec::new(),
    }
}

fn player_report(generation: u32, kind: PlayerReportKind) -> PlayerReport {
    PlayerReport {
        generation,
        at_ms: 0,
        received: Instant::now(),
        kind,
    }
}

fn joined(net_id: u32, name: &str) -> PlayerReportKind {
    PlayerReportKind::Join(Joined {
        net_id,
        timer_ms: None,
        shown: Shown {
            identifiers: vec!["steam:110000100000000".to_owned(), LICENSE.to_owned()],
            name: Some(name.to_owned()),
            ..Shown::default()
        },
    })
}

fn left(net_id: u32) -> PlayerReportKind {
    PlayerReportKind::Drop(Dropped {
        net_id,
        timer_ms: None,
        reason: "Exiting".to_owned(),
        // The bridge, which drops the players the staff kicks, under the name drawn for the start.
        resource: Some(observer_fxserver::bridge::draw_name().unwrap()),
        category: None,
        ped: None,
    })
}

fn entry(action: AuditAction, actor_kind: ActorKind, target: Option<&str>, details: Value) -> AuditEntry {
    AuditEntry {
        id: 1,
        at: "2026-12-06T20:00:00Z".parse().unwrap(),
        actor_kind,
        actor_id: Some(1),
        actor_name: Some("ada".to_owned()),
        ip: Some("127.0.0.1".to_owned()),
        user_agent: None,
        action,
        target: target.map(str::to_owned),
        outcome: Outcome::Success,
        details,
        server: None,
    }
}

fn value<'a>(line: &'a NewLine, key: &str) -> Option<&'a str> {
    line.fields
        .iter()
        .find(|field| field.key == key)
        .map(|field| field.value.as_str())
}

#[tokio::test]
async fn a_resources_lines_are_written_within_the_limits_and_odd_ones_dropped() {
    let lab = Lab::new().await;
    let mut writer = lab.writer();
    let mut deposit = reported("bank", &format!("  Deposit\u{7}\n{}", "x".repeat(MAX_TEXT_CHARS)));
    deposit.fields = vec![
        ("amount".to_owned(), "500".to_owned()),
        ("\u{1}".to_owned(), "no key".to_owned()),
    ];
    deposit.player = Some(ReportedPlayer {
        server_id: Some(12),
        license: Some(LICENSE.to_owned()),
        name: Some("Ada".to_owned()),
        label: Some(format!("  Buyer{}", "y".repeat(40))),
    });
    deposit.target = Some(ReportedPlayer {
        license: Some("license:not hex".to_owned()),
        ..ReportedPlayer::default()
    });
    deposit.level = Some("warning".to_owned());
    deposit.private = true;

    writer.reported(report(vec![
        deposit,
        reported("observer.bans", "posing as Observer"),
        reported("Bank", "capitals"),
        reported("garage", "   "),
    ]));
    writer.flush().await;

    let lines = lab.all().await;
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line.channel, "bank");
    assert!(line.text.starts_with("Deposit\nxxx"));
    assert_eq!(line.text.chars().count(), MAX_TEXT_CHARS);
    assert_eq!(line.fields.len(), 1);
    assert_eq!(line.resource.as_deref(), Some("sensity"));
    assert!(line.private);
    let player = line.player.as_ref().unwrap();
    assert_eq!(
        (player.server_id, player.license.as_deref()),
        (Some(12), Some(LICENSE))
    );
    assert_eq!(
        player.label.as_deref().map(|label| label.chars().count()),
        Some(32)
    );
    assert!(player.label.as_deref().unwrap().starts_with("Buyery"));
    assert_eq!(
        line.target, None,
        "a target named by nothing that holds is left out"
    );
    assert_eq!(line.level, LogLevel::Warning);
}

#[tokio::test]
async fn a_level_observer_does_not_know_reads_as_information() {
    let lab = Lab::new().await;
    let mut writer = lab.writer();
    let mut odd = reported("bank", "Deposit");
    odd.level = Some("critical".to_owned());

    writer.reported(report(vec![odd]));
    writer.flush().await;

    assert_eq!(lab.all().await[0].level, LogLevel::Info);
}

#[tokio::test]
async fn a_resource_writing_past_the_budget_loses_the_lines_beyond_it() {
    let lab = Lab::new().await;
    let mut writer = lab.writer();
    writer.rate = Rate::new(0.0, 3.0);

    writer.reported(report((0..5).map(|n| reported("bank", &n.to_string())).collect()));
    writer.flush().await;

    assert_eq!(lab.all().await.len(), 3);
}

#[test]
fn a_player_who_leaves_is_named_as_they_joined_within_their_run() {
    let mut observed = Observed::default();
    let at = Timestamp::UNIX_EPOCH;

    let join = observed.player(&player_report(1, joined(4, "Ada")), at).unwrap();
    let leave = observed.player(&player_report(1, left(4)), at).unwrap();
    observed.player(&player_report(1, joined(5, "Bob")), at);
    let other_run = observed.player(&player_report(2, left(5)), at).unwrap();

    assert_eq!(join.channel, "observer.connections");
    assert_eq!(join.event, Some(LogEvent::Joined));
    assert_eq!(leave.event, Some(LogEvent::Left));
    assert_eq!(value(&leave, "reason"), Some("Exiting"));
    assert_eq!(value(&leave, "resource"), None);
    let player = leave.player.unwrap();
    assert_eq!(player.name.as_deref(), Some("Ada"));
    assert_eq!(player.license.as_deref(), Some(LICENSE));
    let unknown = other_run.player.unwrap();
    assert_eq!((unknown.name, unknown.server_id), (None, Some(5)));
}

#[test]
fn audit_entries_go_to_the_channel_of_what_they_record() {
    let ban = observed::audit(&entry(
        AuditAction::PlayerBanned,
        ActorKind::User,
        Some("ABCD-1234"),
        json!({
            "license": LICENSE, "reason": "cheating", "minutes": 60, "player": 3, "identifiers": 5,
            "tokens": 13, "dropped": false,
        }),
    ))
    .unwrap();
    assert_eq!(ban.channel, "observer.bans");
    assert_eq!(ban.actor.as_deref(), Some("ada"));
    assert_eq!(ban.player.as_ref().unwrap().license.as_deref(), Some(LICENSE));
    assert_eq!(value(&ban, "target"), Some("ABCD-1234"));
    assert_eq!(value(&ban, "minutes"), Some("60"));
    for counted in ["license", "player", "identifiers", "tokens", "dropped"] {
        assert_eq!(value(&ban, counted), None, "{counted}");
    }

    let kick = observed::audit(&entry(
        AuditAction::PlayerKicked,
        ActorKind::User,
        Some("Ada"),
        json!({ "serverId": 7, "license": LICENSE, "reason": "afk" }),
    ))
    .unwrap();
    assert_eq!(kick.channel, "observer.kicks");
    let player = kick.player.as_ref().unwrap();
    assert_eq!((player.name.as_deref(), player.server_id), (Some("Ada"), Some(7)));
    assert_eq!(value(&kick, "target"), None);

    let command = |kind| {
        observed::audit(&entry(
            AuditAction::ConsoleCommandSent,
            kind,
            Some("default"),
            json!({ "command": "say hello" }),
        ))
    };
    let typed = command(ActorKind::User).unwrap();
    assert_eq!(typed.channel, "observer.console");
    assert_eq!(value(&typed, "target"), None);
    assert_eq!(value(&typed, "command"), Some("say hello"));
    let settings = |kind| observed::audit(&entry(AuditAction::BansSettingsChanged, kind, None, json!({})));
    assert_eq!(settings(ActorKind::User).unwrap().channel, "observer.staff");
    assert!(settings(ActorKind::System).is_none());
    assert!(
        observed::audit(&entry(
            AuditAction::LoginFailed,
            ActorKind::Anonymous,
            None,
            json!({})
        ))
        .is_none()
    );
    let again = entry(
        AuditAction::Reauthenticated,
        ActorKind::User,
        Some("ada"),
        json!({}),
    );
    assert!(observed::audit(&again).is_none());
}

#[test]
fn a_server_s_channels_show_its_own_entries_and_observer_s_not_another_server_s() {
    let on = |server: Option<&str>| AuditEntry {
        server: server.map(str::to_owned),
        ..entry(AuditAction::ServerStarted, ActorKind::User, None, json!({}))
    };

    assert!(observed::concerns(&on(Some("default")), "default"));
    assert!(observed::concerns(&on(None), "default"));
    assert!(observed::concerns(&on(None), "test"));
    assert!(!observed::concerns(&on(Some("test")), "default"));
}

#[test]
fn every_clothing_entry_goes_to_the_clothing_channel_whoever_did_it() {
    for (action, kind) in [
        (AuditAction::ClothingProjectEdited, ActorKind::User),
        (AuditAction::ClothingDeployed, ActorKind::System),
        (AuditAction::ClothingRolledBack, ActorKind::System),
        (AuditAction::ClothingBuilt, ActorKind::System),
        (AuditAction::ClothingProjectDeleted, ActorKind::User),
    ] {
        let line = observed::audit(&entry(action, kind, Some("clothes"), json!({ "version": 3 }))).unwrap();
        assert_eq!(line.channel, "observer.clothing", "{action:?}");
        assert_eq!(value(&line, "target"), Some("clothes"));
        assert_eq!(value(&line, "version"), Some("3"));
    }
}

#[test]
fn a_crash_a_hang_and_a_start_that_answers_reach_the_server_channel() {
    let at = Timestamp::UNIX_EPOCH;
    let event = |kind| Event {
        at_ms: 0,
        generation: 1,
        kind,
    };
    let crashed = observed::server(
        &event(EventKind::Exited {
            code: Some(1),
            signal: None,
            description: "exit code 1".to_owned(),
            expected: false,
        }),
        at,
    )
    .unwrap();
    assert_eq!(
        (crashed.channel.as_str(), crashed.event.clone()),
        ("observer.server", Some(LogEvent::Crashed))
    );
    assert_eq!(value(&crashed, "description"), Some("exit code 1"));

    let stopped = event(EventKind::Exited {
        code: Some(0),
        signal: None,
        description: String::new(),
        expected: true,
    });
    assert!(observed::server(&stopped, at).is_none());
}

#[tokio::test]
async fn private_lines_reach_only_who_sees_the_private_channels() {
    let lab = Lab::new().await;
    lab.logs
        .change_settings(
            &caller(Permissions::all()),
            LogsSettings {
                private_channels: vec!["admin".to_owned()],
                ..LogsSettings::default()
            },
        )
        .await
        .unwrap();
    let all_permissions = caller(Permissions::all());
    let (_, mut public) = lab.logs.follow(false, &all_permissions).await.unwrap();
    let (_, mut private) = lab.logs.follow(true, &all_permissions).await.unwrap();
    let mut writer = lab.writer();

    let mut secret = reported("bank", "secret");
    secret.private = true;
    writer.reported(report(vec![
        reported("bank", "public"),
        reported("admin", "admin"),
        secret,
    ]));
    writer.flush().await;

    assert_eq!(next_texts(&mut public).await, ["public"]);
    assert_eq!(next_texts(&mut private).await, ["admin", "secret"]);

    let viewer = reader(Permissions::LOGS_VIEW);
    let seen = lab.logs.page(LogQuery::default(), &viewer).await.unwrap();
    assert_eq!(seen.lines.len(), 1);
    let channels = lab.logs.channels(&viewer).await.unwrap().channels;
    assert!(channels.iter().any(|channel| channel.name == "bank"));
    assert!(!channels.iter().any(|channel| channel.private));
    let all = lab.logs.channels(&LogReader::OWNER).await.unwrap().channels;
    assert_eq!(all[0].name, "observer.connections");
    assert!(
        all.iter()
            .any(|channel| channel.name == "admin" && channel.private)
    );
}

#[tokio::test]
async fn settings_are_checked_audited_and_applied_at_once() {
    let lab = Lab::new().await;
    let owner = caller(Permissions::all());

    let refused = lab
        .logs
        .change_settings(
            &owner,
            LogsSettings {
                retention_days: 31,
                ..LogsSettings::default()
            },
        )
        .await;
    assert!(matches!(refused, Err(error) if error.code() == Some(ErrorCode::InvalidLogsSettings)));

    let saved = lab
        .logs
        .change_settings(
            &owner,
            LogsSettings {
                retention_days: 7,
                private_channels: vec!["money".to_owned(), "admin".to_owned()],
                ..LogsSettings::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(saved.private_channels, ["admin", "money"]);
    assert_eq!(lab.logs.settings(), saved);
    assert_eq!(
        lab.db
            .read(|conn| stored::settings(conn, "default"))
            .await
            .unwrap(),
        saved
    );
    lab.audit.publish_new().await.unwrap();
    let entries = lab
        .audit
        .page(AuditFilter {
            action: Some(AuditAction::LogsSettingsChanged),
            ..AuditFilter::default()
        })
        .await
        .unwrap()
        .entries;
    assert_eq!(entries.len(), 1);
}

#[tokio::test]
async fn lines_past_the_retention_go_at_the_upkeep_and_a_forgotten_players_at_once() {
    let lab = Lab::new().await;
    let mut writer = lab.writer();
    let mut ada = reported("garage", "Ada's car");
    ada.player = Some(ReportedPlayer {
        license: Some(LICENSE.to_owned()),
        ..ReportedPlayer::default()
    });
    let now = lab.clock.now().as_millisecond();
    writer.reported(LogReport {
        at_ms: now - 31 * 24 * 3_600_000,
        ..report(vec![reported("bank", "old")])
    });
    writer.reported(LogReport {
        at_ms: now,
        ..report(vec![reported("bank", "new"), ada])
    });
    writer.flush().await;

    lab.logs.upkeep().await.unwrap();
    assert_eq!(lab.all().await.len(), 2);
    lab.logs.forget(LICENSE.to_owned()).await.unwrap();

    let texts: Vec<String> = lab.all().await.into_iter().map(|line| line.text).collect();
    assert_eq!(texts, ["new"]);
}

#[tokio::test]
async fn a_query_with_an_odd_channel_or_player_is_refused() {
    let lab = Lab::new().await;
    for query in [
        LogQuery {
            channels: Some("bank,Bank".to_owned()),
            ..LogQuery::default()
        },
        LogQuery {
            player: Some("steam:1".to_owned()),
            ..LogQuery::default()
        },
        LogQuery {
            search: Some("x".repeat(MAX_SEARCH_CHARS + 1)),
            ..LogQuery::default()
        },
    ] {
        let refused = lab.logs.page(query, &LogReader::OWNER).await;
        assert!(matches!(refused, Err(error) if error.code() == Some(ErrorCode::InvalidLogQuery)));
    }
}

#[tokio::test]
async fn a_channel_given_a_role_shows_only_to_its_holders_live_too_once_they_hold_it() {
    let lab = Lab::new().await;
    let (grace, anticheat) = lab.staff(Permissions::LOGS_VIEW).await;
    let refused = lab
        .logs
        .change_settings(
            &caller(Permissions::all()),
            LogsSettings {
                channels: vec![LogChannelSettings {
                    name: "anticheat".to_owned(),
                    retention_days: None,
                    roles: vec![anticheat + 100],
                }],
                ..LogsSettings::default()
            },
        )
        .await;
    assert!(
        matches!(refused, Err(error) if error.code() == Some(ErrorCode::InvalidLogsSettings)),
        "a role that does not exist"
    );
    lab.logs
        .change_settings(
            &caller(Permissions::all()),
            LogsSettings {
                channels: vec![LogChannelSettings {
                    name: "anticheat".to_owned(),
                    retention_days: None,
                    roles: vec![anticheat],
                }],
                ..LogsSettings::default()
            },
        )
        .await
        .unwrap();
    let (_, mut follower) = lab.logs.follow(false, &grace).await.unwrap();
    let mut writer = lab.writer();
    writer.reported(report(vec![
        reported("anticheat", "Aimbot"),
        reported("bank", "Deposit"),
    ]));
    writer.flush().await;

    assert_eq!(next_texts(&mut follower).await, ["Deposit"]);
    let without = lab.logs.reader(&grace).await.unwrap();
    let page = lab.logs.page(LogQuery::default(), &without).await.unwrap();
    assert_eq!(page.lines.len(), 1);
    let channels = lab.logs.channels(&without).await.unwrap().channels;
    assert!(!channels.iter().any(|channel| channel.name == "anticheat"));
    assert_eq!(lab.all().await.len(), 2, "the owner reads every channel");

    lab.db
        .write(move |tx| roles::set_held(tx, grace.user_id, roles::Source::Discord, &[anticheat]))
        .await
        .unwrap();
    lab.sessions.send_replace(());
    writer.reported(report(vec![reported("anticheat", "Wallhack")]));
    writer.flush().await;

    assert_eq!(next_texts(&mut follower).await, ["Wallhack"]);
    let with = lab.logs.reader(&grace).await.unwrap();
    assert_eq!(with.roles, [anticheat]);
    let page = lab.logs.page(LogQuery::default(), &with).await.unwrap();
    assert_eq!(page.lines.len(), 3);
}

#[tokio::test]
async fn a_user_of_the_hub_reads_no_channel_by_the_roles_of_the_account_with_their_number() {
    let lab = Lab::new().await;
    let (grace, anticheat) = lab.guarded().await;
    lab.give(grace.user_id, anticheat).await;
    lab.two_aimbots().await;
    let hopper = from_hub(grace.user_id, false);
    let hubs_owner = from_hub(grace.user_id, true);

    assert_eq!(lab.read_by(&grace).await, ["Aimbot seen", "Aimbot suspected"]);
    assert_eq!(
        lab.read_by(&hubs_owner).await,
        ["Aimbot seen", "Aimbot suspected"]
    );
    assert_eq!(lab.read_by(&hopper).await, ["Aimbot suspected"]);
    let reader = lab.logs.reader(&hopper).await.unwrap();
    let channels = lab.logs.channels(&reader).await.unwrap().channels;
    assert!(!channels.iter().any(|channel| channel.name == "anticheat"));
}

#[tokio::test]
async fn a_user_of_the_hub_follows_no_channel_by_the_roles_of_the_account_with_their_number() {
    let lab = Lab::new().await;
    let (grace, anticheat) = lab.guarded().await;
    lab.give(grace.user_id, anticheat).await;
    let hopper = from_hub(grace.user_id, false);
    let hubs_owner = from_hub(grace.user_id, true);
    let (_, mut owners) = lab.logs.follow(false, &hubs_owner).await.unwrap();
    let (_, mut lines) = lab.logs.follow(false, &hopper).await.unwrap();
    let mut alerts = lab.logs.follow_alerts(&hopper).await.unwrap();

    lab.two_aimbots().await;

    assert_eq!(next_texts(&mut owners).await, ["Aimbot suspected", "Aimbot seen"]);
    assert_eq!(
        (next_texts(&mut lines).await, next_alerts(&mut alerts).await),
        (
            vec!["Aimbot suspected".to_owned()],
            vec![("Aimbot".to_owned(), 1, "Aimbot suspected".to_owned())]
        )
    );
}

#[tokio::test]
async fn a_role_given_to_the_account_with_their_number_opens_nothing_to_a_user_of_the_hub_who_follows() {
    let lab = Lab::new().await;
    let (grace, anticheat) = lab.guarded().await;
    let hopper = from_hub(grace.user_id, false);
    let (_, mut graces) = lab.logs.follow(false, &grace).await.unwrap();
    let (_, mut lines) = lab.logs.follow(false, &hopper).await.unwrap();
    let mut alerts = lab.logs.follow_alerts(&hopper).await.unwrap();

    lab.give(grace.user_id, anticheat).await;
    lab.two_aimbots().await;

    assert_eq!(next_texts(&mut graces).await, ["Aimbot suspected", "Aimbot seen"]);
    assert_eq!(
        (next_texts(&mut lines).await, next_alerts(&mut alerts).await),
        (
            vec!["Aimbot suspected".to_owned()],
            vec![("Aimbot".to_owned(), 1, "Aimbot suspected".to_owned())]
        )
    );
}

#[tokio::test]
async fn each_channel_keeps_its_lines_as_long_as_its_settings_say() {
    let lab = Lab::new().await;
    lab.logs
        .change_settings(
            &caller(Permissions::all()),
            LogsSettings {
                retention_days: 7,
                channels: vec![LogChannelSettings {
                    name: "bans".to_owned(),
                    retention_days: Some(365),
                    roles: Vec::new(),
                }],
                ..LogsSettings::default()
            },
        )
        .await
        .unwrap();
    let mut writer = lab.writer();
    let now = lab.clock.now().as_millisecond();
    writer.reported(LogReport {
        at_ms: now - 30 * 24 * 3_600_000,
        ..report(vec![reported("bank", "old deposit"), reported("bans", "old ban")])
    });
    writer.reported(LogReport {
        at_ms: now,
        ..report(vec![reported("bank", "new deposit")])
    });
    writer.flush().await;

    lab.logs.upkeep().await.unwrap();

    let texts: Vec<String> = lab.all().await.into_iter().map(|line| line.text).collect();
    assert_eq!(texts, ["new deposit", "old ban"]);
}

#[tokio::test]
async fn an_alert_rule_tells_whoever_reads_the_lines_it_matched_and_notes_a_finding() {
    let lab = Lab::new().await;
    let (grace, admins) = lab.staff(Permissions::LOGS_VIEW).await;
    let mut owner = caller(Permissions::all());
    owner.is_owner = true;
    lab.logs
        .change_settings(
            &owner,
            LogsSettings {
                channels: vec![LogChannelSettings {
                    name: "admin".to_owned(),
                    retention_days: None,
                    roles: vec![admins],
                }],
                alerts: vec![
                    alert_rule(1, "Aimbot", "aimbot", None, true),
                    alert_rule(2, "Errors", "", Some(LogLevel::Error), false),
                    LogAlertRule {
                        enabled: false,
                        ..alert_rule(3, "Off", "deposit", None, false)
                    },
                ],
                ..LogsSettings::default()
            },
        )
        .await
        .unwrap();
    let mut owners = lab.logs.follow_alerts(&owner).await.unwrap();
    let mut graces = lab.logs.follow_alerts(&grace).await.unwrap();
    let mut failed = reported("bank", "Deposit refused");
    failed.level = Some("error".to_owned());
    let mut writer = lab.writer();
    writer.reported(report(vec![
        reported("bank", "Aimbot suspected"),
        reported("admin", "aimbot seen by an admin"),
        failed,
        reported("bank", "Deposit"),
    ]));
    writer.flush().await;

    assert_eq!(
        next_alerts(&mut owners).await,
        [
            ("Aimbot".to_owned(), 2, "aimbot seen by an admin".to_owned()),
            ("Errors".to_owned(), 1, "Deposit refused".to_owned()),
        ]
    );
    assert_eq!(
        next_alerts(&mut graces).await,
        [
            ("Aimbot".to_owned(), 1, "Aimbot suspected".to_owned()),
            ("Errors".to_owned(), 1, "Deposit refused".to_owned()),
        ],
        "the admin channel's line is not hers to read"
    );
    let findings = lab.logs.inner.supervision.console_findings().findings;
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, ConsoleRule::LogAlert);
    assert_eq!(findings[0].subject.as_deref(), Some("Aimbot"));
    assert_eq!(findings[0].resource.as_deref(), Some("sensity"));
    assert_eq!(findings[0].count, 2);
    assert_eq!(findings[0].line, "", "a finding never holds the line's text");
}
