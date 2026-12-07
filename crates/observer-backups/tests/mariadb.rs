//! A dump by the real `mariadb-dump` of a disposable MariaDB server, restored into a second
//! database and compared, then put back over the first by Observer's own restore. It runs only with `OBSERVER_TEST_MARIADB_BIN` naming the `bin` folder of
//! an installation: its server is started on a data folder of its own in a temporary folder, with
//! no option file but its own, on a free port of the loopback. It never connects to the host's own
//! server.
// The helpers below are test code too, though not inside a `#[test]` function.
#![allow(clippy::unwrap_used)]

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use observer_backups::dump::{self, Client, DumpRequest};
use observer_backups::restore::{self, Expected, RestoreRequest};
use observer_domain::backups::{BackupError, DatabaseConnection, DatabaseEngine, parse_connection_string};
use tokio_util::sync::CancellationToken;

const ROOT_PASSWORD: &str = "disposable-root";

struct Server {
    child: Child,
    port: u16,
    bin: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn tool(bin: &Path, name: &str) -> PathBuf {
    bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

fn free_port() -> u16 {
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    assert_ne!(port, 3306, "never the host's own server");
    port
}

fn start(bin: &Path, data: &Path) -> Server {
    let port = free_port();
    let installed = if cfg!(windows) {
        Command::new(tool(bin, "mariadb-install-db"))
            .arg(format!("--datadir={}", data.display()))
            .arg(format!("--password={ROOT_PASSWORD}"))
            .arg(format!("--port={port}"))
            .stdout(Stdio::null())
            .status()
            .unwrap()
    } else {
        Command::new(tool(bin, "mariadb-install-db"))
            .args(["--no-defaults", "--auth-root-authentication-method=normal"])
            .arg(format!("--datadir={}", data.display()))
            .stdout(Stdio::null())
            .status()
            .unwrap()
    };
    assert!(installed.success(), "the data folder could not be made");
    let mut server = Command::new(tool(bin, "mariadbd"));
    if cfg!(windows) {
        server.arg(format!("--defaults-file={}", data.join("my.ini").display()));
    } else {
        server
            .arg("--no-defaults")
            .arg(format!("--datadir={}", data.display()))
            .arg(format!("--socket={}", data.join("mysqld.sock").display()));
    }
    let child = server
        .arg(format!("--port={port}"))
        .arg("--bind-address=127.0.0.1")
        .arg("--skip-name-resolve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let server = Server {
        child,
        port,
        bin: bin.to_path_buf(),
    };
    let started = Instant::now();
    while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the server did not start"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    if !cfg!(windows) {
        server.sql(
            "ALTER USER 'root'@'localhost' IDENTIFIED BY 'disposable-root'",
            None,
            false,
        );
    }
    server
}

impl Server {
    /// Runs SQL as root, with or without the password a fresh Linux install does not have yet.
    fn sql(&self, sql: &str, database: Option<&str>, with_password: bool) -> String {
        let mut command = Command::new(tool(&self.bin, "mariadb"));
        command
            .arg("--no-defaults")
            .args([
                "--protocol=tcp",
                "--host=127.0.0.1",
                "--user=root",
                "--batch",
                "--skip-column-names",
            ])
            .arg(format!("--port={}", self.port))
            .arg(format!("--execute={sql}"));
        if with_password || cfg!(windows) {
            command.env("MYSQL_PWD", ROOT_PASSWORD);
        }
        if let Some(database) = database {
            command.arg(database);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn restore(&self, sql: &[u8], database: &str) {
        use std::io::Write;
        let mut child = Command::new(tool(&self.bin, "mariadb"))
            .arg("--no-defaults")
            .args(["--protocol=tcp", "--host=127.0.0.1", "--user=root"])
            .arg(format!("--port={}", self.port))
            .arg(database)
            .env("MYSQL_PWD", ROOT_PASSWORD)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(sql).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

const SCHEMA: &str = "
    CREATE TABLE users (identifier VARCHAR(60) PRIMARY KEY, name VARCHAR(50), money INT, avatar BLOB)
        ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
    CREATE TABLE player_logs (id INT AUTO_INCREMENT PRIMARY KEY, line TEXT) ENGINE=Aria;
    INSERT INTO users VALUES ('license:1', 'Zoé 🚓', 1500, X'00FF10'), ('license:2', 'O''Brien\\n', -3, NULL);
    INSERT INTO player_logs (line) VALUES ('joined'), ('left');
    CREATE TRIGGER users_money BEFORE UPDATE ON users FOR EACH ROW SET NEW.money = GREATEST(NEW.money, -100);
    CREATE PROCEDURE pay(who VARCHAR(60), amount INT) UPDATE users SET money = money + amount WHERE identifier = who;
";

fn request<'a>(
    client: &'a Client,
    connection: &'a DatabaseConnection,
    work: &'a Path,
    name: &'a str,
    output: &'a Path,
) -> DumpRequest<'a> {
    DumpRequest {
        client,
        connection,
        work,
        name,
        output,
        progress: Arc::default(),
        cancel: CancellationToken::new(),
    }
}

const CONTENTS: &str = "SELECT identifier, name, money, HEX(avatar) FROM users ORDER BY identifier";

#[tokio::test]
async fn a_real_dump_restores_into_the_same_database() {
    let Some(bin) = std::env::var_os("OBSERVER_TEST_MARIADB_BIN").map(PathBuf::from) else {
        eprintln!("OBSERVER_TEST_MARIADB_BIN is not set: no real MariaDB here");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let server = start(&bin, &data);
    server.sql(
        "CREATE DATABASE es_extended CHARACTER SET utf8mb4; CREATE DATABASE restored CHARACTER SET utf8mb4",
        None,
        true,
    );
    server.sql(SCHEMA, Some("es_extended"), true);

    let client = dump::find(DatabaseEngine::MariaDb, Some(&bin)).await.unwrap();
    assert!(
        client.version.ends_with("-MariaDB") && !client.version.contains(['\\', '/']),
        "{}",
        client.version
    );
    let connection = parse_connection_string(&format!(
        "mysql://root:{ROOT_PASSWORD}@127.0.0.1:{}/es_extended?charset=utf8mb4",
        server.port
    ))
    .unwrap();
    let work = dir.path().join("work");
    std::fs::create_dir(&work).unwrap();

    let facts = dump::test(&client, &connection, &work, "test").await.unwrap();
    assert_eq!((facts.tables, facts.loose_tables), (2, 1));
    assert!(
        facts.server_version.contains("MariaDB"),
        "{}",
        facts.server_version
    );

    let output = work.join("1.partial");
    let written = dump::dump(request(&client, &connection, &work, "1", &output))
        .await
        .unwrap();

    assert_eq!(written.inspection.loose_tables, ["player_logs"]);
    assert_eq!(
        std::fs::read_dir(&work).unwrap().count(),
        1,
        "the option file is gone"
    );
    let mut sql = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::MultiGzDecoder::new(std::fs::File::open(&output).unwrap()),
        &mut sql,
    )
    .unwrap();
    server.restore(&sql, "restored");
    assert_eq!(
        server.sql(CONTENTS, Some("restored"), true),
        server.sql(CONTENTS, Some("es_extended"), true)
    );
    assert_eq!(
        server.sql("SELECT COUNT(*) FROM player_logs", Some("restored"), true),
        "2\n"
    );
    server.sql("CALL pay('license:2', -500)", Some("restored"), true);
    assert_eq!(
        server.sql(
            "SELECT money FROM users WHERE identifier = 'license:2'",
            Some("restored"),
            true
        ),
        "-100\n"
    );

    let wrong = parse_connection_string(&format!(
        "mysql://root:not-it@127.0.0.1:{}/es_extended",
        server.port
    ))
    .unwrap();
    let refused = dump::dump(request(&client, &wrong, &work, "2", &work.join("2.partial")))
        .await
        .unwrap_err();
    assert_eq!(refused.error, BackupError::DumpFailed);
    assert!(
        refused
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("Access denied"),
        "{refused:?}"
    );
    assert!(!work.join("2.partial").exists());
}

fn restore_request<'a>(
    client: &'a Client,
    connection: &'a DatabaseConnection,
    work: &'a Path,
    file: &'a Path,
) -> RestoreRequest<'a> {
    RestoreRequest {
        client,
        connection,
        work,
        name: "restore",
        file,
        progress: Arc::default(),
        cancel: CancellationToken::new(),
    }
}

fn gzip(sql: &str, path: &Path) {
    use std::io::Write;
    let mut encoder =
        flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast());
    encoder.write_all(sql.as_bytes()).unwrap();
    encoder.finish().unwrap();
}

/// A disposable server holding `es_extended`, the client found in `bin`, the connection as root,
/// and a work folder.
async fn restore_lab(bin: &Path, dir: &Path) -> (Server, Client, DatabaseConnection, PathBuf) {
    let server = start(bin, &dir.join("data"));
    server.sql("CREATE DATABASE es_extended CHARACTER SET utf8mb4", None, true);
    server.sql(SCHEMA, Some("es_extended"), true);
    let client = dump::find(DatabaseEngine::MariaDb, Some(bin)).await.unwrap();
    let connection = parse_connection_string(&format!(
        "mysql://root:{ROOT_PASSWORD}@127.0.0.1:{}/es_extended",
        server.port
    ))
    .unwrap();
    let work = dir.join("work");
    std::fs::create_dir(&work).unwrap();
    (server, client, connection, work)
}

#[tokio::test]
async fn a_real_dump_goes_back_over_the_database_it_was_made_of() {
    let Some(bin) = std::env::var_os("OBSERVER_TEST_MARIADB_BIN").map(PathBuf::from) else {
        eprintln!("OBSERVER_TEST_MARIADB_BIN is not set: no real MariaDB here");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let (server, client, connection, work) = restore_lab(&bin, dir.path()).await;
    let made = work.join("1.sql.gz");
    let written = dump::dump(request(&client, &connection, &work, "1", &made))
        .await
        .unwrap();
    let before = server.sql(CONTENTS, Some("es_extended"), true);
    server.sql(
        "UPDATE users SET money = 0; DELETE FROM player_logs; \
         INSERT INTO users VALUES ('license:3', 'New', 1, NULL); CREATE TABLE added_since (id INT)",
        Some("es_extended"),
        true,
    );
    assert_ne!(server.sql(CONTENTS, Some("es_extended"), true), before);

    let fetched = work.join("restore.sql.gz");
    restore::fetch(
        tokio::fs::File::open(&made).await.unwrap(),
        &fetched,
        Expected {
            bytes: written.file_bytes,
            sha256: written.file_sha256,
        },
        &std::sync::atomic::AtomicU64::new(0),
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    let request = restore_request(&client, &connection, &work, &fetched);
    let sent = Arc::clone(&request.progress);
    restore::restore(request).await.unwrap();

    assert_eq!(server.sql(CONTENTS, Some("es_extended"), true), before);
    assert_eq!(
        server.sql("SELECT COUNT(*) FROM player_logs", Some("es_extended"), true),
        "2\n"
    );
    assert_eq!(
        server.sql("SHOW TABLES LIKE 'added_since'", Some("es_extended"), true),
        "added_since\n",
        "a table the backup does not hold stays"
    );
    assert_eq!(sent.load(std::sync::atomic::Ordering::Relaxed), written.sql_bytes);
    assert_eq!(
        std::fs::read_dir(&work).unwrap().count(),
        2,
        "the option file is gone"
    );
}

#[tokio::test]
async fn a_real_restore_refused_says_why_without_the_password_and_stops_at_its_first_error() {
    let Some(bin) = std::env::var_os("OBSERVER_TEST_MARIADB_BIN").map(PathBuf::from) else {
        eprintln!("OBSERVER_TEST_MARIADB_BIN is not set: no real MariaDB here");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let (server, client, connection, work) = restore_lab(&bin, dir.path()).await;
    let statements = work.join("statements.sql.gz");
    gzip(
        "UPDATE users SET money = 7;\nSELECT * FROM no_such_table;\nUPDATE users SET money = 8;\n",
        &statements,
    );

    let wrong = parse_connection_string(&format!(
        "mysql://root:not-it@127.0.0.1:{}/es_extended",
        server.port
    ))
    .unwrap();
    let refused = restore::restore(restore_request(&client, &wrong, &work, &statements))
        .await
        .unwrap_err();
    assert_eq!(refused.error, BackupError::RestoreFailed);
    let said = refused.detail.unwrap_or_default();
    assert!(
        said.contains("Access denied") && !said.contains("not-it"),
        "{said}"
    );

    let refused = restore::restore(restore_request(&client, &connection, &work, &statements))
        .await
        .unwrap_err();
    assert_eq!(refused.error, BackupError::RestoreFailed);
    assert!(
        refused
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("at line 2"),
        "{refused:?}"
    );
    assert_eq!(
        server.sql("SELECT DISTINCT money FROM users", Some("es_extended"), true),
        "7\n",
        "the client stops at the first statement refused"
    );
}
