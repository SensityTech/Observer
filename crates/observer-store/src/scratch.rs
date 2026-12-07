//! A test's folder, removed once the databases opened in it are closed. A connection's thread
//! closes its file only after the last handle is gone, and the tasks a test started hold theirs
//! until its runtime stops: Windows removes no open file, so the folder would stay behind.

#![allow(clippy::unwrap_used, reason = "test support, where a failure is the test's")]

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Mutex;

use crate::Database;

type Closing = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

/// A temporary folder that closes what was opened in it before it goes, and fails the test if
/// anything keeps it from going.
pub struct Scratch {
    path: PathBuf,
    closing: Mutex<Vec<Closing>>,
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            path: tempfile::tempdir().unwrap().keep(),
            closing: Mutex::default(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The state database, `observer.sqlite3` in the folder, closed before the folder goes.
    pub async fn database(&self) -> Database {
        let db = Database::open(self.path.join("observer.sqlite3"), self.path.join("backups"))
            .await
            .unwrap();
        self.closes(db.clone().close());
        db
    }

    /// Runs `close` before the folder goes. Closing one handle of a database closes it for every
    /// clone, those of the tasks still running included. `close` may need no task of the test's
    /// runtime, which waits for it.
    pub fn closes<E: Debug>(&self, close: impl Future<Output = Result<(), E>> + Send + 'static) {
        let close = async move { close.await.map_err(|error| format!("{error:?}")) };
        self.closing.lock().unwrap().push(Box::pin(close));
    }
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let closing = std::mem::take(self.closing.get_mut().unwrap());
        // On a thread of its own: the test's runtime is the one this drop holds up.
        let failures = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();
                    runtime.block_on(async {
                        let mut failures = Vec::new();
                        for close in closing {
                            failures.extend(close.await.err());
                        }
                        failures
                    })
                })
                .join()
        });
        let removed = std::fs::remove_dir_all(&self.path);
        if std::thread::panicking() {
            return;
        }
        let failures = failures.unwrap();
        assert!(failures.is_empty(), "a database did not close: {failures:?}");
        match removed {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                panic!("{} stays behind: {error}", self.path.display());
            }
            _ => {}
        }
    }
}
