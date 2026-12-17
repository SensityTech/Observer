//! Types shared by Observer's crates and exported to the web panel as TypeScript, and the rules
//! that only depend on them.
//!
//! Every type the panel reads derives `TS`; `cargo xtask bindings` regenerates
//! `web/src/api/generated` from them, along with the permission constants of the catalog.

pub mod about;
pub mod access;
pub mod accounts;
pub mod admission;
pub mod allowlist;
pub mod api;
pub mod artifacts;
pub mod audit;
pub mod backups;
pub mod bans;
pub mod build_archive;
pub mod cfg;
pub mod changes;
pub mod clothing;
pub mod convars;
pub mod crash_knowledge;
pub mod debug;
pub mod delegation;
pub mod diagnostics;
pub mod discord;
pub mod docs;
pub mod drops;
pub mod edition;
pub mod enhanced;
pub mod entities;
pub mod error;
pub mod features;
pub mod files;
pub mod findings;
pub mod launch;
pub mod live;
pub mod livekit;
pub mod logs;
pub mod maintenance;
pub mod map;
pub mod metrics;
pub mod moderation;
pub mod nodes;
pub mod permissions;
pub mod players;
pub mod readiness;
pub mod recordings;
pub mod resources;
pub mod schedule;
pub mod server;
pub mod server_data;
pub mod servers;
pub mod settings;
pub mod statistics;
pub mod tools;
pub mod updates;
pub mod views;
