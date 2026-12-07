//! The server setup over HTTP: the checks of a folder and its cfg, and the save that follows them.

use std::fs;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use jiff::SignedDuration;
use serde_json::{Value, json};

use super::{HOST, SESSION_KEY_HEADER, Server};
use crate::api::routes;
use crate::gate::Gate;

const FOLDER: &str = "/api/servers/default/setup/folder";
const CFG: &str = "/api/servers/default/setup/cfg";
const FOLDERS: &str = "/api/servers/default/setup/folders";
const DISCOVER: &str = "/api/servers/default/setup/discover";
const FILES: &str = "/api/servers/default/setup/files";
const CFG_TEXT: &str = "/api/servers/default/setup/cfg/text";
const LICENCE: &str = "/api/servers/default/setup/licence";
const SETUP: &str = "/api/servers/default/setup";
const NEW: &str = "/api/servers/default/setup/new";
const NEW_CHECK: &str = "/api/servers/default/setup/new/check";
/// A test fixture, not a real key, for a new server's cfg.
const NEW_KEY: &str = "cfxk_ObserverLabFixture_n3w";
/// A test fixture, not a real key.
const KEY: &str = "sv_licenseKey cfxk_ObserverLabFixture_k3y";

impl Server {
    /// A server folder of this test's directory holding `chat` and `cfg` as its `server.cfg`.
    fn server_folder(&self, name: &str, cfg: &str) -> String {
        let data = self.dir.path().join(name);
        let chat = data.join("resources/chat");
        fs::create_dir_all(&chat).unwrap();
        fs::write(chat.join("fxmanifest.lua"), "fx_version 'cerulean'\n").unwrap();
        fs::write(data.join("server.cfg"), cfg).unwrap();
        data.to_str().unwrap().to_owned()
    }
}

/// A loopback TCP listener on a port whose UDP twin is free: the checks bind both, and the system
/// hands out a TCP port without looking at UDP.
fn listener() -> TcpListener {
    std::iter::repeat_with(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap())
        .find(|listener| UdpSocket::bind(listener.local_addr().unwrap()).is_ok())
        .unwrap()
}

/// A loopback address whose port was free for TCP and UDP a moment ago.
fn free_address() -> String {
    listener().local_addr().unwrap().to_string()
}

fn endpoints(address: &str) -> String {
    format!("endpoint_add_tcp \"{address}\"\nendpoint_add_udp \"{address}\"\n{KEY}\n")
}

fn settings(data_path: &str) -> Value {
    json!({
        "dataPath": data_path,
        "cfgFile": "server.cfg",
        "edition": "fivemLegacy",
        "onesync": "on",
        "autoStart": false,
        "txadminEvents": false,
        "extraArguments": [],
        "hangDetection": true,
        "hangTimeoutSeconds": 360,
        "stopHoldSeconds": 60,
    })
}

fn change(data_path: &str, version: Option<i64>) -> Value {
    json!({ "settings": settings(data_path), "version": version })
}

#[tokio::test]
async fn a_folder_is_reported_on_whether_or_not_fxserver_can_run_from_it() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    let check = |data_path: &str| json!({ "dataPath": data_path });

    let accepted = server
        .call(Method::POST, FOLDER, Some(&owner), Some(check(&live)))
        .await;
    let relative = server
        .call(Method::POST, FOLDER, Some(&owner), Some(check("server-data")))
        .await;
    let resources = server
        .call(
            Method::POST,
            FOLDER,
            Some(&owner),
            Some(check(&format!("{live}{}resources", std::path::MAIN_SEPARATOR))),
        )
        .await;
    let unknown = server
        .call(
            Method::POST,
            FOLDER,
            Some(&owner),
            Some(json!({ "dataPath": live, "cfgFile": "server.cfg" })),
        )
        .await;

    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text);
    assert_eq!(
        accepted.json(),
        json!({
            "problem": null,
            "pathProblem": null,
            "suggestion": null,
            "resources": { "resources": 1, "categories": 0, "withoutManifest": [], "truncated": false },
            "cfgFiles": ["server.cfg"],
            "detectedCfg": "server.cfg",
            "build": null,
        })
    );
    assert_eq!(relative.status, StatusCode::OK, "the report is the answer");
    assert_eq!(relative.json()["problem"], "invalidPath");
    assert_eq!(relative.json()["pathProblem"], "notAbsolute");
    assert_eq!(resources.json()["problem"], "isResources");
    assert_eq!(resources.json()["suggestion"], live);
    assert_eq!(unknown.code(), "invalid_request");
}

#[tokio::test]
async fn a_folders_folders_are_listed_with_what_each_is() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    fs::create_dir_all(server.dir.path().join("lab")).unwrap();
    let root = format!(
        "{}{}",
        server.dir.path().to_str().unwrap(),
        std::path::MAIN_SEPARATOR
    );

    let listed = server
        .call(
            Method::POST,
            FOLDERS,
            Some(&owner),
            Some(json!({ "path": root, "prefix": "LI" })),
        )
        .await;
    let network = server
        .call(
            Method::POST,
            FOLDERS,
            Some(&owner),
            Some(json!({ "path": "//lab-host/share/", "prefix": "" })),
        )
        .await;
    let unknown = server
        .call(
            Method::POST,
            FOLDERS,
            Some(&owner),
            Some(json!({ "path": root, "depth": 2 })),
        )
        .await;

    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(
        listed.json(),
        json!({
            "path": root,
            "parent": server.dir.path().parent().and_then(|parent| parent.to_str()),
            "problem": null,
            "pathProblem": null,
            "entries": [{
                "name": "live",
                "path": live,
                "kind": "server",
                "link": false,
                "resources": 1,
                "cfg": "server.cfg",
                "folders": null,
                "inside": [],
            }],
            "truncated": false,
        })
    );
    // Linux refuses a leading `//` as Windows does: POSIX leaves it to the system.
    assert_eq!(network.json()["problem"], "invalidPath");
    assert_eq!(network.json()["pathProblem"], "networkPath");
    assert_eq!(unknown.code(), "invalid_request");
}

#[tokio::test]
async fn a_server_folders_files_are_listed_and_a_cfg_shown_without_its_secrets() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    fs::write(
        std::path::Path::new(&live).join(".env"),
        "TOKEN=1
",
    )
    .unwrap();

    let listed = server
        .call(
            Method::POST,
            FILES,
            Some(&owner),
            Some(json!({ "dataPath": live, "path": "" })),
        )
        .await;
    let climbing = server
        .call(
            Method::POST,
            FILES,
            Some(&owner),
            Some(json!({ "dataPath": live, "path": ".." })),
        )
        .await;
    let shown = server
        .call(
            Method::POST,
            CFG_TEXT,
            Some(&owner),
            Some(json!({ "dataPath": live, "cfgFile": "server.cfg" })),
        )
        .await;

    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    let kinds: Vec<_> = listed.json()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["name"].as_str().unwrap().to_owned(),
                entry["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("resources".to_owned(), "folder".to_owned()),
            (".env".to_owned(), "withheld".to_owned()),
            ("server.cfg".to_owned(), "cfg".to_owned()),
        ]
    );
    assert_eq!(climbing.json()["problem"], "invalidPath");
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.text);
    assert!(!shown.text.contains("cfxk_"), "{}", shown.text);
    assert_eq!(shown.json()["lines"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_cfg_is_reported_with_its_files_facts_and_findings() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let address = free_address();
    let live = server.server_folder(
        "live",
        &format!(
            "{}sv_hostname \"Observer lab\"\nsv_maxclients 64\nensure monitor\nset rcon_password \"Hunter2-rcon\"\n",
            endpoints(&address)
        ),
    );
    let check =
        json!({ "dataPath": live, "cfgFile": "server.cfg", "edition": "fivemLegacy", "onesync": "off" });

    let reply = server.call(Method::POST, CFG, Some(&owner), Some(check)).await;

    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let report = reply.json();
    assert_eq!(
        (&report["folder"], &report["problem"], &report["pathProblem"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        report["files"],
        json!([{ "path": "server.cfg", "state": "read" }])
    );
    assert_eq!(
        report["facts"],
        json!({
            "game": null,
            "endpoints": [
                { "protocol": "tcp", "address": address },
                { "protocol": "udp", "address": address },
            ],
            "maxClients": 64,
            "onesync": null,
            "hostname": "Observer lab",
            "licence": "set",
            "gameBuild": null,
        })
    );
    assert_eq!(
        report["findings"],
        json!([
            {
                "kind": "startsMonitor",
                "severity": "warning",
                "file": "server.cfg",
                "line": 6,
                "params": { "name": "monitor" },
            },
            {
                "kind": "maxClientsNeedOneSync",
                "severity": "warning",
                "file": "server.cfg",
                "line": 5,
                "params": { "count": 64 },
            },
        ])
    );
    assert!(!reply.text.contains("Hunter2-rcon"));
    assert!(!reply.text.contains("cfxk_"));
}

#[tokio::test]
async fn the_setup_saves_only_what_lets_fxserver_start_and_audits_it() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    let silent = server.server_folder("silent", &format!("{KEY}\n"));
    let empty = server.dir.path().join("empty");
    fs::create_dir_all(empty.join("resources")).unwrap();

    let folder_refused = server
        .call(
            Method::PUT,
            SETUP,
            Some(&owner),
            Some(change(empty.to_str().unwrap(), None)),
        )
        .await;
    let finding_refused = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&silent, None)))
        .await;
    let saved = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&live, None)))
        .await;
    let other = server.server_folder("other", &endpoints(&free_address()));
    let stale = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&other, None)))
        .await;

    assert_eq!(folder_refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        folder_refused.json(),
        json!({ "code": "setup_blocked", "params": { "folder": "emptyResources" } })
    );
    assert_eq!(
        finding_refused.json(),
        json!({ "code": "setup_blocked", "params": { "findings": ["noEndpoint"] } })
    );
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
    assert_eq!(
        saved.json(),
        json!({ "settings": settings(&live), "version": 1, "legacyBuildPath": null })
    );
    assert_eq!(stale.code(), "conflict");
    let read = server
        .call(Method::GET, "/api/servers/default/launch", Some(&owner), None)
        .await;
    assert_eq!(read.json(), saved.json());
    let changes = server.audited("launch_settings_changed").await;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["details"]["setup"], true);
}

#[tokio::test]
async fn the_prerequisites_say_whether_the_builds_folder_takes_files_and_which_runtime_is_there() {
    let server = Server::new().await;
    let owner = server.owner().await;

    let answer = server
        .call(
            Method::GET,
            "/api/servers/default/setup/prerequisites",
            Some(&owner),
            None,
        )
        .await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text);
    let body = answer.json();
    assert_eq!(body["buildsWritable"], json!(true));
    // The runtime is the host's: recorded or not, it is named the same way.
    let runtime = &body["vcRuntime"];
    assert!(runtime.is_null() || runtime["enough"].is_boolean(), "{runtime}");
    if cfg!(not(windows)) {
        assert!(runtime.is_null());
    }
}

#[tokio::test]
async fn the_edition_changes_through_the_setup_only() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    let saved = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&live, None)))
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
    let mut enhanced = settings(&live);
    enhanced["edition"] = json!("fivemEnhanced");

    let refused = server
        .call(
            Method::PUT,
            "/api/servers/default/launch",
            Some(&owner),
            Some(json!({ "settings": enhanced, "version": 1 })),
        )
        .await;
    let mut legacy_onesync = enhanced.clone();
    legacy_onesync["onesync"] = json!("legacy");
    let invalid = server
        .call(
            Method::PUT,
            SETUP,
            Some(&owner),
            Some(json!({ "settings": legacy_onesync, "version": 1 })),
        )
        .await;
    let switched = server
        .call(
            Method::PUT,
            SETUP,
            Some(&owner),
            Some(json!({ "settings": enhanced, "version": 1 })),
        )
        .await;

    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("edition_in_setup_only"))
    );
    assert_eq!(
        invalid.json(),
        json!({
            "code": "invalid_launch_settings",
            "params": { "issues": [{ "field": "onesync", "index": null, "problem": "notInEdition" }] },
        })
    );
    assert_eq!(switched.status, StatusCode::OK, "{}", switched.text);
    assert_eq!(switched.json()["settings"]["edition"], "fivemEnhanced");
    let changes = server.audited("launch_settings_changed").await;
    assert_eq!(changes.len(), 2);
    assert_eq!(
        changes[0]["details"],
        json!({ "edition": { "before": "fivemLegacy", "after": "fivemEnhanced" }, "setup": true })
    );
}

#[tokio::test]
async fn a_port_held_on_this_host_warns_without_blocking_the_save() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let held = listener();
    let address = held.local_addr().unwrap().to_string();
    let live = server.server_folder("live", &endpoints(&address));
    let check =
        json!({ "dataPath": live, "cfgFile": "server.cfg", "edition": "fivemLegacy", "onesync": "on" });

    let report = server.call(Method::POST, CFG, Some(&owner), Some(check)).await;
    let saved = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&live, None)))
        .await;

    let in_use: Vec<_> = report.json()["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["kind"] == "portInUse")
        .cloned()
        .collect();
    assert_eq!(
        in_use,
        [json!({
            "kind": "portInUse",
            "severity": "warning",
            "file": "server.cfg",
            "line": 1,
            "params": { "protocol": "tcp", "address": address },
        })]
    );
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
}

#[tokio::test]
async fn only_the_owner_checks_and_saves_and_the_save_takes_the_password_again() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let grace = server.member(&owner, "grace", "fff").await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    let folder = json!({ "dataPath": live });
    let cfg = json!({ "dataPath": live, "cfgFile": "server.cfg", "edition": "fivemLegacy", "onesync": "on" });

    let mut refused = Vec::new();
    for (method, path, body) in [
        (Method::POST, FOLDER, folder.clone()),
        (Method::POST, CFG, cfg),
        (Method::POST, FOLDERS, json!({ "path": live, "prefix": "" })),
        (Method::POST, FILES, json!({ "dataPath": live, "path": "" })),
        (
            Method::POST,
            CFG_TEXT,
            json!({ "dataPath": live, "cfgFile": "server.cfg" }),
        ),
        (Method::POST, DISCOVER, json!({})),
        (Method::PUT, SETUP, change(&live, None)),
    ] {
        let reply = server.call(method.clone(), path, Some(&grace), Some(body)).await;
        refused.push((format!("{method} {path}"), reply.status, reply.code()));
    }
    server.clock.advance(SignedDuration::from_mins(11));
    let checked_later = server
        .call(Method::POST, FOLDER, Some(&owner), Some(folder.clone()))
        .await;
    let saved_later = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(&live, None)))
        .await;
    let elsewhere = Request::post(FOLDER)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, "http://observer.test:41976")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &owner.cookie)
        .header(SESSION_KEY_HEADER, &owner.key)
        .body(Body::from(folder.to_string()))
        .unwrap();
    let from_elsewhere = server.send(elsewhere).await;

    for (route, status, code) in &refused {
        assert_eq!(
            (*status, code.as_str()),
            (StatusCode::FORBIDDEN, Some("owner_only")),
            "{route}"
        );
    }
    let denied: Vec<_> = server
        .audited("permission_denied")
        .await
        .iter()
        .map(|entry| entry["target"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        denied,
        [
            format!("PUT {SETUP}"),
            format!("POST {DISCOVER}"),
            format!("POST {CFG_TEXT}"),
            format!("POST {FILES}"),
            format!("POST {FOLDERS}"),
            format!("POST {CFG}"),
            format!("POST {FOLDER}")
        ]
    );
    assert_eq!(checked_later.status, StatusCode::OK, "the checks change nothing");
    assert_eq!(saved_later.code(), "reauth_required");
    assert_eq!(from_elsewhere.code(), "origin_mismatch");
}

fn new_server(data_path: &str, port: u16) -> Value {
    json!({
        "dataPath": data_path,
        "edition": "fivemLegacy",
        "port": port,
        "maxClients": 48,
    })
}

#[tokio::test]
async fn a_new_server_is_written_in_an_empty_folder_takes_its_key_at_the_cfg_step_and_is_saved() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let fresh = server.dir.path().join("fresh");
    let fresh = fresh.to_str().unwrap();
    let port = listener().local_addr().unwrap().port();
    let cfg =
        json!({ "dataPath": fresh, "cfgFile": "server.cfg", "edition": "fivemLegacy", "onesync": "on" });

    let checked = server
        .call(
            Method::POST,
            NEW_CHECK,
            Some(&owner),
            Some(json!({ "dataPath": fresh, "port": port })),
        )
        .await;
    let created = server
        .call(Method::POST, NEW, Some(&owner), Some(new_server(fresh, port)))
        .await;
    let keyless = server
        .call(Method::POST, CFG, Some(&owner), Some(cfg.clone()))
        .await;

    assert_eq!(checked.status, StatusCode::OK, "{}", checked.text);
    assert_eq!(
        checked.json(),
        json!({
            "problem": null,
            "pathProblem": null,
            "exists": false,
            "portProblem": null,
            "portHolder": null,
        })
    );
    assert_eq!(created.status, StatusCode::OK, "{}", created.text);
    assert_eq!(created.json()["problem"], Value::Null);
    assert_eq!(created.json()["detectedCfg"], "server.cfg");
    assert_eq!(created.json()["resources"]["resources"], 1);
    let path = server.dir.path().join("fresh/server.cfg");
    let written = fs::read_to_string(&path).unwrap();
    assert!(
        written.contains(&format!("endpoint_add_udp \"0.0.0.0:{port}\"")),
        "{written}"
    );
    assert!(!written.contains("sv_licenseKey"), "{written}");
    assert_eq!(keyless.json()["facts"]["licence"], "missing");
    let audited = server.audited("server_created").await;
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0]["target"], fresh);
    assert_eq!(
        audited[0]["details"],
        json!({ "edition": "fivemLegacy", "port": port, "maxClients": 48 })
    );

    let keyed = server
        .call(
            Method::PUT,
            LICENCE,
            Some(&owner),
            Some(json!({ "cfg": cfg, "key": NEW_KEY })),
        )
        .await;
    let again = server
        .call(Method::POST, NEW, Some(&owner), Some(new_server(fresh, port)))
        .await;
    let saved = server
        .call(Method::PUT, SETUP, Some(&owner), Some(change(fresh, None)))
        .await;

    assert_eq!(keyed.status, StatusCode::OK, "{}", keyed.text);
    assert_eq!(keyed.json()["facts"]["licence"], "set");
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains(&format!("sv_licenseKey \"{NEW_KEY}\""))
    );
    assert_eq!(
        again.json(),
        json!({ "code": "new_server_refused", "params": { "folder": "notEmpty", "pathProblem": null } })
    );
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text);
}

#[tokio::test]
async fn a_new_server_is_refused_where_observer_does_not_write_and_nothing_is_written() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let live = server.server_folder("live", &endpoints(&free_address()));
    let observer_data = server.dir.path().join("data");
    fs::create_dir_all(&observer_data).unwrap();
    let inside = observer_data.join("server-data");
    let fresh = server.dir.path().join("fresh");
    let fresh_path = fresh.to_str().unwrap();
    let refused = |reply: &super::Reply| (reply.status, reply.json());
    let call = |body: Value| server.call(Method::POST, NEW, Some(&owner), Some(body));

    let not_empty = call(new_server(&live, 30120)).await;
    let own = call(new_server(inside.to_str().unwrap(), 30120)).await;
    let relative = call(new_server("server-data", 30120)).await;
    let panel = call(new_server(fresh_path, 41975)).await;
    let reserved = call(new_server(fresh_path, 40120)).await;
    let mut crowded = new_server(fresh_path, 30120);
    crowded["maxClients"] = json!(2049);
    let crowded = call(crowded).await;
    // The key is the cfg step's: creation takes none.
    let mut keyed = new_server(fresh_path, 30120);
    keyed["licenceKey"] = json!(NEW_KEY);
    let keyed = call(keyed).await;
    let checked = server
        .call(
            Method::POST,
            NEW_CHECK,
            Some(&owner),
            Some(json!({ "dataPath": live, "port": 40125 })),
        )
        .await;

    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    assert_eq!(
        refused(&not_empty),
        (
            unprocessable,
            json!({ "code": "new_server_refused", "params": { "folder": "notEmpty", "pathProblem": null } })
        )
    );
    assert_eq!(own.json()["params"]["folder"], "insideObserver");
    assert_eq!(
        relative.json()["params"],
        json!({ "folder": "invalidPath", "pathProblem": "notAbsolute" })
    );
    assert_eq!(
        refused(&panel),
        (
            unprocessable,
            json!({ "code": "new_server_refused", "params": { "port": "panel" } })
        )
    );
    assert_eq!(reserved.json()["params"], json!({ "port": "reserved" }));
    assert_eq!(crowded.json()["params"], json!({ "maxClients": 2049 }));
    assert_eq!(keyed.code(), "invalid_request");
    assert!(!keyed.text.contains(NEW_KEY));
    assert_eq!(checked.json()["problem"], "notEmpty");
    assert_eq!(checked.json()["portProblem"], "reserved");
    assert!(!fresh.exists());
    assert!(!inside.exists());
    assert_eq!(fs::read_dir(&live).unwrap().count(), 2);
    assert_eq!(server.audited("server_created").await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_licence_key_is_written_in_the_cfg_the_setup_checks_and_goes_nowhere_else() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let grace = server.member(&owner, "grace", "fff").await;
    let address = free_address();
    let live = server.server_folder(
        "live",
        &format!("endpoint_add_tcp \"{address}\"\nendpoint_add_udp \"{address}\"\nensure chat\n"),
    );
    let empty = server.dir.path().join("empty");
    fs::create_dir_all(empty.join("resources")).unwrap();
    let cfg = |data_path: &str| json!({ "dataPath": data_path, "cfgFile": "server.cfg", "edition": "fivemLegacy", "onesync": "on" });
    let change = |data_path: &str, key: &str| json!({ "cfg": cfg(data_path), "key": key });
    let new_key = "cfxk_ObserverLabFixture_n3w";

    let before = server
        .call(Method::POST, CFG, Some(&owner), Some(cfg(&live)))
        .await;
    let by_grace = server
        .call(Method::PUT, LICENCE, Some(&grace), Some(change(&live, new_key)))
        .await;
    let misshapen = server
        .call(
            Method::PUT,
            LICENCE,
            Some(&owner),
            Some(change(&live, "changeme")),
        )
        .await;
    let no_folder = server
        .call(
            Method::PUT,
            LICENCE,
            Some(&owner),
            Some(change(empty.to_str().unwrap(), new_key)),
        )
        .await;
    let written = server
        .call(Method::PUT, LICENCE, Some(&owner), Some(change(&live, new_key)))
        .await;
    server.clock.advance(SignedDuration::from_mins(11));
    let later = server
        .call(Method::PUT, LICENCE, Some(&owner), Some(change(&live, new_key)))
        .await;

    assert_eq!(before.json()["facts"]["licence"], "missing");
    assert_eq!(by_grace.code(), "owner_only");
    assert_eq!(misshapen.code(), "invalid_licence_key");
    assert_eq!(no_folder.status, StatusCode::OK, "{}", no_folder.text);
    assert_eq!(no_folder.json()["folder"], "emptyResources");
    assert!(!empty.join("server.cfg").exists());
    assert_eq!(written.status, StatusCode::OK, "{}", written.text);
    let report = written.json();
    assert_eq!(report["facts"]["licence"], "set");
    assert!(
        !report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["kind"] == "licenceMissing")
    );
    assert!(!written.text.contains("cfxk_"));
    assert_eq!(
        fs::read_to_string(std::path::Path::new(&live).join("server.cfg")).unwrap(),
        format!(
            "endpoint_add_tcp \"{address}\"\nendpoint_add_udp \"{address}\"\nsv_licenseKey \"{new_key}\"\nensure chat\n"
        )
    );
    let changes = server.audited("server_cfg_changed").await;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["target"], "server.cfg");
    assert_eq!(changes[0]["details"]["licenceKey"], true);
    assert!(!changes[0].to_string().contains("cfxk_"));
    assert_eq!(later.code(), "reauth_required");
}

/// Every route of the setup is gated: the route table's own tests go through them too.
#[test]
fn the_route_table_declares_the_setup_routes_owner_only() {
    let gates: Vec<_> = routes()
        .into_iter()
        .filter(|route| route.path.starts_with("/servers/{server}/setup"))
        .map(|route| (route.method, route.path, route.gate))
        .collect();

    assert_eq!(
        gates,
        [
            (Method::POST, "/servers/{server}/setup/folder", Gate::Owner),
            (Method::POST, "/servers/{server}/setup/cfg", Gate::Owner),
            (Method::POST, "/servers/{server}/setup/folders", Gate::Owner),
            (Method::POST, "/servers/{server}/setup/files", Gate::Owner),
            (Method::POST, "/servers/{server}/setup/cfg/text", Gate::Owner),
            (
                Method::PUT,
                "/servers/{server}/setup/licence",
                Gate::ReauthenticatedOwner
            ),
            (Method::POST, "/servers/{server}/setup/discover", Gate::Owner),
            (Method::GET, "/servers/{server}/setup/prerequisites", Gate::Owner),
            (Method::POST, "/servers/{server}/setup/new/check", Gate::Owner),
            (
                Method::POST,
                "/servers/{server}/setup/new",
                Gate::ReauthenticatedOwner
            ),
            (Method::PUT, "/servers/{server}/setup", Gate::ReauthenticatedOwner),
        ]
    );
}
