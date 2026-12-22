//! `observer run` as it ships: the built binary against the fake FXServer, driven over HTTP the
//! way the panel drives it, then asked to stop the way a service manager or a terminal does.
// The helpers below are test code too, though not inside a `#[test]` function.
#![allow(clippy::unwrap_used, clippy::expect_used)]

// The fake's tests hold their ports the same way.
#[path = "../../fake-fxserver/tests/common/mod.rs"]
mod common;

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::Port;
use observer_domain::edition::ServerProgram;
use observer_domain::live::{self, CLOSE_SESSION_ENDED};
use observer_domain::permissions::Permissions;
use observer_domain::views;
use observer_fxserver::hook;
use observer_fxserver::layout::{Flavour, Layout};
use observer_store::Database;
use observer_store::artifacts::{self, ArtifactState};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio_tungstenite::tungstenite;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const WAIT: Duration = Duration::from_secs(30);
const PASSWORD: &str = "correct horse battery staple";

/// `cargo test --workspace` builds the fake for its own tests, next to Observer.
fn fake() -> PathBuf {
    let observer = Path::new(env!("CARGO_BIN_EXE_observer"));
    let fake = observer.with_file_name(format!("fake-fxserver{}", std::env::consts::EXE_SUFFIX));
    assert!(
        fake.is_file(),
        "{} is missing: run the workspace's tests, or `cargo build -p fake-fxserver` first",
        fake.display()
    );
    fake
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct Reply {
    status: u16,
    cookie: Option<String>,
    body: Value,
}

/// One HTTP/1.1 exchange, as the panel would send it.
fn call(
    port: u16,
    method: &str,
    path: &str,
    session: Option<&(String, String)>,
    body: Option<Value>,
) -> Reply {
    let body = body.map(|body| body.to_string()).unwrap_or_default();
    exchange(port, method, path, session, "application/json", body.as_bytes())
}

/// [`call`], with a body of any type.
fn exchange(
    port: u16,
    method: &str,
    path: &str,
    session: Option<&(String, String)>,
    content_type: &str,
    body: &[u8],
) -> Reply {
    let mut request = format!(
        "{method} /api{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Content-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some((cookie, key)) = session {
        let _ = write!(request, "Cookie: {cookie}\r\nX-Observer-Session-Key: {key}\r\n");
    }
    request.push_str("\r\n");
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let cookie = head
        .lines()
        .filter_map(|line| {
            line.strip_prefix("set-cookie: ")
                .or_else(|| line.strip_prefix("Set-Cookie: "))
        })
        .map(|cookie| cookie.split(';').next().unwrap().to_owned())
        .next();
    let body = serde_json::from_str(body).unwrap_or(Value::Null);
    Reply { status, cookie, body }
}

struct Observer {
    dir: TempDir,
    port: u16,
    /// Its panel's port and those of the servers it runs, held until it is gone, through its
    /// restarts too.
    claims: Vec<Port>,
    process: Child,
    /// What Observer prints, line by line: the setup link on stdout, its log on stderr.
    lines: mpsc::Receiver<String>,
    /// The threads that copy it, which hold `observer.out` and `observer.err` open.
    tees: Vec<JoinHandle<()>>,
}

/// Copies what Observer prints on `stream` to `file`, and passes each line on, until Observer ends.
fn tee(
    stream: impl Read + Send + 'static,
    mut file: fs::File,
    lines: mpsc::Sender<String>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let _ = writeln!(file, "{line}");
            let _ = lines.send(line);
        }
    })
}

impl Observer {
    /// Observer on a data folder of its own, as it first starts there, its `observer.toml` ending
    /// with `extra`.
    fn spawn_with(extra: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let claim = Port::free();
        let port = claim.number;
        // Updates stay off: no test reaches GitHub.
        let extra = if extra.contains("[features]\n") {
            extra.replace("[features]\n", "[features]\nupdates = \"off\"\n")
        } else {
            format!("{extra}\n[features]\nupdates = \"off\"\n")
        };
        fs::write(
            dir.path().join("observer.toml"),
            format!("data_dir = \"data\"\n\n[http]\nlisten = \"127.0.0.1:{port}\"\n{extra}"),
        )
        .unwrap();
        let (process, lines, tees) = Self::run_in(dir.path());
        Self {
            dir,
            port,
            claims: vec![claim],
            process,
            lines,
            tees,
        }
    }

    /// Kills this Observer and starts another on the same folder and configuration.
    fn respawn(&mut self) {
        self.kill();
        (self.process, self.lines, self.tees) = Self::run_in(self.dir.path());
    }

    /// `observer run` on the configuration in `dir`, what it prints going to files there too.
    fn run_in(dir: &Path) -> (Child, mpsc::Receiver<String>, Vec<JoinHandle<()>>) {
        let config = dir.join("observer.toml");
        let mut process = Command::new(env!("CARGO_BIN_EXE_observer"))
            .args(["--config", config.to_str().unwrap(), "run"])
            // A test has no one at the host to show a window to.
            .args(cfg!(windows).then_some("--no-window"))
            .env_remove("INVOCATION_ID")
            .env_remove("NOTIFY_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (lines, printed) = mpsc::channel();
        let file = |name| fs::File::create(dir.join(name)).unwrap();
        let tees = vec![
            tee(
                process.stdout.take().unwrap(),
                file("observer.out"),
                lines.clone(),
            ),
            tee(process.stderr.take().unwrap(), file("observer.err"), lines),
        ];
        (process, printed, tees)
    }

    /// Waits for Observer to print a line holding `text`, and returns that line.
    fn printed(&self, text: &str) -> String {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|error| panic!("Observer never printed `{text}`: {error}\n{}", self.log()));
            if line.contains(text) {
                return line;
            }
        }
    }

    /// An Observer of its own data folder, whose owner `ada` the setup link created.
    fn start() -> (Self, (String, String)) {
        Self::start_with("")
    }

    /// [`Observer::start`], its `observer.toml` ending with `extra`.
    fn start_with(extra: &str) -> (Self, (String, String)) {
        let observer = Self::spawn_with(extra);
        // Observer prints the setup link on its first start, to the terminal only.
        let link = observer.printed("/setup#");
        let token = link.split_once("/setup#").unwrap().1.trim();
        let port = observer.port;
        wait_for("the panel answering", || {
            TcpStream::connect(("127.0.0.1", port)).is_ok()
        });

        let setup = json!({ "token": token, "username": "ada", "password": PASSWORD });
        let reply = call(port, "POST", "/setup", None, Some(setup));
        assert_eq!(reply.status, 201, "{}", reply.body);
        let session = (
            reply.cookie.unwrap(),
            reply.body["sessionKey"].as_str().unwrap().to_owned(),
        );
        let reauth = call(
            port,
            "POST",
            "/auth/reauth",
            Some(&session),
            Some(json!({ "password": PASSWORD })),
        );
        assert_eq!(reauth.status, 204, "{}", reauth.body);
        (observer, session)
    }

    /// A build holding the fake in Observer's artifacts folder, and a data folder whose cfgs
    /// print their own name.
    fn lay_out_fake(&mut self) -> (PathBuf, PathBuf) {
        let build = self.dir.path().join("data/artifacts/35245");
        let program = if cfg!(windows) {
            build.join("FXServer.exe")
        } else {
            build.join("alpine/opt/cfx-server/ld-musl-x86_64.so.1")
        };
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::copy(fake(), &program).unwrap();
        let data = self.dir.path().join("server-data");
        fs::create_dir_all(&data).unwrap();
        let endpoint = Port::free();
        fs::write(
            data.join("server.cfg"),
            format!(
                "endpoint_add_tcp \"127.0.0.1:{0}\"\nendpoint_add_udp \"127.0.0.1:{0}\"\n",
                endpoint.number
            ),
        )
        .unwrap();
        self.claims.push(endpoint);
        for cfg in ["a.cfg", "b.cfg"] {
            fs::write(
                data.join(cfg),
                format!("exec server.cfg\nfake_print running {cfg}\n"),
            )
            .unwrap();
        }
        (build, data)
    }

    /// `work` on the database of the running Observer, opened from this process as `observer user`
    /// opens it: the running Observer hears nothing of it.
    fn on_database<T, F: Future<Output = T>>(&self, work: impl FnOnce(Database) -> F) -> T {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let data = self.dir.path().join("data");
        runtime.block_on(async move {
            let db = Database::open(data.join("observer.sqlite3"), data.join("backups"))
                .await
                .unwrap();
            let done = work(db.clone()).await;
            db.close().await.unwrap();
            done
        })
    }

    /// Makes the fake's build the one FXServer starts, in the database of the running Observer.
    fn select(&self, build: u32) {
        let state = ArtifactState {
            selected: Some(build),
            ..ArtifactState::default()
        };
        self.on_database(|db| async move {
            db.write(move |tx| {
                artifacts::save_state(
                    tx,
                    "default",
                    ServerProgram::FxServer,
                    &state,
                    jiff::Timestamp::now(),
                )
            })
            .await
            .unwrap();
        });
    }

    fn save(&self, session: &(String, String), data: &Path, cfg: &str) {
        save_launch(self.port, "", session, data, cfg);
    }

    /// What the console log files hold so far.
    fn console_log(&self) -> String {
        let dir = self.dir.path().join("data/logs/console");
        let Ok(files) = fs::read_dir(dir) else {
            return String::new();
        };
        files
            .filter_map(|file| fs::read_to_string(file.ok()?.path()).ok())
            .collect()
    }

    /// What Observer printed: the setup link on stdout, its log on stderr.
    fn log(&self) -> String {
        ["observer.out", "observer.err"]
            .map(|name| fs::read_to_string(self.dir.path().join(name)).unwrap_or_default())
            .concat()
    }

    #[cfg(unix)]
    fn signal(&self, signal: &str) {
        let sent = Command::new("kill")
            .args([signal, &self.process.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// Waits for Observer to end, and checks it went through its whole stop.
    #[cfg(unix)]
    fn stopped_gracefully(&mut self) {
        let deadline = Instant::now() + WAIT;
        let status = loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "Observer did not stop: {}", self.log());
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "{status:?}: {}", self.log());
        let log = self.log();
        assert!(
            log.contains("stopping Observer") && log.contains("Observer stopped"),
            "{log}"
        );
    }
}

/// Saves the launch settings of the default server reached at `base`, the empty string for this
/// Observer's own, `/nodes/<id>` for a node's through its hub.
fn save_launch(port: u16, base: &str, session: &(String, String), data: &Path, cfg: &str) {
    let launch = format!("{base}/servers/default/launch");
    let stored = call(port, "GET", &launch, Some(session), None);
    assert_eq!(stored.status, 200, "{}", stored.body);
    let settings = json!({
        "dataPath": data.to_str().unwrap(),
        "cfgFile": cfg,
        "edition": "fivemLegacy",
        "onesync": "on",
        "autoStart": false,
        "txadminEvents": false,
        "extraArguments": [{ "name": "fake_heartbeat_ms", "value": "200" }],
    });
    let change = json!({ "settings": settings, "version": stored.body["version"] });
    let saved = call(port, "PUT", &launch, Some(session), Some(change));
    assert_eq!(saved.status, 200, "{}", saved.body);
}

impl Drop for Observer {
    /// Kills Observer, then removes its folder, which fails the test should anything stay behind:
    /// Windows keeps a file a process holds, and `TempDir` would say nothing.
    fn drop(&mut self) {
        self.kill();
        // FXServer goes with Observer's job, a moment after Observer itself.
        let deadline = Instant::now() + WAIT;
        while observer_platform::processes_in(self.dir.path()).is_ok_and(|left| !left.is_empty())
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Err(error) = fs::remove_dir_all(self.dir.path())
            && !std::thread::panicking()
        {
            panic!("{} stays behind: {error}", self.dir.path().display());
        }
    }
}

#[test]
fn observer_run_restarts_a_crashed_server_with_the_settings_saved_meanwhile_and_stops_with_it() {
    let (mut observer, owner) = Observer::start();
    let (_, data) = observer.lay_out_fake();
    observer.select(35245);
    observer.save(&owner, &data, "a.cfg");

    let started = call(
        observer.port,
        "POST",
        "/servers/default/start",
        Some(&owner),
        None,
    );
    assert_eq!(started.status, 204, "{}", started.body);
    wait_for("a.cfg running", || {
        observer.console_log().contains("] running a.cfg")
    });
    observer.save(&owner, &data, "b.cfg");
    let crash = json!({ "line": "fake_crash 3" });
    let crashed = call(
        observer.port,
        "POST",
        "/servers/default/console",
        Some(&owner),
        Some(crash),
    );
    assert_eq!(crashed.status, 200, "{}", crashed.body);

    wait_for("the restart after the crash running b.cfg", || {
        observer.console_log().contains("] running b.cfg")
    });
    let log = observer.console_log();
    assert!(
        log.find("FXServer exited").unwrap() < log.find("] running b.cfg").unwrap(),
        "{log}"
    );

    #[cfg(unix)]
    stops_gracefully_on_sigterm(observer);
}

/// The bytes a route answers, which need not be text.
fn download(port: u16, path: &str, session: &(String, String)) -> (u16, Vec<u8>) {
    let (cookie, key) = session;
    let request = format!(
        "GET /api{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Cookie: {cookie}\r\nX-Observer-Session-Key: {key}\r\nConnection: close\r\n\r\n"
    );
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap();
    let head = String::from_utf8_lossy(&response[..end]).into_owned();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, response[end + 4..].to_vec())
}

const KAITO: &str = "license:00000000000000000000000000000000000000a1";
const MIRA: &str = "license:00000000000000000000000000000000000000b2";

#[test]
fn a_death_between_marked_players_is_recorded_with_both_views_and_read_from_the_panel() {
    let (mut observer, owner) = Observer::start();
    let (_, data) = observer.lay_out_fake();
    observer.select(35245);
    observer.save(&owner, &data, "a.cfg");
    let send =
        |method: &str, path: &str, body: Option<Value>| call(observer.port, method, path, Some(&owner), body);
    for feature in ["views", "recordings"] {
        let on = send(
            "PUT",
            &format!("/features/{feature}"),
            Some(json!({ "enabled": true })),
        );
        assert_eq!(on.status, 200, "{}", on.body);
    }
    for license in [KAITO, MIRA] {
        let path = format!("/servers/default/recordings/marks/{license}");
        let marked = send("PUT", &path, Some(json!({ "note": null })));
        assert_eq!(marked.status, 200, "{}", marked.body);
    }
    let started = send("POST", "/servers/default/start", None);
    assert_eq!(started.status, 204, "{}", started.body);
    wait_for("a.cfg running", || {
        observer.console_log().contains("] running a.cfg")
    });
    for (name, license) in [("Kaito", KAITO), ("Mira", MIRA)] {
        let line = json!({ "line": format!("fake_join {name} {license}") });
        let joined = send("POST", "/servers/default/console", Some(line));
        assert_eq!(joined.status, 200, "{}", joined.body);
    }
    wait_for("both marked players keeping their view", || {
        let log = observer.console_log();
        log.contains("buffering 1") && log.contains("buffering 2")
    });
    let died = send(
        "POST",
        "/servers/default/console",
        Some(json!({ "line": "fake_die 1 2" })),
    );
    assert_eq!(died.status, 200, "{}", died.body);
    wait_for("the recording in the list", || {
        send("GET", "/servers/default/recordings", None).body["recordings"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
    });

    let list = send("GET", "/servers/default/recordings", None).body;
    let recording = &list["recordings"][0];
    assert_eq!(recording["victim"]["name"], "Kaito", "{list}");
    assert_eq!(recording["victim"]["license"], KAITO);
    assert_eq!(recording["killer"]["name"], "Mira");
    assert_eq!(recording["parts"], json!(["victim", "killer"]));
    assert_eq!(recording["complete"], true);
    assert_eq!(recording["cause"], "-1569615261");
    assert_eq!(list["usedBytes"], recording["bytes"]);
    let id = recording["id"].as_str().unwrap();
    let (status, bytes) = download(
        observer.port,
        &format!("/servers/default/recordings/{id}/victim"),
        &owner,
    );
    assert_eq!(status, 200);
    assert_eq!(bytes.len() as u64 * 2, recording["bytes"].as_u64().unwrap());
    assert_eq!(bytes[0], 2, "the stream's settings first");
    assert!(
        observer
            .dir
            .path()
            .join(format!("data/recordings/{id}/killer.pov"))
            .is_file()
    );
    let audit = send("GET", "/audit?action=recording_viewed", None).body;
    assert!(audit.to_string().contains("recording_viewed"), "{audit}");
}

/// What a service manager does to stop Observer, and FXServer with it.
#[cfg(unix)]
fn stops_gracefully_on_sigterm(mut observer: Observer) {
    observer.signal("-TERM");

    observer.stopped_gracefully();
    assert!(observer.console_log().contains("-> Quitting: shutdown"));
}

#[cfg(unix)]
#[test]
fn a_ctrl_c_while_observer_starts_stops_it_gracefully_rather_than_kill_it() {
    let mut observer = Observer::spawn_with("");
    // Printed once stop requests are caught, before the database is even open.
    observer.printed("starting Observer");

    observer.signal("-INT");

    observer.stopped_gracefully();
}

/// The owner turned the duplicate archetypes fix on: before FXServer starts, the work under the
/// supervisor takes the duplicate out of the server folder, says so in the console, and the Tools
/// page lists the change.
#[test]
fn observer_run_fixes_duplicate_archetypes_before_fxserver_starts_once_the_owner_turned_it_on() {
    let (mut observer, owner) = Observer::start();
    let (_, data) = observer.lay_out_fake();
    let camp = data.join("resources/props/stream/camp.ytyp");
    fs::create_dir_all(camp.parent().unwrap()).unwrap();
    fs::write(
        data.join("resources/props/fxmanifest.lua"),
        "fx_version 'cerulean'\ngame 'gta5'\n",
    )
    .unwrap();
    fs::write(
        &camp,
        observer_gamefiles::testing::ytyp("camp", &["marshmallow", "stick", "marshmallow"]),
    )
    .unwrap();
    fs::write(
        data.join("c.cfg"),
        "exec server.cfg\nensure props\nfake_print running c.cfg\n",
    )
    .unwrap();
    observer.select(35245);
    observer.save(&owner, &data, "c.cfg");
    let settings = json!({
        "settings": { "atStart": "fix", "differences": "identical", "escrowed": "skip", "excluded": [] },
        "version": null,
    });
    let saved = call(
        observer.port,
        "PUT",
        "/servers/default/tools/duplicate-archetypes/settings",
        Some(&owner),
        Some(settings),
    );
    assert_eq!(saved.status, 200, "{}", saved.body);

    let started = call(
        observer.port,
        "POST",
        "/servers/default/start",
        Some(&owner),
        None,
    );
    assert_eq!(started.status, 204, "{}", started.body);
    wait_for("c.cfg running", || {
        observer.console_log().contains("] running c.cfg")
    });

    let log = observer.console_log();
    let fixed = log
        .find("tools | duplicate archetypes: fixed 1 duplicate archetype")
        .unwrap_or_else(|| panic!("{log}"));
    assert!(fixed < log.find("] running c.cfg").unwrap(), "{log}");
    let archetypes = observer_gamefiles::ytyp::read(&fs::read(&camp).unwrap())
        .unwrap()
        .archetypes
        .len();
    assert_eq!(archetypes, 2);
    let page = call(observer.port, "GET", "/servers/default/tools", Some(&owner), None);
    assert_eq!(page.body["tools"][0]["open"].as_array().unwrap().len(), 1);
    assert_eq!(page.body["tools"][0]["lastRun"]["trigger"], "start");
}

/// SFTP's port opens with Observer, closes as soon as the owner turns SFTP off in the panel, and
/// stays closed when Observer starts again.
#[test]
fn sftp_turned_off_in_the_panel_closes_its_port_at_once_and_at_the_next_start() {
    let claim = Port::free();
    let sftp = claim.number;
    let (mut observer, owner) = Observer::start_with(&format!("\n[sftp]\nlisten = \"127.0.0.1:{sftp}\"\n"));
    assert!(
        TcpStream::connect(("127.0.0.1", sftp)).is_ok(),
        "{}",
        observer.log()
    );

    let off = json!({ "enabled": false });
    let switched = call(observer.port, "PUT", "/features/sftp", Some(&owner), Some(off));

    assert_eq!(switched.status, 200, "{}", switched.body);
    assert!(
        TcpStream::connect(("127.0.0.1", sftp)).is_err(),
        "the port is closed by the time the panel hears back"
    );
    let stopped = observer.printed("turned off; its tasks stopped");
    assert!(stopped.contains("sftp"), "{stopped}");
    // The accesses stay readable, to revoke a leaked key; the live sessions do not.
    let files = call(observer.port, "GET", "/files/sessions", Some(&owner), None);
    assert_eq!(files.status, 404, "{}", files.body);
    assert_eq!(files.body["code"], "feature_disabled");

    observer.respawn();

    let off = observer.printed("optional features off");
    assert!(off.contains("sftp"), "{off}");
    let port = observer.port;
    wait_for("the panel answering again", || {
        TcpStream::connect(("127.0.0.1", port)).is_ok()
    });
    assert!(!observer.log().contains("SFTP listening"), "{}", observer.log());
    assert!(
        TcpListener::bind(("127.0.0.1", sftp)).is_ok(),
        "nothing holds SFTP's port"
    );
}

/// Without `[sftp]` in `observer.toml`, the owner gives SFTP its address in the panel: the port
/// opens at once and moves with the address. A port another program holds is held against SFTP,
/// never against Observer, and the address outlives Observer until it is taken back.
#[test]
fn sftp_takes_its_address_from_the_panel_and_its_port_follows_without_a_restart() {
    let (mut observer, owner) = Observer::start();
    let panel = observer.port;
    let give = |port: u16| {
        let listen = json!({ "listen": format!("127.0.0.1:{port}") });
        call(panel, "PUT", "/settings/sftp", Some(&owner), Some(listen))
    };
    let claims = (Port::free(), Port::free());
    let (first, second) = (claims.0.number, claims.1.number);

    let waiting = call(panel, "GET", "/settings/sftp", Some(&owner), None);
    let given = give(first);
    let opened = TcpStream::connect(("127.0.0.1", first)).is_ok();
    let moved = give(second);

    assert_eq!(
        waiting.body,
        json!({ "listen": null, "pinned": false, "open": false, "fingerprint": null, "refused": null })
    );
    assert_eq!(given.status, 200, "{}", given.body);
    assert_eq!(given.body["open"], true, "{}", given.body);
    let fingerprint = given.body["fingerprint"].as_str().unwrap();
    assert!(fingerprint.starts_with("SHA256:"), "{fingerprint}");
    assert!(observer.log().contains(fingerprint), "the log names the same key");
    assert!(opened, "{}", observer.log());
    assert_eq!(moved.body["open"], true, "{}", moved.body);
    assert_eq!(
        moved.body["fingerprint"], fingerprint,
        "the key stays, wherever the port is"
    );
    assert!(TcpStream::connect(("127.0.0.1", second)).is_ok());
    assert!(
        TcpListener::bind(("127.0.0.1", first)).is_ok(),
        "the port it left is free by the time the panel hears back"
    );

    let claim = Port::free();
    let taken = claim.number;
    let held = TcpListener::bind(("127.0.0.1", taken)).unwrap();
    let refused = give(taken);
    let switches = call(panel, "GET", "/features", Some(&owner), None);
    drop(held);
    let again = give(taken);

    assert_eq!(refused.status, 200, "{}", refused.body);
    assert_eq!(refused.body["open"], false, "{}", refused.body);
    assert!(refused.body["refused"].is_string(), "{}", refused.body);
    let sftp = &switches.body["features"][0];
    assert_eq!(
        (&sftp["running"], &sftp["held"]),
        (&json!(false), &json!("portRefused"))
    );
    assert_eq!(again.body["open"], true, "{}", again.body);
    assert_eq!(again.body["refused"], Value::Null);

    observer.respawn();
    wait_for(
        "SFTP listening where the owner said, after a restart of Observer",
        || TcpStream::connect(("127.0.0.1", taken)).is_ok(),
    );
    let back = json!({ "listen": null });
    let taken_back = call(observer.port, "PUT", "/settings/sftp", Some(&owner), Some(back));

    assert_eq!(taken_back.status, 200, "{}", taken_back.body);
    assert_eq!(taken_back.body["listen"], Value::Null);
    assert!(
        TcpListener::bind(("127.0.0.1", taken)).is_ok(),
        "the port is closed by the time the panel hears back"
    );
}

/// `[features] sftp = "off"` keeps SFTP's port closed though `[sftp]` names it, and even the
/// owner's session cannot open it: the refusal is audited.
#[test]
fn a_feature_observer_toml_turns_off_never_runs_and_the_panel_cannot_turn_it_on() {
    let claim = Port::free();
    let sftp = claim.number;
    let (observer, owner) = Observer::start_with(&format!(
        "\n[sftp]\nlisten = \"127.0.0.1:{sftp}\"\n\n[features]\nsftp = \"off\"\n"
    ));

    let on = json!({ "enabled": true });
    let refused = call(observer.port, "PUT", "/features/sftp", Some(&owner), Some(on));
    let audit = call(
        observer.port,
        "GET",
        "/audit?action=feature_changed",
        Some(&owner),
        None,
    );

    assert_eq!(refused.status, 403, "{}", refused.body);
    assert_eq!(refused.body["code"], "feature_locked");
    let entry = &audit.body["entries"][0];
    assert_eq!(entry["target"], "sftp", "{}", audit.body);
    assert_eq!(entry["outcome"], "denied");
    assert!(
        TcpListener::bind(("127.0.0.1", sftp)).is_ok(),
        "SFTP's port was never bound"
    );
    let log = observer.log();
    assert!(
        log.contains("optional features off") && !log.contains("SFTP listening"),
        "{log}"
    );
}

/// The owner turns Debug on: the next start puts Observer's two lines into the build's scheduler,
/// what a resource counts reads on the Events page, and a started resource that runs no Lua on the
/// server is named as one that does not report. The bridge, Observer's own, is neither.
#[test]
fn debug_turned_on_in_the_panel_counts_from_the_next_start_and_reads_on_its_pages() {
    let (mut observer, owner) = Observer::start();
    let (build, data) = observer.lay_out_fake();
    let scheduler = hook::scheduler(&Layout::new(&build, Flavour::HOST));
    fs::create_dir_all(scheduler.parent().unwrap()).unwrap();
    fs::write(
        &scheduler,
        "Citizen.SetEventRoutine(function() end)
",
    )
    .unwrap();
    for resource in ["chat", "clothes"] {
        let folder = data.join("resources").join(resource);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("fxmanifest.lua"),
            "fx_version 'cerulean'
game 'gta5'
",
        )
        .unwrap();
    }
    fs::write(
        data.join("d.cfg"),
        "exec server.cfg
set fake_debug_silent clothes
ensure chat
ensure clothes
         fake_print running d.cfg
",
    )
    .unwrap();
    observer.select(35245);
    observer.save(&owner, &data, "d.cfg");
    let get = |path: &str| call(observer.port, "GET", path, Some(&owner), None);
    let post = |path: &str, body: Option<Value>| call(observer.port, "POST", path, Some(&owner), body);

    let said_off = get("/servers/default/debug/status");
    let off = get("/servers/default/debug/events?window=1m");
    let on = json!({ "enabled": true });
    let turned_on = call(observer.port, "PUT", "/features/debug", Some(&owner), Some(on));
    assert_eq!(turned_on.status, 200, "{}", turned_on.body);
    let started = post("/servers/default/start", None);
    assert_eq!(started.status, 204, "{}", started.body);
    wait_for("the resources' first reports", || {
        let status = get("/servers/default/debug/status").body;
        status["reporting"] == 1 && status["silentCount"] == 1
    });
    let row = json!({ "line": "fake_debug chat ev toA chat:addMessage 4 1240 310 0" });
    let typed = post("/servers/default/console", Some(row));
    assert_eq!(typed.status, 200, "{}", typed.body);
    wait_for("the chat's event on the page", || {
        get("/servers/default/debug/events?window=1m").body["events"][0]["name"] == "chat:addMessage"
    });

    assert_eq!(said_off.status, 200, "{}", said_off.body);
    assert_eq!(said_off.body["state"], "off");
    assert_eq!(off.status, 404, "{}", off.body);
    assert_eq!(off.body["code"], "feature_disabled");
    let counted = fs::read_to_string(&scheduler).unwrap();
    assert!(counted.starts_with("--[[obs:hook:head "), "{counted}");
    let page = get("/servers/default/debug/events?window=1m").body;
    assert_eq!(page["status"]["state"], "counting", "{page}");
    assert_eq!(
        page["status"]["silent"],
        json!(["clothes"]),
        "the bridge is no resource of the server's"
    );
    let event = &page["events"][0];
    assert_eq!(
        (
            &event["way"],
            &event["resources"],
            &event["count"],
            &event["bytes"]
        ),
        (&json!("toAll"), &json!(["chat"]), &json!(4), &json!(1240))
    );
    assert_eq!(page["totals"]["toClients"], json!({ "count": 4, "bytes": 1240 }));
}

/// `observer user reset-password` and `reset-two-factor` run in a process of their own: they end
/// the account's sessions in the database, and the Observer that runs hears nothing of it. A view
/// the account watches ends all the same, at its socket's next ping.
#[test]
fn a_view_ends_by_its_next_ping_once_another_process_ends_the_viewer_s_session() {
    let (mut observer, owner) = Observer::start();
    let (_, data) = observer.lay_out_fake();
    observer.select(35245);
    observer.save(&owner, &data, "a.cfg");
    let api =
        |method: &str, path: &str, body: Option<Value>| call(observer.port, method, path, Some(&owner), body);
    let turned_on = api("PUT", "/features/views", Some(json!({ "enabled": true })));
    assert_eq!(turned_on.status, 200, "{}", turned_on.body);
    let livekit = json!({
        "url": format!("ws://127.0.0.1:{}", fake_livekit()),
        "apiKey": "APIkey",
        "apiSecret": "Sx9secretOfTheServer",
    });
    let set_up = api("PUT", "/settings/livekit", Some(livekit));
    assert_eq!(set_up.status, 200, "{}", set_up.body);
    let started = api("POST", "/servers/default/start", None);
    assert_eq!(started.status, 204, "{}", started.body);
    let join = json!({ "line": "fake_join Grace" });
    wait_for("the console taking a line", || {
        api("POST", "/servers/default/console", Some(join.clone())).status == 200
    });
    let mut view = view(observer.port, &owner, 1);

    let ended = observer.on_database(|db| async move {
        db.write(|tx| {
            let ada = observer_store::users::find(tx, "ada")?.unwrap();
            observer_store::sessions::delete_for_user(tx, ada.id, None)
        })
        .await
        .unwrap()
    });

    assert_eq!(ended, 1);
    assert_eq!(closed(&mut view), Some(CLOSE_SESSION_ENDED));
}

impl Observer {
    fn answering(&self) {
        let port = self.port;
        wait_for("the panel answering", || {
            TcpStream::connect(("127.0.0.1", port)).is_ok()
        });
    }

    /// Ends this Observer at once, as a power cut or a crash would, and waits for what it printed.
    fn kill(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        for tee in self.tees.drain(..) {
            let _ = tee.join();
        }
    }

    /// Turns a feature on from the panel, then starts Observer again: such a feature runs from
    /// Observer's next start.
    fn turn_on(&mut self, session: &(String, String), feature: &str) {
        let path = format!("/features/{feature}");
        let reply = call(
            self.port,
            "PUT",
            &path,
            Some(session),
            Some(json!({ "enabled": true })),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
        self.respawn();
        self.answering();
    }

    /// The hub's audit copies of node `paris`: each entry's action and actor.
    fn copied(&self) -> Vec<(String, Option<String>)> {
        let copies = self.on_database(|db| async move {
            db.read(|conn| observer_store::nodes::copies(conn, "paris"))
                .await
                .unwrap()
        });
        copies
            .into_iter()
            .map(|entry| (entry.action, entry.actor_name))
            .collect()
    }
}

/// The account `new` its owner makes on `port`, signed in with a password of its own: its number
/// and its session.
fn account(port: u16, owner: &(String, String), new: Value) -> (i64, (String, String)) {
    let created = call(port, "POST", "/users", Some(owner), Some(new));
    assert_eq!(created.status, 201, "{}", created.body);
    let temporary = created.body["temporaryPassword"].as_str().unwrap().to_owned();
    let login = json!({ "username": created.body["user"]["username"], "password": temporary });
    let signed = call(port, "POST", "/auth/login", None, Some(login));
    assert_eq!(signed.status, 200, "{}", signed.body);
    let session = (
        signed.cookie.unwrap(),
        signed.body["sessionKey"].as_str().unwrap().to_owned(),
    );
    let change = json!({ "current": temporary, "next": PASSWORD });
    let changed = call(port, "POST", "/account/password", Some(&session), Some(change));
    assert!(changed.status < 300, "{}", changed.body);
    (created.body["user"]["id"].as_i64().unwrap(), session)
}

/// The channels of the lines of a page of the logs, or of a batch as it comes.
fn channels(lines: &Value) -> Vec<&str> {
    let lines = lines["lines"].as_array().unwrap();
    lines
        .iter()
        .map(|line| line["channel"].as_str().unwrap())
        .collect()
}

/// The hub's one node, as `GET /api/nodes` gives it.
fn node_at(hub: &Observer, session: &(String, String)) -> Value {
    let reply = call(hub.port, "GET", "/nodes", Some(session), None);
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["nodes"][0].clone()
}

type LiveSocket = tungstenite::WebSocket<TcpStream>;

/// A websocket the panel opens on `port`, at `path` under `/api`, in `protocol`.
fn socket(port: u16, session: &(String, String), path: &str, protocol: &str) -> LiveSocket {
    let ticket = call(port, "POST", "/auth/ws-ticket", Some(session), None);
    assert_eq!(ticket.status, 200, "{}", ticket.body);
    let url = format!(
        "ws://127.0.0.1:{port}/api{path}?ticket={}",
        ticket.body["ticket"].as_str().unwrap()
    );
    let mut request = url.into_client_request().unwrap();
    let headers = request.headers_mut();
    let header = |value: &str| tungstenite::http::HeaderValue::from_str(value).unwrap();
    headers.insert("origin", header(&format!("http://127.0.0.1:{port}")));
    headers.insert("cookie", header(&session.0));
    headers.insert("sec-websocket-protocol", header(protocol));
    let (socket, _) = tungstenite::client(request, TcpStream::connect(("127.0.0.1", port)).unwrap()).unwrap();
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    socket
}

/// The panel's websocket on `port`, past its `hello`.
fn live(port: u16, session: &(String, String)) -> LiveSocket {
    let mut socket = socket(port, session, "/ws", live::PROTOCOL);
    next(&mut socket, "hello", |message| message["type"] == "hello");
    socket
}

/// A LiveKit server's room API that takes every call, on a port of its own: Observer checks the
/// key with it, and closes there the rooms of the views that end. No game or panel reaches it.
fn fake_livekit() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                let mut stream = stream;
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
                );
            });
        }
    });
    port
}

/// The view of the player under `net_id` on `port`, past its `hello`, once there is one to watch.
fn view(port: u16, session: &(String, String), net_id: u32) -> LiveSocket {
    let path = format!("/servers/default/views/{net_id}");
    let mut refused = Value::Null;
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        let mut socket = socket(port, session, &path, views::PROTOCOL);
        let first = next(&mut socket, "where the view stands", |_| true);
        if first["type"] == "hello" {
            return socket;
        }
        refused = first;
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("the view never began: {refused}");
}

/// The next frame `socket` receives before `deadline`.
fn frame(socket: &mut LiveSocket, what: &str, deadline: Instant) -> tungstenite::Message {
    loop {
        assert!(Instant::now() < deadline, "the socket never said {what}");
        match socket.read() {
            Ok(frame) => return frame,
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => panic!("the socket failed before {what}: {error}"),
        }
    }
}

/// The next message `wanted` takes, skipping the others.
fn next(socket: &mut LiveSocket, what: &str, wanted: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        if let tungstenite::Message::Text(text) = frame(socket, what, deadline) {
            let message: Value = serde_json::from_str(text.as_str()).unwrap();
            if wanted(&message) {
                return message;
            }
        }
    }
}

/// The code `socket` closes with, past whatever it sends before.
fn closed(socket: &mut LiveSocket) -> Option<u16> {
    let deadline = Instant::now() + WAIT;
    loop {
        if let tungstenite::Message::Close(close) = frame(socket, "its close", deadline) {
            return close.map(|close| u16::from(close.code));
        }
    }
}

/// A message awaited, by what it is.
type Awaited<'a> = (&'a str, &'a dyn Fn(&Value) -> bool);

/// Reads until each of `wanted` took a message, in whatever order they come.
fn each_of(socket: &mut LiveSocket, wanted: &[Awaited<'_>]) {
    let mut left: Vec<_> = wanted.iter().collect();
    while !left.is_empty() {
        let what: Vec<&str> = left.iter().map(|(what, _)| *what).collect();
        let message = next(socket, &what.join(", "), |message| {
            left.iter().any(|(_, wanted)| wanted(message))
        });
        left.retain(|(_, wanted)| !wanted(&message));
    }
}

/// A message of the `nodes` topic whose node `paris` is in `state`.
fn paris_is(message: &Value, kind: &str, state: &str) -> bool {
    message["type"] == kind && message["topic"] == "nodes" && message["data"]["nodes"][0]["state"] == state
}

/// A hub and its node `paris`, each with its owner `ada`; the node runs the fake FXServer.
struct HubAndNode {
    hub: Observer,
    hub_owner: (String, String),
    node: Observer,
    node_owner: (String, String),
    data: PathBuf,
}

impl HubAndNode {
    fn start() -> Self {
        let claim = Port::free();
        let nodes_port = claim.number;
        let (mut hub, hub_owner) = Observer::start_with(&format!(
            "[hub]\nlisten = \"127.0.0.1:{nodes_port}\"\nurl = \"wss://127.0.0.1:{nodes_port}\"\n"
        ));
        hub.claims.push(claim);
        hub.turn_on(&hub_owner, "hub");
        let (mut node, node_owner) = Observer::start();
        node.turn_on(&node_owner, "node");
        let (_, data) = node.lay_out_fake();
        node.select(35245);
        Self {
            hub,
            hub_owner,
            node,
            node_owner,
            data,
        }
    }

    fn at_hub(&self, method: &str, path: &str, body: Option<Value>) -> Reply {
        call(self.hub.port, method, path, Some(&self.hub_owner), body)
    }

    fn at_node(&self, method: &str, path: &str, body: Option<Value>) -> Reply {
        call(self.node.port, method, path, Some(&self.node_owner), body)
    }

    fn state(&self) -> Value {
        node_at(&self.hub, &self.hub_owner)["state"].clone()
    }

    /// The string the hub shows once, pasted into the node, which pins the hub's own certificate.
    fn pair(&self) {
        let added = self.at_hub("POST", "/nodes", Some(json!({ "id": "paris", "name": "Paris" })));
        assert_eq!(added.status, 201, "{}", added.body);
        let pair = json!({ "pairing": added.body["pairing"] });
        let paired = self.at_node("POST", "/settings/node/pair", Some(pair));
        assert_eq!(paired.status, 200, "{}", paired.body);
        assert_eq!(paired.body["hub"]["pinnedCertificate"], true);
        wait_for("the node online at the hub, with its server", || {
            let entry = node_at(&self.hub, &self.hub_owner);
            entry["state"] == "online" && entry["servers"][0]["id"] == "default"
        });
    }

    /// A change made through the hub is the node's, behind its own gate, audited as the hub's
    /// user; a body larger than a piece goes in pieces, as the clothing uploads do.
    fn change_through_the_hub(&self) {
        save_launch(
            self.hub.port,
            "/nodes/paris",
            &self.hub_owner,
            &self.data,
            "a.cfg",
        );
        let own = self.at_node("GET", "/servers/default/launch", None);
        assert_eq!(own.body["settings"]["cfgFile"], "a.cfg", "{}", own.body);
        let changes = self.at_node("GET", "/audit?action=launch_settings_changed", None);
        assert_eq!(changes.body["entries"][0]["actorKind"], "hub", "{}", changes.body);
        assert_eq!(changes.body["entries"][0]["actorName"], "hub:ada");

        let uploads = "/nodes/paris/servers/default/clothing/uploads";
        let upload = self.at_hub("POST", uploads, None);
        assert_eq!(upload.status, 200, "{}", upload.body);
        let part = format!(
            "{uploads}/{}/archive?offset=0",
            upload.body["id"].as_str().unwrap()
        );
        let body = vec![7_u8; 600 * 1024];
        let sent = exchange(
            self.hub.port,
            "PUT",
            &part,
            Some(&self.hub_owner),
            "application/octet-stream",
            &body,
        );
        assert_eq!(sent.status, 200, "{}", sent.body);
        assert_eq!(sent.body["archive"], 600 * 1024);
    }

    /// The node's live topic, followed on the hub, shows a start and a stop asked through the hub;
    /// the hub's list of nodes is followed beside it.
    fn follow_a_start(&self) -> LiveSocket {
        let mut socket = live(self.hub.port, &self.hub_owner);
        let nodes = json!({ "type": "sub", "topic": "nodes" });
        socket
            .send(tungstenite::Message::Text(nodes.to_string().into()))
            .unwrap();
        next(&mut socket, "the list of nodes", |message| {
            paris_is(message, "snapshot", "online")
        });
        let sub = json!({ "type": "sub", "topic": "server.status", "server": "default", "node": "paris" });
        socket
            .send(tungstenite::Message::Text(sub.to_string().into()))
            .unwrap();
        let snapshot = next(&mut socket, "the node's status", |message| {
            message["type"] == "snapshot"
        });
        assert_eq!(snapshot["topic"], "server.status", "{snapshot}");
        let start = self.at_hub("POST", "/nodes/paris/servers/default/start", None);
        assert_eq!(start.status, 204, "{}", start.body);
        next(&mut socket, "the start, from the node", |message| {
            message["type"] == "event" && message["data"]["state"] == "starting"
        });
        wait_for("a.cfg running on the node", || {
            self.node.console_log().contains("] running a.cfg")
        });
        let stop = self.at_hub("POST", "/nodes/paris/servers/default/stop", None);
        assert!(stop.status < 300, "{}", stop.body);
        next(&mut socket, "the stop, from the node", |message| {
            message["type"] == "event" && message["data"]["state"] == "stopped"
        });
        socket
    }

    /// The node's owner keeps from the hub what runs code on the host.
    fn keep_host_code_back(&self) {
        let limits = json!({ "hostCode": false, "loopbackPanel": false });
        let limited = self.at_node("PUT", "/settings/node", Some(limits));
        assert_eq!(limited.status, 200, "{}", limited.body);
        let capped = self.at_hub("GET", "/nodes/paris/servers/default/launch", None);
        assert_eq!(capped.status, 403, "{}", capped.body);
        assert_eq!(capped.body["code"], "node_capped");
    }

    /// The node goes away: the hub says so, refuses, and ends the topic; then it comes back.
    fn cut_the_node(&mut self, socket: &mut LiveSocket) {
        self.node.kill();
        wait_for("the node offline at the hub", || self.state() == "offline");
        let refused = self.at_hub("GET", "/nodes/paris/servers/default/console/findings", None);
        assert_eq!(refused.status, 503, "{}", refused.body);
        assert_eq!(refused.body["code"], "node_offline");
        each_of(
            socket,
            &[
                ("the topic ending with the node", &|message: &Value| {
                    message["type"] == "unsubscribed" && message["reason"] == "nodeOffline"
                }),
                ("the node offline in the list", &|message: &Value| {
                    paris_is(message, "event", "offline")
                }),
            ],
        );
        let entry = node_at(&self.hub, &self.hub_owner);
        assert_eq!(entry["servers"][0]["id"], "default", "the last values stay");
        self.node.respawn();
        self.node.answering();
        wait_for("the node online again", || self.state() == "online");
        next(socket, "the node online again in the list", |message| {
            paris_is(message, "event", "online")
        });
    }

    /// The hub goes away: the node goes on alone, and its audit log reaches the hub on its return.
    fn cut_the_hub(&mut self) {
        self.hub.kill();
        wait_for("the node seeing its hub gone", || {
            self.at_node("GET", "/settings/node", None).body["hub"]["link"] != "online"
        });
        let open = json!({ "hostCode": true, "loopbackPanel": false });
        let reopened = self.at_node("PUT", "/settings/node", Some(open));
        assert_eq!(reopened.status, 200, "{}", reopened.body);
        self.hub.respawn();
        self.hub.answering();
        wait_for("the node back at the hub", || self.state() == "online");
        wait_for("the node's audit copied to the hub", || {
            self.hub
                .copied()
                .iter()
                .any(|(action, _)| action == "node_settings_changed")
        });
        let copied = self.hub.copied();
        let by_hub = |wanted: &str| {
            copied
                .iter()
                .any(|(action, actor)| action == wanted && actor.as_deref() == Some("hub:ada"))
        };
        assert!(by_hub("launch_settings_changed"), "{copied:?}");
        assert!(
            by_hub("permission_denied"),
            "the refusal of the hub's limits too: {copied:?}"
        );
    }

    /// The node's owner unpairs from the host's command line while the node runs: its link ends.
    /// Then a new string, pasted on the command line's standard input, links it again, unrestarted.
    fn pair_again_from_the_command_line(&self) {
        let unpaired = self.node_command(&["node", "unpair"], "");
        assert!(
            unpaired.status.success(),
            "{}",
            String::from_utf8_lossy(&unpaired.stderr)
        );
        assert!(!self.node.dir.path().join("data/node/node-key").exists());
        waits_long("the node offline after unpairing", || self.state() != "online");

        let renewed = self.at_hub("POST", "/nodes/paris/pairing", None);
        assert_eq!(renewed.status, 200, "{}", renewed.body);
        let pairing = format!("{}\n", renewed.body["pairing"].as_str().unwrap());
        let paired = self.node_command(&["node", "pair"], &pairing);
        assert!(
            paired.status.success(),
            "{}",
            String::from_utf8_lossy(&paired.stderr)
        );
        waits_long("the node online after pairing again", || self.state() == "online");
    }

    /// `observer` on the node's configuration, `input` on its standard input.
    fn node_command(&self, args: &[&str], input: &str) -> std::process::Output {
        let config = self.node.dir.path().join("observer.toml");
        let mut command = Command::new(env!("CARGO_BIN_EXE_observer"))
            .args(["--config", config.to_str().unwrap()])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        command.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        command.wait_with_output().unwrap()
    }
}

impl HubAndNode {
    /// An account of the hub whose own permissions hold on `servers` alone, signed in with a
    /// password of its own.
    fn hub_account(&self, name: &str, permissions: Permissions, servers: &Value) -> (String, String) {
        let new = json!({ "username": name, "permissions": permissions.to_hex(), "servers": servers });
        account(self.hub.port, &self.hub_owner, new).1
    }

    /// A user of the hub is not the node's account with their number: its roles open them no log
    /// channel, live or on the page, and its saved searches are its own.
    fn tell_a_hub_user_from_the_account_with_their_number(&self) {
        let logs = "/servers/default/logs";
        let relayed = format!("/nodes/paris{logs}");
        let role = json!({ "name": "Auditors", "permissions": "0" });
        let auditors = self.at_node("POST", "/roles", Some(role)).body["id"].clone();
        let guarded = json!({
            "retentionDays": 30,
            "privateChannels": [],
            "channels": [{ "name": "observer.bans", "retentionDays": null, "roles": [auditors] }],
        });
        let set = self.at_node("PUT", &format!("{logs}/settings"), Some(guarded));
        assert_eq!(set.status, 200, "{}", set.body);
        let reads = Permissions::LOGS_VIEW.to_hex();
        let new = json!({ "username": "margaret", "permissions": reads, "roles": [auditors] });
        let (here, margaret) = account(self.node.port, &self.node_owner, new);
        let new = json!({ "username": "hopper", "permissions": reads, "servers": ["paris/default"] });
        let (there, hopper) = account(self.hub.port, &self.hub_owner, new);
        assert_eq!(here, there, "one number, for an account of each");

        let mut socket = live(self.hub.port, &hopper);
        let sub = json!({ "type": "sub", "topic": "server.logs", "server": "default", "node": "paris" });
        socket
            .send(tungstenite::Message::Text(sub.to_string().into()))
            .unwrap();
        next(&mut socket, "the node's log channels", |message| {
            message["type"] == "snapshot"
        });
        self.ban("/nodes/paris", &"d".repeat(40), "thisServer");
        let project = json!({ "resource": "clothes", "category": "[clothes]" });
        let made = self.at_hub("POST", "/nodes/paris/servers/default/clothing", Some(project));
        assert_eq!(made.status, 200, "{}", made.body);
        let first = next(&mut socket, "the first line they read", |message| {
            message["type"] == "event"
        });
        assert_eq!(channels(&first["data"]), ["observer.clothing"], "{first}");

        let by_role = call(self.node.port, "GET", logs, Some(&margaret), None);
        let by_the_hubs_owner = self.at_hub("GET", &relayed, None);
        let by_number = call(self.hub.port, "GET", &relayed, Some(&hopper), None);
        assert_eq!(channels(&by_role.body), ["observer.clothing", "observer.bans"]);
        assert!(channels(&by_the_hubs_owner.body).contains(&"observer.bans"));
        assert_eq!(channels(&by_number.body), ["observer.clothing"]);

        let named = |name: &str, shared: bool| {
            Some(json!({ "name": name, "view": { "search": "aimbot" }, "shared": shared }))
        };
        for (name, shared) in [("Aimbots", false), ("Team view", true)] {
            let path = format!("{logs}/searches");
            let saved = call(
                self.node.port,
                "POST",
                &path,
                Some(&margaret),
                named(name, shared),
            );
            assert_eq!(saved.status, 201, "{}", saved.body);
        }
        let searches = format!("{relayed}/searches");
        let seen = call(self.hub.port, "GET", &searches, Some(&hopper), None).body;
        assert_eq!(seen["searches"].as_array().unwrap().len(), 1, "{seen}");
        assert_eq!(seen["searches"][0]["name"], "Team view");
        let refused = call(
            self.hub.port,
            "POST",
            &searches,
            Some(&hopper),
            named("Mine", false),
        );
        assert_eq!(refused.status, 404, "{}", refused.body);
    }

    /// Accounts of the hub limited to one server of the node, to every server of the node, or to
    /// a server of the hub's own: the node takes what each holds on its server, and no more.
    fn hold_on_some_of_the_node_s_servers(&self) {
        let findings = "/nodes/paris/servers/default/console/findings";
        let grace = self.hub_account("grace", Permissions::CONSOLE_VIEW, &json!(["paris/default"]));
        let kenji = self.hub_account("kenji", Permissions::CONSOLE_VIEW, &json!(["paris/*"]));
        let alan = self.hub_account("alan", Permissions::CONSOLE_VIEW, &json!(["default"]));

        for (name, session) in [("grace", &grace), ("kenji", &kenji)] {
            let nodes = call(self.hub.port, "GET", "/nodes", Some(session), None);
            let held = nodes.body["nodes"][0]["servers"][0]["permissions"]
                .as_str()
                .unwrap();
            let held = Permissions::from_hex(held).unwrap();
            assert!(held.contains(Permissions::CONSOLE_VIEW), "{name}: {}", nodes.body);
            let read = call(self.hub.port, "GET", findings, Some(session), None);
            assert_eq!(read.status, 200, "{name}: {}", read.body);
        }
        let unseen = call(self.hub.port, "GET", "/nodes", Some(&alan), None);
        assert_eq!(unseen.body["nodes"], json!([]), "{}", unseen.body);
        let refused = call(self.hub.port, "GET", findings, Some(&alan), None);
        assert_eq!(refused.status, 403, "{}", refused.body);
        assert_eq!(refused.body["code"], "forbidden");

        let nowhere = json!({ "username": "linus", "permissions": "2", "servers": ["paris/nowhere"] });
        let unknown = self.at_hub("POST", "/users", Some(nowhere));
        assert_eq!(unknown.status, 404, "{}", unknown.body);
        assert_eq!(unknown.body["code"], "server_not_found");
    }

    /// Every node's audit log, as the hub keeps it, read by node, action, server and time.
    fn read_every_node_s_audit(&self) {
        let limits = json!({ "hostCode": true, "loopbackPanel": false });
        let changed = self.at_node("PUT", "/settings/node", Some(limits));
        assert_eq!(changed.status, 200, "{}", changed.body);
        let asked = "/audit/nodes?node=paris&action=node_settings_changed";
        wait_for("the node's change in the hub's view of its audit", || {
            self.at_hub("GET", asked, None).body["entries"]
                .as_array()
                .is_some_and(|entries| !entries.is_empty())
        });
        let page = self.at_hub("GET", asked, None).body;
        assert_eq!(page["entries"][0]["node"], "paris", "{page}");
        assert_eq!(page["entries"][0]["actorName"], "ada");
        let on_a_server = self.at_hub("GET", &format!("{asked}&server=default"), None);
        assert_eq!(on_a_server.body["entries"], json!([]), "{}", on_a_server.body);
        let later = self.at_hub("GET", &format!("{asked}&from=2100-01-01T00:00:00Z"), None);
        assert_eq!(later.body["entries"], json!([]), "{}", later.body);
        let other = self.at_hub("GET", "/audit/nodes?node=lyon", None);
        assert_eq!(other.body["entries"], json!([]), "{}", other.body);
    }

    /// A ban the hub's owner makes on the default server at `base`: the empty string for the
    /// hub's own, `/nodes/paris` for the node's.
    fn ban(&self, base: &str, license: &str, scope: &str) -> String {
        let ban = json!({
            "player": null,
            "identifiers": [format!("license:{license}")],
            "reason": "Aimbot",
            "minutes": null,
            "scope": scope,
        });
        let made = self.at_hub("POST", &format!("{base}/servers/default/bans"), Some(ban));
        assert_eq!(made.status, 201, "{}", made.body);
        made.body["code"].as_str().unwrap().to_owned()
    }

    fn ban_at_node(&self, code: &str) -> Value {
        let page = self.at_node(
            "GET",
            &format!("/servers/default/bans?filter=all&search={code}"),
            None,
        );
        assert_eq!(page.status, 200, "{}", page.body);
        page.body["bans"][0].clone()
    }

    /// The hub's bans on every server reach the node, which cannot lift them; a lift at the hub
    /// lifts them there too, and a node that was away takes what it missed as it comes back.
    fn spread_the_hub_s_bans(&mut self) {
        let everywhere = self.ban("", &"a".repeat(40), "everyServer");
        let here = self.ban("", &"b".repeat(40), "thisServer");
        wait_for("the hub's ban on the node", || {
            self.ban_at_node(&everywhere)["fromHub"] == true
        });
        assert_eq!(self.ban_at_node(&everywhere)["by"], "hub:ada");
        assert_eq!(
            self.ban_at_node(&here),
            Value::Null,
            "a ban of the hub's own server stays there"
        );
        let lift = format!("/servers/default/bans/{everywhere}/lift");
        let refused = self.at_node("POST", &lift, Some(json!({})));
        assert_eq!(refused.status, 409, "{}", refused.body);
        assert_eq!(refused.body["code"], "ban_from_hub");

        let lifted = self.at_hub("POST", &lift, Some(json!({})));
        assert!(lifted.status < 300, "{}", lifted.body);
        wait_for("the lift on the node", || {
            self.ban_at_node(&everywhere)["state"] == "lifted"
        });
        assert_eq!(self.ban_at_node(&everywhere)["lifted"]["by"], "hub");

        self.node.kill();
        wait_for("the node offline at the hub", || self.state() == "offline");
        let missed = self.ban("", &"c".repeat(40), "everyServer");
        self.node.respawn();
        self.node.answering();
        wait_for("the node online again", || self.state() == "online");
        wait_for("the ban made while the node was away", || {
            self.ban_at_node(&missed)["fromHub"] == true
        });
        let received = self.at_node("GET", "/audit?action=hub_bans_received", None);
        assert!(
            received.body["entries"]
                .as_array()
                .is_some_and(|entries| entries.len() >= 2),
            "{}",
            received.body
        );
    }

    /// The hub asks only a node behind its version to update.
    fn ask_for_an_update(&self) {
        let asked = self.at_hub("POST", "/nodes/paris/update", None);
        assert_eq!(asked.status, 409, "{}", asked.body);
        assert_eq!(asked.body["code"], "node_up_to_date");
    }
}

/// [`wait_for`], for what a running node looks at every half minute only.
fn waits_long(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(90);
    while !done() {
        assert!(Instant::now() < deadline, "{what} never happened");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn a_hub_runs_a_node_s_server_through_the_node_s_own_gates_and_keeps_its_audit_log() {
    let mut lab = HubAndNode::start();

    lab.pair();
    lab.change_through_the_hub();
    let mut socket = lab.follow_a_start();
    lab.keep_host_code_back();
    lab.cut_the_node(&mut socket);
    lab.cut_the_hub();
    lab.pair_again_from_the_command_line();
}

#[test]
fn a_hub_s_accounts_bans_and_audit_reach_its_node_within_what_each_holds() {
    let mut lab = HubAndNode::start();

    lab.pair();
    lab.tell_a_hub_user_from_the_account_with_their_number();
    lab.hold_on_some_of_the_node_s_servers();
    lab.read_every_node_s_audit();
    lab.spread_the_hub_s_bans();
    lab.ask_for_an_update();
}

/// `observer run` on a data folder where a new release was swapped in and never finished starting:
/// the previous executable comes back and, when `observer run --keep-running` watches, Observer
/// leaves its start to the watcher. Says how Observer ended and what the executable holds then.
#[cfg(windows)]
fn after_a_start_that_never_finished(watched: bool) -> (std::process::Output, Vec<u8>) {
    use observer_app::updates::handover::{self, Handover, HandoverState};

    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("observer.exe");
    let previous = dir.path().join("observer.previous.exe");
    fs::write(&executable, b"the new release").unwrap();
    fs::write(&previous, b"the previous release").unwrap();
    let handover = Handover {
        from: "1.0.0".to_owned(),
        to: "1.0.1".to_owned(),
        executable: executable.clone(),
        previous,
        database_backup: None,
        fxserver: false,
        others: Vec::new(),
        at: jiff::Timestamp::now(),
        attempts: 1,
        state: HandoverState::Swapped,
    };
    handover::write(&dir.path().join("data"), &handover).unwrap();
    let config = dir.path().join("observer.toml");
    let port = Port::free();
    fs::write(
        &config,
        format!(
            "data_dir = \"data\"\n\n[http]\nlisten = \"127.0.0.1:{}\"\n\n[features]\nupdates = \"off\"\n",
            port.number
        ),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_observer"));
    command
        .args(["--config", config.to_str().unwrap(), "run", "--no-window"])
        .env_remove("OBSERVER_KEEP_RUNNING")
        .stdin(Stdio::null());
    if watched {
        command.env("OBSERVER_KEEP_RUNNING", "1");
    }
    let output = command.output().unwrap();
    (output, fs::read(&executable).unwrap())
}

#[cfg(windows)]
#[test]
fn a_watched_observer_exits_with_75_for_its_watcher_to_start_the_previous_release_again() {
    let (output, executable) = after_a_start_that_never_finished(true);

    assert_eq!(
        output.status.code(),
        Some(75),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(executable, b"the previous release");
}

#[cfg(windows)]
#[test]
fn an_observer_nothing_watches_starts_the_previous_release_itself() {
    let (output, executable) = after_a_start_that_never_finished(false);
    let printed = String::from_utf8_lossy(&output.stderr);

    // The executable here is no program: Observer's own attempt to start it fails.
    assert_eq!(output.status.code(), Some(1), "{printed}");
    assert!(printed.contains("cannot start"), "{printed}");
    assert_eq!(executable, b"the previous release");
}
