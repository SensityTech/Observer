//! Observer's state database: SQLite with versioned migrations, backups, and the repositories the
//! services build their transactions from. Repositories hold SQL only; the rules live in
//! `observer-app`.

pub mod allowlist;
pub mod artifacts;
pub mod audit;
mod backup;
pub mod backups;
pub mod bans;
pub mod cfg_versions;
pub mod changes;
pub mod crash_knowledge;
mod database;
pub mod debug;
pub mod diagnostics;
pub mod discord;
pub mod entities;
pub mod features;
pub mod files;
pub mod launch;
pub mod livekit;
pub mod login_failures;
pub mod logs;
pub mod maintenance;
pub mod map;
pub mod metrics;
mod migrations;
pub mod moderation;
pub mod nodes;
pub mod players;
pub mod recordings;
pub mod roles;
pub mod schedule;
#[cfg(any(test, feature = "test-support"))]
pub mod scratch;
pub mod servers;
pub mod sessions;
pub mod settings;
pub mod setup_tokens;
mod side;
mod time;
pub mod tools;
pub mod two_factor;
pub mod updates;
pub mod users;

pub use backup::{BackupKind, restore as restore_backup};
pub use changes::ChangesDatabase;
pub use database::{Database, Inspection, StoreError};
pub use logs::LogsDatabase;
pub use metrics::MetricsDatabase;
pub use rusqlite::{Connection, Error as RusqliteError, Transaction};
