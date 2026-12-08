//! The routes and topics of the default server, without an FXServer to run: what they refuse, why,
//! and what they audit. `fake-fxserver/tests/runtime.rs` drives a server through them.

use std::fs;

use axum::http::{Method, StatusCode, header};
use jiff::SignedDuration;
use observer_domain::edition::{Edition, ServerProgram};
use observer_domain::launch::{LaunchSettings, OneSync, StoredLaunch};
use observer_domain::server::{LaunchReadiness, ServerState};
use observer_store::{artifacts, launch};
use serde_json::{Value, json};

use super::live::{receive, send};
use super::{Server, Session};

const START: &str = "/api/servers/default/start";
const EXTEND: &str = "/api/servers/default/start/extend";
const STOP: &str = "/api/servers/default/stop";
const STOP_NOW: &str = "/api/servers/default/stop/now";
const RESTART: &str = "/api/servers/default/restart";
const CONSOLE: &str = "/api/servers/default/console";
const LOGS: &str = "/api/servers/default/console/logs";
const CFG_CONVARS: &str = "/api/servers/default/launch/cfg-convars";

impl Server {
    /// A folder of this test's directory that does not exist.
    fn missing(&self, name: &str) -> String {
        self.dir
            .path()
            .join("nowhere")
            .join(name)
            .to_str()
            .unwrap()
            .to_owned()
    }

    /// Settings the rules accept, for folders that are not there, and a build selected that is
    /// not there either: a start fails at the launch.
    async fn save_unlaunchable(&self, owner: &Session) {
        let now = self.clock.now();
        self.db
            .write(move |tx| {
                let state = artifacts::ArtifactState {
                    selected: Some(37872),
                    ..artifacts::ArtifactState::default()
                };
                artifacts::save_state(tx, "default", ServerProgram::FxServer, &state, now)
            })
            .await
            .unwrap();
        let settings = json!({
            "dataPath": self.missing("server-data"),
            "cfgFile": "server.cfg",
            "edition": "fivemLegacy",
            "onesync": "on",
            "autoStart": false,
            "txadminEvents": false,
            "extraArguments": [],
        });
        let saved = self
            .call(
                Method::PUT,
                "/api/servers/default/launch",
                Some(owner),
                Some(json!({ "settings": settings, "version": null })),
            )
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
    }

    async fn command(&self, session: &Session, line: &str) -> super::Reply {
        self.call(
            Method::POST,
            CONSOLE,
            Some(session),
            Some(json!({ "line": line })),
        )
        .await
    }

    pub(super) async fn audited(&self, action: &str) -> Vec<Value> {
        self.audit.publish_new().await.unwrap();
        let path = format!("/api/audit?action={action}");
        let owner = self.login("ada", super::OWNER_PASSWORD).await.session();
        let page = self.call(Method::GET, &path, Some(&owner), None).await;
        page.json()["entries"].as_array().unwrap().clone()
    }
}

#[tokio::test]
async fn starting_stopping_and_restarting_take_server_control_and_say_why_they_cannot() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "3").await;

    for path in [START, STOP, STOP_NOW, EXTEND, RESTART] {
        let refused = server.call(Method::POST, path, Some(&viewer), None).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(refused.json()["params"]["permission"], "serverControl");
    }
    let denied = server.audited("permission_denied").await;
    assert_eq!(denied.len(), 5);
    assert_eq!(denied[0]["target"], format!("POST {RESTART}"));

    let now = server.call(Method::POST, STOP_NOW, Some(&owner), None).await;
    assert_eq!(
        (now.status, now.code()),
        (StatusCode::CONFLICT, json!("stop_not_held")),
        "no resource holds a stop of a server that does not run"
    );
    assert_eq!(
        server.audited("server_stop_hold_skipped").await,
        Vec::<Value>::new()
    );

    let extend = server.call(Method::POST, EXTEND, Some(&owner), None).await;
    assert_eq!(
        (extend.status, extend.code()),
        (StatusCode::CONFLICT, json!("server_not_starting")),
        "no start to give more time to"
    );
    assert_eq!(server.audited("server_start_extended").await, Vec::<Value>::new());

    let start = server.call(Method::POST, START, Some(&owner), None).await;
    let stop = server.call(Method::POST, STOP, Some(&owner), None).await;
    let restart = server.call(Method::POST, RESTART, Some(&owner), None).await;
    assert_eq!(
        (start.status, start.code()),
        (StatusCode::CONFLICT, json!("launch_not_configured"))
    );
    assert_eq!(
        (stop.status, stop.code()),
        (StatusCode::CONFLICT, json!("server_not_running"))
    );
    assert_eq!(restart.code(), "launch_not_configured");
    assert_eq!(server.audited("server_started").await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_start_without_a_selected_build_is_refused_and_the_status_says_why() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let settings = json!({
        "dataPath": server.missing("server-data"),
        "cfgFile": "server.cfg",
        "edition": "fivemLegacy",
        "onesync": "on",
        "autoStart": false,
        "txadminEvents": false,
        "extraArguments": [],
    });
    let saved = server
        .call(
            Method::PUT,
            "/api/servers/default/launch",
            Some(&owner),
            Some(json!({ "settings": settings, "version": null })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);

    let start = server.call(Method::POST, START, Some(&owner), None).await;
    let mut socket = server.socket(&owner).await;
    send(&mut socket, json!({ "type": "sub", "topic": "server.status" })).await;
    let status = receive(&mut socket).await;

    assert_eq!(start.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(start.code(), "no_build_selected");
    assert_eq!(status["data"]["launch"], "noBuild");
    assert_eq!(server.audited("server_started").await, Vec::<Value>::new());
}

#[tokio::test]
async fn stored_settings_this_host_refuses_are_named_before_anything_starts() {
    let server = Server::new().await;
    let owner = server.owner().await;
    // Settings stored by another platform's Observer, or before a rule was added.
    let stored = StoredLaunch {
        settings: LaunchSettings {
            edition: Edition::FivemLegacy,
            data_path: "server-data".to_owned(),
            cfg_file: "server.cfg".to_owned(),
            onesync: OneSync::On,
            auto_start: true,
            txadmin_events: false,
            extra_arguments: Vec::new(),
            hang_detection: true,
            hang_timeout_seconds: 360,
            stop_hold_seconds: 60,
        },
        version: 1,
        legacy_build_path: None,
    };
    let now = server.clock.now();
    server
        .db
        .write(move |tx| launch::save(tx, "default", &stored, now))
        .await
        .unwrap();

    let start = server.call(Method::POST, START, Some(&owner), None).await;

    assert_eq!(start.status, StatusCode::BAD_REQUEST);
    assert_eq!(start.code(), "invalid_launch_settings");
    assert_eq!(
        start.json()["params"]["issues"],
        json!([{ "field": "dataPath", "index": null, "problem": "notAbsolute" }])
    );
}

#[tokio::test]
async fn a_failed_start_names_the_step_that_failed_but_none_of_the_owners_folders() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.save_unlaunchable(&owner).await;
    // Neither reads the launch settings: they are the owner's.
    let operator = server.member(&owner, "kenji", "9").await;
    let viewer = server.member(&owner, "grace", "1").await;

    let start = server.call(Method::POST, START, Some(&operator), None).await;
    let mut socket = server.socket(&viewer).await;
    send(&mut socket, json!({ "type": "sub", "topic": "server.status" })).await;
    let status = receive(&mut socket).await;
    let started = server.audited("server_started").await;

    assert_eq!(start.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(start.code(), "launch_failed");
    assert_eq!(start.json()["params"], json!({ "reason": "missingData" }));
    assert_eq!(
        status["data"]["cause"],
        json!({ "kind": "spawnFailed", "reason": "missingData" })
    );
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["outcome"], "failure");
    assert_eq!(started[0]["actorName"], "kenji");
    assert_eq!(started[0]["details"], json!({ "reason": "missingData" }));
    for seen in [start.text, status.to_string(), started[0].to_string()] {
        assert!(!seen.contains("nowhere"), "a folder reached a non-owner: {seen}");
    }
    let (console, _) = server.supervision.console(None);
    assert!(
        console.lines.iter().any(|line| line
            .5
            .starts_with("cannot start FXServer: the server data folder")
            && line.5.contains("nowhere")),
        "the console keeps the full reason: {:?}",
        console.lines
    );
    assert_eq!(server.supervision.status().borrow().state, ServerState::Stopped);
}

#[tokio::test]
async fn a_command_that_stops_the_server_also_takes_server_control() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let console = server.member(&owner, "grace", "4").await;
    let reader = server.member(&owner, "kenji", "2").await;

    let plain = server.command(&console, "status").await;
    // The bridge's name is drawn at each start: `observer` names no bridge.
    let old_bridge_name = server.command(&console, "stop observer").await;
    let refused: Vec<_> = ["quit", "exec other.cfg; status", "_crash"]
        .into_iter()
        .map(|line| (line, server.command(&console, line)))
        .collect();
    let read_only = server.command(&reader, "status").await;
    let owner_quits = server.command(&owner, "quit").await;

    assert_eq!(
        (plain.status, plain.code()),
        (StatusCode::CONFLICT, json!("server_not_running")),
        "a plain command passes every check, then finds no server"
    );
    assert_eq!(old_bridge_name.code(), "server_not_running");
    for (line, reply) in refused {
        let reply = reply.await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{line}");
        assert_eq!(reply.json()["params"]["permission"], "serverControl", "{line}");
    }
    assert_eq!(read_only.json()["params"]["permission"], "consoleWrite");
    assert_eq!(owner_quits.code(), "server_not_running");
    let denied = server.audited("permission_denied").await;
    assert!(denied.iter().any(|entry| {
        entry["actorName"] == "grace"
            && entry["target"] == format!("POST {CONSOLE}")
            && entry["details"]["permission"] == "serverControl"
    }));
}

#[tokio::test]
async fn observer_cmd_is_refused_to_everyone_and_the_attempt_audited() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let forged = server.command(&owner, "observer_cmd 7b7d").await;
    let disguised = server.command(&owner, r#"set x "observer\_cmd 7b7d""#).await;
    let empty = server.command(&owner, "   ").await;
    let control = server.command(&owner, "status\u{7}").await;

    for (reply, reason) in [
        (forged, "reserved"),
        (disguised, "reserved"),
        (empty, "empty"),
        (control, "controlCharacter"),
    ] {
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.code(), "command_refused");
        assert_eq!(reply.json()["params"]["reason"], reason);
    }
    let attempts = server.audited("console_command_sent").await;
    assert_eq!(attempts.len(), 1, "a repeat within the window is only counted");
    assert_eq!(attempts[0]["outcome"], "denied");
    assert_eq!(
        attempts[0]["details"],
        json!({ "command": "observer_cmd 7b7d", "refusal": "reserved" })
    );
}

#[tokio::test]
async fn a_user_sends_ten_commands_in_ten_seconds_at_most() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let grace = server.member(&owner, "grace", "4").await;

    for _ in 0..10 {
        assert_eq!(
            server.command(&grace, "status").await.code(),
            "server_not_running"
        );
    }
    let eleventh = server.command(&grace, "status").await;
    let someone_else = server.command(&owner, "status").await;
    server.clock.advance(SignedDuration::from_secs(10));
    let later = server.command(&grace, "status").await;

    assert_eq!(eleventh.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(eleventh.code(), "too_many_commands");
    assert_eq!(eleventh.json()["params"]["retryAfter"], 10);
    assert_eq!(eleventh.headers[header::RETRY_AFTER], "10");
    assert_eq!(someone_else.code(), "server_not_running");
    assert_eq!(later.code(), "server_not_running");
}

#[tokio::test]
async fn log_files_are_listed_newest_first_and_downloaded_by_their_listed_name_only() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "3").await;
    let logs = server.dir.path().join("data/logs/console");
    fs::create_dir_all(logs.join("console-2026-10-29.log")).unwrap();
    for (name, text) in [
        ("console-2026-10-27.log", "older\n"),
        (
            "console-2026-10-28.log",
            "2026-10-28T09:00:00.000+01:00 #1 OUT ready\n",
        ),
        ("console-2026-10-28.1.log", "after the rotation\n"),
        ("notes.txt", "not a console log\n"),
    ] {
        fs::write(logs.join(name), text).unwrap();
    }
    fs::write(server.dir.path().join("data/secret.txt"), "outside").unwrap();

    let listed = server.call(Method::GET, LOGS, Some(&owner), None).await;
    let names: Vec<_> = listed
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["name"].clone())
        .collect();
    let file = server
        .call(
            Method::GET,
            &format!("{LOGS}/console-2026-10-28.log"),
            Some(&owner),
            None,
        )
        .await;
    let mut refused = Vec::new();
    for name in [
        "notes.txt",
        "console-2026-10-29.log",
        "..%2Fsecret.txt",
        "..%5Csecret.txt",
        "console-2026-10-30.log",
    ] {
        let path = format!("{LOGS}/{name}");
        refused.push(server.call(Method::GET, &path, Some(&owner), None).await);
    }
    let forbidden = server.call(Method::GET, LOGS, Some(&viewer), None).await;

    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(
        names,
        [
            "console-2026-10-28.1.log",
            "console-2026-10-28.log",
            "console-2026-10-27.log"
        ]
    );
    assert_eq!(listed.json()[1]["bytes"], 43);
    assert!(listed.json()[1]["modifiedAt"].is_string());
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.text, "2026-10-28T09:00:00.000+01:00 #1 OUT ready\n");
    assert_eq!(
        file.headers[header::CONTENT_DISPOSITION],
        "attachment; filename=\"console-2026-10-28.log\""
    );
    for reply in refused {
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.text);
    }
    assert_eq!(forbidden.json()["params"]["permission"], "logsDownload");
    let downloads = server.audited("console_log_downloaded").await;
    assert_eq!(downloads.len(), 1);
    assert_eq!(downloads[0]["target"], "console-2026-10-28.log");
}

#[tokio::test]
async fn the_server_status_topic_says_what_fxserver_does_and_whether_it_can_start() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let mut socket = server.socket(&owner).await;

    send(&mut socket, json!({ "type": "sub", "topic": "server.status" })).await;
    let snapshot = receive(&mut socket).await;
    server.save_unlaunchable(&owner).await;
    let configured = receive(&mut socket).await;
    server.call(Method::POST, START, Some(&owner), None).await;
    let mut failed = receive(&mut socket).await;
    // The state and its cause may come as two changes.
    while failed["data"]["cause"].is_null() {
        failed = receive(&mut socket).await;
    }

    assert_eq!(snapshot["type"], "snapshot");
    assert_eq!(snapshot["topic"], "server.status");
    let data = &snapshot["data"];
    assert_eq!(data["state"], "stopped");
    assert_eq!(data["launch"], json!(LaunchReadiness::NotConfigured));
    assert_eq!(data["generation"], 0);
    for unknown in ["cause", "startedAt", "build", "players", "restartAt"] {
        assert!(data[unknown].is_null(), "{unknown}");
    }
    assert_eq!(data["problems"], json!([]));
    assert_eq!(configured["type"], "event");
    assert_eq!(configured["data"]["launch"], "ready");
    assert_eq!(failed["data"]["state"], "stopped");
    assert_eq!(failed["data"]["cause"]["kind"], "spawnFailed");
}

#[tokio::test]
async fn the_console_topic_resumes_after_the_last_line_the_panel_holds() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.save_unlaunchable(&owner).await;
    // A failed start leaves a note of Observer's in the console.
    server.call(Method::POST, START, Some(&owner), None).await;
    let mut socket = server.socket(&owner).await;

    send(&mut socket, json!({ "type": "sub", "topic": "console" })).await;
    let first = receive(&mut socket).await;
    let line = first["data"]["lines"][0].clone();
    let seq = line[0].as_u64().unwrap();
    send(
        &mut socket,
        json!({ "type": "sub", "topic": "console", "since": seq }),
    )
    .await;
    let resumed = receive(&mut socket).await;
    server.call(Method::POST, START, Some(&owner), None).await;
    let next = receive(&mut socket).await;
    let from_elsewhere = json!({ "type": "sub", "topic": "console", "since": seq + 1_000_000_000 });
    send(&mut socket, from_elsewhere).await;
    let restarted = receive(&mut socket).await;

    assert_eq!(first["data"]["gap"], false);
    assert_eq!(first["data"]["last"], seq);
    assert_eq!(first["data"]["lines"].as_array().unwrap().len(), 1);
    assert_eq!(line[3], "observer");
    assert_eq!(line[4], "supervisor");
    assert!(
        line[5].as_str().unwrap().starts_with("cannot start FXServer"),
        "{line}"
    );
    assert_eq!(
        resumed["data"],
        json!({ "lines": [], "gap": false, "restarted": false, "last": seq })
    );
    assert_eq!(next["type"], "event");
    assert_eq!(next["topic"], "console");
    assert_eq!(next["data"]["lines"][0][0], seq + 1);
    assert_eq!(
        (&restarted["data"]["gap"], &restarted["data"]["restarted"]),
        (&json!(false), &json!(true)),
        "a number this Observer never gave is an earlier one's"
    );
    assert_eq!(restarted["data"]["lines"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_convar_catalog_and_what_the_cfg_sets_are_the_owners_to_read() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "3").await;

    for path in ["/api/convars", CFG_CONVARS] {
        let refused = server.call(Method::GET, path, Some(&viewer), None).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{path}");
    }
    let catalog = server.call(Method::GET, "/api/convars", Some(&owner), None).await;
    assert_eq!(catalog.status, StatusCode::OK);
    let catalog = catalog.json();
    assert_eq!(catalog["repository"], "https://github.com/citizenfx/fivem");
    assert!(
        catalog["convars"]
            .as_array()
            .is_some_and(|convars| !convars.is_empty())
    );
    let unsaved = server.call(Method::GET, CFG_CONVARS, Some(&owner), None).await;
    assert_eq!((unsaved.status, unsaved.json()), (StatusCode::OK, Value::Null));

    let data = server.dir.path().join("server-data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("server.cfg"),
        "set sv_hostname \"Observer lab\"\nset rcon_password hunter2\nlab_convar 2\n",
    )
    .unwrap();
    let settings = json!({
        "dataPath": data.to_str().unwrap(),
        "cfgFile": "server.cfg",
        "edition": "fivemLegacy",
        "onesync": "on",
        "autoStart": false,
        "txadminEvents": false,
        "extraArguments": [{ "name": "lab_convar", "value": "1" }],
    });
    let saved = server
        .call(
            Method::PUT,
            "/api/servers/default/launch",
            Some(&owner),
            Some(json!({ "settings": settings, "version": null })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);

    let read = server.call(Method::GET, CFG_CONVARS, Some(&owner), None).await;

    assert_eq!(read.status, StatusCode::OK);
    assert!(!read.text.contains("hunter2"));
    assert_eq!(
        read.json(),
        json!({
            "cfgFile": "server.cfg",
            "problem": null,
            "convars": [
                { "name": "sv_hostname", "value": "Observer lab", "command": "set", "file": "server.cfg", "line": 1 },
                { "name": "rcon_password", "value": null, "command": "set", "file": "server.cfg", "line": 2 },
                { "name": "lab_convar", "value": "2", "command": "bare", "file": "server.cfg", "line": 3 },
            ],
            "complete": true,
        })
    );
}

#[tokio::test]
async fn the_command_lines_words_are_given_to_whoever_may_type_a_command() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let writer = server.member(&owner, "grace", "6").await;
    let reader = server.member(&owner, "kenji", "2").await;

    let words = server
        .call(
            Method::GET,
            "/api/servers/default/console/words",
            Some(&writer),
            None,
        )
        .await;
    let refused = server
        .call(
            Method::GET,
            "/api/servers/default/console/words",
            Some(&reader),
            None,
        )
        .await;

    assert_eq!(words.status, StatusCode::OK, "{}", words.text);
    let words = words.json();
    let has = |list: &str, name: &str| words[list].as_array().unwrap().iter().any(|word| word == name);
    assert!(has("commands", "ensure") && has("commands", "refresh"));
    assert!(has("convars", "sv_hostname"), "a convar is a command too");
    assert!(has("setOnly", "sv_licenseKey"));
    assert!(!has("commands", "sv_hostname"));
    assert_eq!(words["resources"], json!([]), "no server runs");
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_consoles_findings_are_read_with_the_console_permission() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let reader = server.member(&owner, "grace", "2").await;
    let stranger = server.member(&owner, "kenji", "1000").await;

    let read = server
        .call(
            Method::GET,
            "/api/servers/default/console/findings",
            Some(&reader),
            None,
        )
        .await;
    let refused = server
        .call(
            Method::GET,
            "/api/servers/default/console/findings",
            Some(&stranger),
            None,
        )
        .await;

    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(
        read.json(),
        json!({ "generation": 0, "findings": [], "resources": [], "truncated": false })
    );
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_account_lists_the_servers_it_holds_anything_on_and_a_new_observer_has_the_default_one() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let viewer = server.member(&owner, "grace", "1").await;
    let nobody = server.member(&owner, "kenji", "0").await;

    let listed = server
        .call(Method::GET, "/api/servers", Some(&viewer), None)
        .await;
    let unseen = server
        .call(Method::GET, "/api/servers", Some(&nobody), None)
        .await;

    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    let servers = listed.json()["servers"].clone();
    assert_eq!(servers.as_array().unwrap().len(), 1);
    assert_eq!(servers[0]["id"], "default");
    assert_eq!(servers[0]["version"], 1);
    assert_eq!(servers[0]["permissions"], "1");
    assert_eq!(unseen.json()["servers"], json!([]));
}

#[tokio::test]
async fn a_server_observer_does_not_run_is_not_found_once_the_caller_may_use_the_route() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let stranger = server.member(&owner, "kenji", "0").await;

    for path in [
        "/api/servers/other/console/logs",
        "/api/servers/Default/console/logs",
        "/api/servers/..%2Fdefault/console/logs",
    ] {
        let unknown = server.call(Method::GET, path, Some(&owner), None).await;
        assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(unknown.code(), "server_not_found", "{path}");
        let refused = server.call(Method::GET, path, Some(&stranger), None).await;
        assert_eq!(refused.code(), "forbidden", "{path}");
    }
    let unknown = server
        .call(
            Method::GET,
            "/api/servers/other/cfg/versions/1",
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(unknown.code(), "server_not_found");
    let known = server.call(Method::GET, LOGS, Some(&owner), None).await;
    assert_eq!(known.status, StatusCode::OK, "{}", known.text);
}

#[tokio::test]
async fn a_refusal_names_the_server_it_runs_and_only_that() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let stranger = server.member(&owner, "kenji", "0").await;

    for path in [CONSOLE, "/api/servers/elsewhere/console"] {
        let body = json!({ "line": "status" });
        let refused = server.call(Method::POST, path, Some(&stranger), Some(body)).await;
        assert_eq!(refused.code(), "forbidden", "{path}");
    }

    let denied = server
        .call(
            Method::GET,
            "/api/audit?action=permission_denied",
            Some(&owner),
            None,
        )
        .await;
    let targets: Vec<Value> = denied.json()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["target"].clone())
        .collect();
    assert_eq!(
        targets,
        [
            json!("POST /api/servers/{server}/console"),
            json!("POST /api/servers/default/console"),
        ]
    );
}

const MANAGE: &str = "/api/settings/servers";

impl Server {
    async fn turn_servers(&self, owner: &Session, enabled: bool) -> super::Reply {
        self.call(
            Method::PUT,
            "/api/features/servers",
            Some(owner),
            Some(json!({ "enabled": enabled })),
        )
        .await
    }
}

#[tokio::test]
async fn the_list_of_servers_tells_every_account_whether_this_observer_is_a_hub() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let nobody = server.member(&owner, "grace", "0").await;

    for session in [&owner, &nobody] {
        let listed = server
            .call(Method::GET, "/api/servers", Some(session), None)
            .await;
        assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
        assert_eq!(listed.json()["hub"], false);
    }
}

#[tokio::test]
async fn servers_are_added_only_once_the_owner_turns_the_feature_on() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let added = json!({ "id": "test", "name": "Test" });

    let off = server
        .call(Method::POST, MANAGE, Some(&owner), Some(added.clone()))
        .await;
    let turned = server.turn_servers(&owner, true).await;
    let on = server.call(Method::POST, MANAGE, Some(&owner), Some(added)).await;
    let listed = server.call(Method::GET, "/api/servers", Some(&owner), None).await;

    assert_eq!(off.code(), "feature_disabled");
    assert_eq!(turned.status, StatusCode::OK, "{}", turned.text);
    assert_eq!(on.status, StatusCode::CREATED, "{}", on.text);
    assert_eq!(on.json()["id"], "test");
    let servers = listed.json();
    assert_eq!(servers["several"], true);
    let ids: Vec<Value> = servers["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].clone())
        .collect();
    assert_eq!(ids, [json!("default"), json!("test")]);
    assert_eq!(servers["servers"][0]["state"], "stopped");
    assert_eq!(
        servers["servers"][1]["state"],
        Value::Null,
        "its services start with Observer's run"
    );
}

#[tokio::test]
async fn only_the_owner_manages_servers_and_ids_and_names_stay_their_own() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let operator = server.member(&owner, "grace", "f").await;
    server.turn_servers(&owner, true).await;

    let refused = server
        .call(
            Method::POST,
            MANAGE,
            Some(&operator),
            Some(json!({ "id": "a", "name": "A" })),
        )
        .await;
    let bad_id = server
        .call(
            Method::POST,
            MANAGE,
            Some(&owner),
            Some(json!({ "id": "Los Santos", "name": "A" })),
        )
        .await;
    let bad_name = server
        .call(
            Method::POST,
            MANAGE,
            Some(&owner),
            Some(json!({ "id": "a", "name": " A" })),
        )
        .await;
    let name_taken = server
        .call(
            Method::POST,
            MANAGE,
            Some(&owner),
            Some(json!({ "id": "a", "name": "server" })),
        )
        .await;
    let id_taken = server
        .call(
            Method::POST,
            MANAGE,
            Some(&owner),
            Some(json!({ "id": "default", "name": "A" })),
        )
        .await;

    assert_eq!(refused.code(), "owner_only");
    assert_eq!(bad_id.code(), "invalid_server_id");
    assert_eq!(bad_id.json()["params"]["max"], 32);
    assert_eq!(bad_name.code(), "invalid_server_name");
    assert_eq!(name_taken.code(), "server_name_taken");
    assert_eq!(id_taken.code(), "server_id_taken");
}

#[tokio::test]
async fn a_server_is_renamed_from_its_version_reordered_and_removed_but_the_first_stays() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.turn_servers(&owner, true).await;
    let path = format!("{MANAGE}/test");
    server
        .call(
            Method::POST,
            MANAGE,
            Some(&owner),
            Some(json!({ "id": "test", "name": "Test" })),
        )
        .await;

    let renamed = server
        .call(
            Method::PATCH,
            &path,
            Some(&owner),
            Some(json!({ "name": "Staging", "version": 1 })),
        )
        .await;
    let stale = server
        .call(
            Method::PATCH,
            &path,
            Some(&owner),
            Some(json!({ "name": "Again", "version": 1 })),
        )
        .await;
    let partial = server
        .call(
            Method::PUT,
            MANAGE,
            Some(&owner),
            Some(json!({ "ids": ["test"] })),
        )
        .await;
    let moved = server
        .call(
            Method::PUT,
            MANAGE,
            Some(&owner),
            Some(json!({ "ids": ["test", "default"] })),
        )
        .await;
    let listed = server
        .call(Method::GET, "/api/servers", Some(&owner), None)
        .await
        .json();
    let first = server
        .call(Method::DELETE, &format!("{MANAGE}/default"), Some(&owner), None)
        .await;
    let removed = server.call(Method::DELETE, &path, Some(&owner), None).await;
    let gone = server.call(Method::DELETE, &path, Some(&owner), None).await;

    assert_eq!(renamed.status, StatusCode::NO_CONTENT, "{}", renamed.text);
    assert_eq!(stale.code(), "conflict");
    assert_eq!(partial.code(), "conflict");
    assert_eq!(moved.status, StatusCode::NO_CONTENT, "{}", moved.text);
    assert_eq!(listed["servers"][0]["name"], "Staging");
    assert_eq!(listed["servers"][0]["version"], 2);
    assert_eq!(first.code(), "default_server_kept");
    assert_eq!(removed.status, StatusCode::NO_CONTENT, "{}", removed.text);
    assert_eq!(gone.code(), "server_not_found");
    let actions: Vec<Value> = server
        .call(Method::GET, "/api/audit", Some(&owner), None)
        .await
        .json()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["target"] == "test")
        .map(|entry| entry["action"].clone())
        .collect();
    assert_eq!(
        actions,
        [
            json!("server_removed"),
            json!("server_renamed"),
            json!("server_added")
        ]
    );
}
