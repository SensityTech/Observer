//! A backup put back into the database: the copy read from its destination into the work folder
//! and checked against the file Observer made, then its SQL streamed into the engine's own client,
//! which reads the password from an option file as the dump does.
//!
//! The client runs whatever the file holds, its own commands included, so only a file whose digest
//! is the one recorded when Observer wrote it ever reaches it.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::read::MultiGzDecoder;
use observer_domain::backups::{BackupError, DatabaseConnection};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::dump::{CHUNK, CHUNKS_IN_FLIGHT, Client, OptionFile, capped, last_line, quiet};
use crate::{Failure, redact};

/// The file a copy must be: the one its run wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

/// Reads a copy into the new file `output` and checks it is the file the run wrote. On failure the
/// file is removed.
pub async fn fetch(
    reader: impl AsyncRead + Unpin,
    output: &Path,
    expected: Expected,
    progress: &AtomicU64,
    cancel: &CancellationToken,
) -> Result<(), Failure> {
    let result = fetch_into(reader, output, expected, progress, cancel).await;
    if result.is_err()
        && let Err(error) = tokio::fs::remove_file(output).await
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(path = %output.display(), %error, "a copy read for a restore could not be removed");
    }
    result
}

async fn fetch_into(
    mut reader: impl AsyncRead + Unpin,
    output: &Path,
    expected: Expected,
    progress: &AtomicU64,
    cancel: &CancellationToken,
) -> Result<(), Failure> {
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .await?;
    let mut hash = Sha256::new();
    let mut bytes = 0u64;
    let mut buffer = vec![0; CHUNK];
    loop {
        let read = tokio::select! {
            read = reader.read(&mut buffer) => read?,
            () = cancel.cancelled() => return Err(Failure::new(BackupError::Cancelled)),
        };
        if read == 0 {
            break;
        }
        bytes += read as u64;
        if bytes > expected.bytes {
            return Err(not_the_file());
        }
        hash.update(&buffer[..read]);
        file.write_all(&buffer[..read]).await?;
        progress.store(bytes, Ordering::Relaxed);
    }
    file.sync_all().await?;
    if bytes != expected.bytes || <[u8; 32]>::from(hash.finalize()) != expected.sha256 {
        return Err(not_the_file());
    }
    Ok(())
}

fn not_the_file() -> Failure {
    Failure::with(
        BackupError::VerifyFailed,
        "the copy at the destination is not the file Observer wrote",
    )
}

/// The client's arguments after the option file: the dump's own character set, packets as large
/// as the dump's, and the database last, as the dump was made of it alone.
pub fn restore_arguments(options: &Path, database: &str) -> Vec<OsString> {
    let mut defaults = OsString::from("--defaults-file=");
    defaults.push(options);
    let mut arguments = vec![defaults];
    arguments.extend(
        [
            "--batch",
            "--connect-timeout=10",
            "--default-character-set=utf8mb4",
            "--max-allowed-packet=1G",
        ]
        .map(OsString::from),
    );
    arguments.push("--".into());
    arguments.push(database.into());
    arguments
}

/// One restore to run.
#[derive(Debug)]
pub struct RestoreRequest<'a> {
    pub client: &'a Client,
    pub connection: &'a DatabaseConnection,
    /// Where the option file is written for the time of the restore.
    pub work: &'a Path,
    /// The option file's name, unique to the restore.
    pub name: &'a str,
    /// The checked copy, gzipped.
    pub file: &'a Path,
    /// The SQL sent to the client so far.
    pub progress: Arc<AtomicU64>,
    pub cancel: CancellationToken,
}

/// Streams the copy's SQL into the engine's client, which stops at the first statement the
/// database refuses.
pub async fn restore(request: RestoreRequest<'_>) -> Result<(), Failure> {
    let Some(shell) = &request.client.shell else {
        return Err(Failure::with(
            BackupError::ClientMissing,
            "no mariadb or mysql client next to the dump tool",
        ));
    };
    let connection = request.connection;
    let password = connection.password.expose().to_owned();
    let options = {
        let (work, name, connection) = (
            request.work.to_path_buf(),
            request.name.to_owned(),
            connection.clone(),
        );
        tokio::task::spawn_blocking(move || OptionFile::write(&work, &name, &connection))
            .await
            .map_err(io::Error::other)??
    };
    let mut child = quiet(shell)
        .args(restore_arguments(options.path(), &connection.database))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Failure::with(BackupError::ClientMissing, error.to_string()))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("the client's input is not piped"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("the client's errors are not piped"))?;
    let errors = tokio::spawn(capped(stderr));

    let (chunks, mut receiver) = mpsc::channel::<Vec<u8>>(CHUNKS_IN_FLIGHT);
    let file = request.file.to_path_buf();
    let reader = tokio::task::spawn_blocking(move || unpack(&file, &chunks));

    let fed = tokio::select! {
        fed = feed(&mut stdin, &mut receiver, &request.progress) => fed,
        () = request.cancel.cancelled() => Err(Failure::new(BackupError::Cancelled)),
    };
    drop(stdin);
    drop(receiver);
    if fed.is_err() {
        child.kill().await?;
    }
    let status = child.wait().await?;
    drop(options);
    let unpacked = reader.await.map_err(io::Error::other)?;
    let stderr = errors.await.unwrap_or_default();
    if let Err(failure) = &fed
        && failure.error == BackupError::Cancelled
    {
        return fed;
    }
    if !status.success() {
        let said = last_line(&stderr).unwrap_or_else(|| format!("the client ended with {status}"));
        return Err(Failure::with(
            BackupError::RestoreFailed,
            redact(&said, &[&password]),
        ));
    }
    fed?;
    unpacked.map_err(|error| Failure::with(BackupError::Io, format!("the copy does not unpack: {error}")))?;
    Ok(())
}

/// Sends the chunks to the client until there are no more. The client ending first breaks the pipe,
/// which its own status and errors then explain.
async fn feed(
    stdin: &mut (impl AsyncWrite + Unpin),
    receiver: &mut mpsc::Receiver<Vec<u8>>,
    progress: &AtomicU64,
) -> Result<(), Failure> {
    while let Some(chunk) = receiver.recv().await {
        match stdin.write_all(&chunk).await {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                return Err(Failure::with(
                    BackupError::RestoreFailed,
                    "the client stopped reading",
                ));
            }
            Err(error) => return Err(error.into()),
        }
        progress.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    stdin.flush().await?;
    Ok(())
}

/// Unpacks the gzip file into chunks, until the receiver hangs up or the file ends.
fn unpack(file: &Path, chunks: &mpsc::Sender<Vec<u8>>) -> io::Result<()> {
    let mut sql = MultiGzDecoder::new(BufReader::with_capacity(CHUNK * 4, File::open(file)?));
    loop {
        let mut chunk = vec![0; CHUNK];
        let read = sql.read(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        chunk.truncate(read);
        if chunks.blocking_send(chunk).is_err() {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn expected(bytes: &[u8]) -> Expected {
        Expected {
            bytes: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        }
    }

    #[test]
    fn the_client_gets_the_option_file_first_and_the_database_last() {
        let arguments = restore_arguments(Path::new("work/restore-1.cnf"), "es_extended");

        assert_eq!(arguments[0], OsString::from("--defaults-file=work/restore-1.cnf"));
        assert!(arguments.iter().any(|argument| argument == "--batch"));
        assert_eq!(arguments[arguments.len() - 2], OsString::from("--"));
        assert_eq!(arguments.last(), Some(&OsString::from("es_extended")));
    }

    #[tokio::test]
    async fn a_copy_that_is_the_file_written_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("restore.sql.gz");
        let progress = AtomicU64::new(0);
        let body = b"gzip bytes".to_vec();

        fetch(
            body.as_slice(),
            &output,
            expected(&body),
            &progress,
            &CancellationToken::new(),
        )
        .await
        .unwrap();

        assert_eq!(std::fs::read(&output).unwrap(), body);
        assert_eq!(progress.load(Ordering::Relaxed), body.len() as u64);
    }

    #[tokio::test]
    async fn a_copy_changed_at_its_destination_is_refused_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("restore.sql.gz");
        let written = expected(b"the file Observer wrote");
        let cases: [&[u8]; 3] = [
            b"the file someone changed",
            b"the file Observer wrote, and more",
            b"the file",
        ];

        for body in cases {
            let failure = fetch(
                body,
                &output,
                written,
                &AtomicU64::new(0),
                &CancellationToken::new(),
            )
            .await
            .unwrap_err();

            assert_eq!(failure.error, BackupError::VerifyFailed);
            assert!(!output.exists());
        }
    }

    #[tokio::test]
    async fn a_restore_without_the_engine_s_client_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let client = Client {
            dump: PathBuf::from("mariadb-dump"),
            shell: None,
            flavour: observer_domain::backups::ClientFlavour::MariaDb,
            version: "11.7.2-MariaDB".to_owned(),
        };
        let connection =
            observer_domain::backups::parse_connection_string("mysql://fivem:x@localhost/es").unwrap();

        let failure = restore(RestoreRequest {
            client: &client,
            connection: &connection,
            work: dir.path(),
            name: "restore-1",
            file: &dir.path().join("missing.sql.gz"),
            progress: Arc::default(),
            cancel: CancellationToken::new(),
        })
        .await
        .unwrap_err();

        assert_eq!(failure.error, BackupError::ClientMissing);
    }
}
