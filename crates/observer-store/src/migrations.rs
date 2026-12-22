use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations, SchemaVersion};
use tracing::info;

use crate::backup::{self, BackupKind};
use crate::database::StoreError;

/// Applied in order and never edited once released: a schema change is a new file.
const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../migrations/0001_instance.sql")),
    M::up(include_str!("../migrations/0002_accounts.sql")),
    M::up(include_str!("../migrations/0003_launch.sql")),
    M::up(include_str!("../migrations/0004_launch_version.sql")),
    M::up(include_str!("../migrations/0005_schedule.sql")),
    M::up(include_str!("../migrations/0006_artifacts.sql")),
    M::up(include_str!("../migrations/0007_diagnostics.sql")),
    M::up(include_str!("../migrations/0008_file_access.sql")),
    M::up(include_str!("../migrations/0009_players.sql")),
    M::up(include_str!("../migrations/0010_tools.sql")),
    M::up(include_str!("../migrations/0011_hang_detection.sql")),
    M::up(include_str!("../migrations/0012_features.sql")),
    M::up(include_str!("../migrations/0013_backups.sql")),
    M::up(include_str!("../migrations/0014_player_labels.sql")),
    M::up(include_str!("../migrations/0015_bans.sql")),
    M::up(include_str!("../migrations/0016_cfg_versions.sql")),
    M::up(include_str!("../migrations/0017_tool_staged.sql")),
    M::up(include_str!("../migrations/0018_debug_hosts.sql")),
    M::up(include_str!("../migrations/0019_ban_edits_templates.sql")),
    M::up(include_str!("../migrations/0020_allowlist.sql")),
    M::up(include_str!("../migrations/0021_maintenance.sql")),
    M::up(include_str!("../migrations/0022_stop_hold.sql")),
    M::up(include_str!("../migrations/0023_edition.sql")),
    M::up(include_str!("../migrations/0024_roles.sql")),
    M::up(include_str!("../migrations/0025_program_builds.sql")),
    M::up(include_str!("../migrations/0026_discord.sql")),
    M::up(include_str!("../migrations/0027_schedule_rules.sql")),
    M::up(include_str!("../migrations/0028_follow_latest.sql")),
    M::up(include_str!("../migrations/0029_account_language.sql")),
    M::up(include_str!("../migrations/0030_crash_knowledge.sql")),
    M::up(include_str!("../migrations/0031_log_searches.sql")),
    M::up(include_str!("../migrations/0032_servers.sql")),
    M::up(include_str!("../migrations/0033_server_rows.sql")),
    M::up(include_str!("../migrations/0034_audit_server.sql")),
    M::up(include_str!("../migrations/0035_role_servers.sql")),
    M::up(include_str!("../migrations/0036_user_servers.sql")),
    M::up(include_str!("../migrations/0037_server_players.sql")).foreign_key_check(),
    M::up(include_str!("../migrations/0038_nodes.sql")),
    M::up(include_str!("../migrations/0039_ban_txadmin.sql")),
    M::up(include_str!("../migrations/0040_two_factor.sql")),
    M::up(include_str!("../migrations/0041_hub_central.sql")),
    M::up(include_str!("../migrations/0042_texture_changes.sql")).foreign_key_check(),
    M::up(include_str!("../migrations/0043_discord_two_factor.sql")),
    M::up(include_str!("../migrations/0044_recordings.sql")),
    M::up(include_str!("../migrations/0045_livekit.sql")),
    M::up(include_str!("../migrations/0046_one_off_replaces.sql")),
    M::up(include_str!("../migrations/0047_crash_console.sql")),
];

/// The schema version this build migrates to.
pub(crate) fn latest() -> usize {
    MIGRATIONS.len()
}

/// Brings the schema to the latest version, after a backup if an existing database changes.
pub(crate) fn apply(conn: &mut Connection, backups: &Path) -> Result<(), StoreError> {
    let migrations = Migrations::from_slice(MIGRATIONS);
    let known = latest();
    match migrations.current_version(conn)? {
        SchemaVersion::Outside(found) => {
            return Err(StoreError::TooNew {
                found: found.get(),
                known,
            });
        }
        SchemaVersion::Inside(current) if current.get() < known => {
            let backup = backup::create(conn, backups, BackupKind::PreMigration)?;
            info!(
                from = current.get(),
                to = known,
                backup = %backup.display(),
                "migrating the state database"
            );
        }
        SchemaVersion::NoneSet | SchemaVersion::Inside(_) => {}
    }

    to_latest(conn, &migrations)
}

/// A table that others point at is rebuilt with foreign keys off, as SQLite asks: dropping it with
/// them on would delete or blank what points at it. A migration that needs it checks them.
fn to_latest(conn: &mut Connection, migrations: &Migrations<'_>) -> Result<(), StoreError> {
    conn.pragma_update(None, "foreign_keys", false)?;
    let migrated = migrations.to_latest(conn);
    conn.pragma_update(None, "foreign_keys", true)?;
    migrated?;
    Ok(())
}

/// Refuses a database whose schema is not exactly this build's, without changing it.
pub(crate) fn require_latest(conn: &Connection) -> Result<(), StoreError> {
    let known = latest();
    match Migrations::from_slice(MIGRATIONS).current_version(conn)? {
        SchemaVersion::Inside(current) if current.get() == known => Ok(()),
        SchemaVersion::Outside(found) => Err(StoreError::TooNew {
            found: found.get(),
            known,
        }),
        SchemaVersion::Inside(found) => Err(StoreError::NotMigrated {
            found: found.get(),
            known,
        }),
        SchemaVersion::NoneSet => Err(StoreError::NotMigrated { found: 0, known }),
    }
}

#[cfg(test)]
mod tests {
    use observer_domain::artifacts::BuildPlatform;
    use observer_domain::edition::{Edition, ServerProgram};

    use super::*;

    #[test]
    fn migrations_are_valid() {
        Migrations::from_slice(MIGRATIONS).validate().unwrap();
    }

    #[test]
    fn a_0005_database_moves_its_build_folder_to_the_artifact_state() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 5).unwrap();
        conn.execute(
            "INSERT INTO launch_settings (server_id, build_path, data_path, cfg_file, onesync, auto_start,
                 txadmin_events, extra_arguments, version, updated_at)
             VALUES ('default', ?1, ?2, 'server.cfg', 'on',
                 1, 0, '[]', 7, '2026-10-28T09:00:00.000Z')",
            [r"C:\FXServer\build", r"C:\FXServer\server-data"],
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let stored = crate::launch::get(&conn, "default").unwrap().unwrap();
        assert_eq!(stored.version, 7);
        assert_eq!(stored.settings.data_path, r"C:\FXServer\server-data");
        assert_eq!(stored.legacy_build_path.as_deref(), Some(r"C:\FXServer\build"));
        let state = crate::artifacts::state(&conn, "default", ServerProgram::FxServer).unwrap();
        assert_eq!(state.legacy_build_path.as_deref(), Some(r"C:\FXServer\build"));
        assert_eq!(state.selected, None);
        let columns: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('launch_settings') WHERE name = 'build_path'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(columns, 0);
    }
    #[test]
    fn the_audit_log_rebuild_keeps_every_row_its_sequence_and_its_triggers() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 7).unwrap();
        for (id, actor) in [(1, "user"), (2, "cli"), (3, "anonymous"), (4, "system")] {
            conn.execute(
                "INSERT INTO audit_log (id, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target,
                     outcome, details, expires_at)
                 VALUES (?1, '2026-10-30T09:00:00.000Z', ?2, 7, 'owner', '192.0.2.4', 'Firefox', 'login', NULL,
                     'success', '{\"a\":1}', '2027-10-30T09:00:00.000Z')",
                rusqlite::params![id, actor],
            )
            .unwrap();
        }
        // The newest entry gone, as if purged: its id must never come back.
        conn.execute_batch("DROP TRIGGER audit_log_kept_until_purged; DELETE FROM audit_log WHERE id = 4;")
            .unwrap();
        let rows = |conn: &Connection| -> Vec<String> {
            let mut statement = conn
                .prepare("SELECT id, at, actor_kind, actor_id, actor_name, ip, user_agent, action, target, outcome, details, expires_at FROM audit_log ORDER BY id")
                .unwrap();
            statement
                .query_map([], |row| {
                    Ok((0..12)
                        .map(|i| format!("{:?}", row.get_ref(i).unwrap()))
                        .collect::<Vec<_>>()
                        .join("|"))
                })
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let before = rows(&conn);

        to_latest(&mut conn, &migrations).unwrap();

        assert_eq!(rows(&conn), before);
        conn.execute(
            "INSERT INTO audit_log (at, actor_kind, actor_id, actor_name, action, outcome, expires_at)
             VALUES ('2026-10-31T09:00:00.000Z', 'service', 3, '+deploy-main', 'file_written', 'success',
                 '2027-10-31T09:00:00.000Z')",
            [],
        )
        .unwrap();
        let newest: i64 = conn
            .query_row("SELECT max(id) FROM audit_log", [], |row| row.get(0))
            .unwrap();
        assert_eq!(newest, 5);
        let update = conn.execute("UPDATE audit_log SET action = 'x' WHERE id = 1", []);
        assert!(update.unwrap_err().to_string().contains("append-only"));
        let delete = conn.execute("DELETE FROM audit_log WHERE id = 1", []);
        assert!(delete.unwrap_err().to_string().contains("kept until"));
        let indexes: Vec<String> = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'audit_log' AND name LIKE 'audit_log_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            indexes,
            [
                "audit_log_action",
                "audit_log_actor",
                "audit_log_expires",
                "audit_log_server"
            ]
        );
    }

    #[test]
    fn a_0009_database_gains_empty_tool_tables_and_keeps_the_uploads_they_share() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 9).unwrap();
        let now = "2026-10-31T09:00:00Z".parse().unwrap();
        crate::files::record_upload(
            &conn,
            "default",
            r"C:\FXServer\server-data",
            "resources/maps",
            ".observer-upload-0000",
            now,
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        assert_eq!(crate::files::uploads(&conn).unwrap().len(), 1);
        for table in ["tool_settings", "tool_runs", "tool_changes"] {
            let rows: i64 = conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0))
                .unwrap();
            assert_eq!(rows, 0, "{table}");
        }
        let tool = observer_domain::tools::ToolKind::DuplicateArchetypes;
        let (settings, version) = crate::tools::settings(&conn, "default", tool).unwrap();
        assert_eq!(settings, observer_domain::tools::ToolSettings::default());
        assert_eq!(version, None);
    }

    #[test]
    fn a_0038_database_keeps_its_tool_changes_and_takes_texture_dictionaries() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 38).unwrap();
        let change = |format: &str, path: &str| {
            format!(
                "INSERT INTO tool_changes (server_id, tool, folder_path, folder_id, path, resource, format,
                     original_sha256, patched_sha256, removals, state, opened_run, changed_run, opened_at,
                     changed_at)
                 VALUES ('default', 'duplicateArchetypes', 'D:/server-data', 'v-1', '{path}', 'props',
                     '{format}', '{original}', '{patched}', '[]', 'applied', 1, 1,
                     '2026-12-01T09:00:00.000Z', '2026-12-01T09:00:01.000Z')",
                original = "a".repeat(64),
                patched = "b".repeat(64),
            )
        };
        conn.execute_batch(
            "INSERT INTO tool_runs (server_id, tool, trigger, mode, started_at)
             VALUES ('default', 'duplicateArchetypes', 'panel', 'fix', '2026-12-01T09:00:00.000Z')",
        )
        .unwrap();
        conn.execute_batch(&change("ytyp", "resources/props/stream/camp.ytyp"))
            .unwrap();
        assert!(
            conn.execute_batch(&change("ytd", "resources/maps/stream/pier.ytd"))
                .is_err()
        );

        to_latest(&mut conn, &migrations).unwrap();

        let kept: (i64, String, String) = conn
            .query_row("SELECT id, path, format FROM tool_changes", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!(
            kept,
            (
                1,
                "resources/props/stream/camp.ytyp".to_owned(),
                "ytyp".to_owned()
            )
        );
        conn.execute_batch(&change("ytd", "resources/maps/stream/pier.ytd"))
            .unwrap();
        assert!(
            conn.execute_batch(&change("ydr", "resources/maps/stream/dock.ydr"))
                .is_err()
        );
        let next: i64 = conn
            .query_row("SELECT max(id) FROM tool_changes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(next, 2);
        let indexes: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'index' AND tbl_name = 'tool_changes'
                     AND name LIKE 'tool_changes_%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(indexes, 6);
    }

    #[test]
    fn a_0018_database_keeps_its_bans_without_an_edit_or_a_template() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 18).unwrap();
        conn.execute(
            "INSERT INTO ban (code, name, reason, by_name, created_at, ends_at)
             VALUES ('K7QM-2XPA', 'kaito', 'Aimbot on stream', 'maxime', '2026-11-09T20:00:00.000Z', NULL)",
            [],
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let now = "2026-11-10T00:00:00Z".parse().unwrap();
        let ban = crate::bans::by_code(&conn, "default", "K7QM-2XPA", now)
            .unwrap()
            .unwrap();
        assert_eq!(ban.reason, "Aimbot on stream");
        assert_eq!(ban.edits, []);
        assert_eq!(crate::bans::templates(&conn).unwrap(), []);
    }

    #[test]
    fn a_0010_database_detects_hangs_after_six_minutes_and_keeps_its_launch_settings() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 10).unwrap();
        conn.execute(
            "INSERT INTO launch_settings (server_id, data_path, cfg_file, onesync, auto_start,
                 txadmin_events, extra_arguments, version, updated_at)
             VALUES ('default', ?1, 'configs/live.cfg', 'legacy', 1, 1,
                 '[{\"name\":\"sv_hostname\",\"value\":\"Lab\"}]', 4, '2026-10-31T09:00:00.000Z')",
            [r"C:\FXServer\server-data"],
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let stored = crate::launch::get(&conn, "default").unwrap().unwrap();
        assert_eq!(stored.version, 4);
        assert_eq!(stored.settings.data_path, r"C:\FXServer\server-data");
        assert_eq!(stored.settings.cfg_file, "configs/live.cfg");
        assert!(stored.settings.auto_start && stored.settings.txadmin_events);
        assert_eq!(stored.settings.extra_arguments.len(), 1);
        assert!(stored.settings.hang_detection);
        assert_eq!(stored.settings.hang_timeout_seconds, 360);
        for (detection, seconds) in [(2, 360), (1, 59), (0, 3601), (1, 90), (1, 3599)] {
            let refused = conn.execute(
                "UPDATE launch_settings SET hang_detection = ?1, hang_timeout_seconds = ?2",
                [detection, seconds],
            );
            assert!(refused.is_err(), "{detection} {seconds}");
        }
        conn.execute(
            "UPDATE launch_settings SET hang_detection = 0, hang_timeout_seconds = 3600",
            [],
        )
        .unwrap();
    }

    #[test]
    fn a_0021_database_waits_a_minute_for_the_resources_that_hold_a_stop() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 21).unwrap();
        conn.execute(
            "INSERT INTO launch_settings (server_id, data_path, cfg_file, onesync, auto_start,
                 txadmin_events, extra_arguments, version, updated_at, hang_detection, hang_timeout_seconds)
             VALUES ('default', ?1, 'server.cfg', 'on', 1, 0, '[]', 4, '2026-11-11T09:00:00.000Z', 0, 900)",
            [r"C:\FXServer\server-data"],
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let stored = crate::launch::get(&conn, "default").unwrap().unwrap();
        assert_eq!(stored.version, 4);
        assert!(!stored.settings.hang_detection);
        assert_eq!(stored.settings.hang_timeout_seconds, 900);
        assert_eq!(stored.settings.stop_hold_seconds, 60);
        for seconds in [0, 4, 601] {
            let refused = conn.execute("UPDATE launch_settings SET stop_hold_seconds = ?1", [seconds]);
            assert!(refused.is_err(), "{seconds}");
        }
        conn.execute("UPDATE launch_settings SET stop_hold_seconds = 600", [])
            .unwrap();
    }

    #[test]
    fn a_0022_database_ran_fivem_legacy() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 22).unwrap();
        conn.execute(
            "INSERT INTO launch_settings (server_id, data_path, cfg_file, onesync, auto_start,
                 txadmin_events, extra_arguments, version, updated_at)
             VALUES ('default', ?1, 'server.cfg', 'legacy', 1, 0, '[]', 7, '2026-12-06T09:00:00.000Z')",
            [r"C:\FXServer\server-data"],
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let stored = crate::launch::get(&conn, "default").unwrap().unwrap();
        assert_eq!(stored.version, 7);
        assert_eq!(stored.settings.edition, Edition::FivemLegacy);
        let refused = conn.execute("UPDATE launch_settings SET edition = 'enhanced'", []);
        assert!(refused.is_err());
        conn.execute("UPDATE launch_settings SET edition = 'fivemEnhanced'", [])
            .unwrap();
    }

    #[test]
    fn a_0023_database_keeps_its_builds_as_fxservers() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 23).unwrap();
        conn.execute_batch(
            "INSERT INTO artifact_state (server_id, selected_build, highest_run, legacy_build_path, version,
                 updated_at)
                 VALUES ('default', 38435, 38435, 'C:\\FXServer\\build', 3, '2026-12-06T09:00:00.000Z');
             INSERT INTO artifact_builds (platform, build, commit_sha, branch, url, first_seen_at,
                 last_listed_at)
                 VALUES ('windows', 37872, '0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607', 'master', 'https://x',
                     '2026-12-06T09:00:00.000Z', '2026-12-06T09:00:00.000Z');
             INSERT INTO artifact_fingerprints (platform, build, archive_sha256, first_at)
                 VALUES ('windows', 37872, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
                     '2026-12-06T09:00:00.000Z');",
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let fx = ServerProgram::FxServer;
        let state = crate::artifacts::state(&conn, "default", fx).unwrap();
        assert_eq!(
            (state.selected, state.highest_run, state.version),
            (Some(38435), Some(38435), 3)
        );
        assert_eq!(state.legacy_build_path.as_deref(), Some(r"C:\FXServer\build"));
        assert_eq!(
            crate::artifacts::state(&conn, "default", ServerProgram::CfxServer)
                .unwrap()
                .selected,
            None
        );
        let seen = crate::artifacts::seen(&conn, fx, BuildPlatform::Windows).unwrap();
        assert_eq!(
            seen[0].commit.as_deref(),
            Some("0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607")
        );
        assert!(
            crate::artifacts::fingerprint(&conn, fx, BuildPlatform::Windows, 37872)
                .unwrap()
                .is_some()
        );
        conn.execute(
            "INSERT INTO artifact_builds (program, platform, build, url, first_seen_at, last_listed_at)
             VALUES ('cfxServer', 'windows', 182, 'https://x', 'a', 'a')",
            [],
        )
        .unwrap();
    }
    #[test]
    fn a_0031_database_keeps_everything_on_the_default_server() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 31).unwrap();
        conn.execute_batch(
            "INSERT INTO launch_settings (server_id, data_path, cfg_file, onesync, auto_start,
                 txadmin_events, extra_arguments, version, updated_at)
                 VALUES ('default', '/srv/fivem/server-data', 'server.cfg', 'on', 1, 0, '[]', 4,
                     '2026-12-06T09:00:00.000Z');
             INSERT INTO schedule_settings (server_id, enabled, mode, times, interval_minutes, warnings,
                 skip_after_start, version, updated_at)
                 VALUES ('default', 1, 'fixed_times', '[\"06:00\"]', 360, '[5]', 0, 2,
                     '2026-12-06T09:00:00.000Z');",
        )
        .unwrap();
        let created: String = conn
            .query_row("SELECT created_at FROM instance", [], |row| row.get(0))
            .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let servers = crate::servers::list(&conn).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!((servers[0].id.as_str(), servers[0].position), ("default", 0));
        assert_eq!(servers[0].created_at, created.parse().unwrap());
        let stored = crate::launch::get(&conn, "default").unwrap().unwrap();
        assert_eq!(
            (stored.version, stored.settings.cfg_file.as_str()),
            (4, "server.cfg")
        );
        let schedule: i64 = conn
            .query_row(
                "SELECT version FROM schedule_settings WHERE server_id = 'default'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(schedule, 2);
    }
    #[test]
    fn a_0032_database_keeps_its_open_sessions_crashes_and_connections_on_the_default_server() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 32).unwrap();
        conn.execute_batch(
            "INSERT INTO player (id, license, pseudonym, name, first_seen, last_seen)
                 VALUES (1, 'license:0000000000000000000000000000000000000001', zeroblob(16), 'Ada', '2026-12-06T09:00:00.000Z', '2026-12-06T09:00:00.000Z');
             INSERT INTO player_open_session (key, player, started, session) VALUES (zeroblob(16), 1, '2026-12-06T09:00:00.000Z', 7);
             INSERT INTO crash (at, kind, analysis_state, updated_at)
                 VALUES ('2026-12-06T09:00:00.000Z', 'crash', 'noDump', '2026-12-06T09:00:00.000Z');
             INSERT INTO connection_seen (protocol, address, port, process, first_seen, last_seen, peak)
                 VALUES ('tcp', '1.2.3.4', 443, 'FXServer.exe', '2026-12-06T09:00:00.000Z', '2026-12-06T09:00:00.000Z', 3);
             INSERT INTO tree_process (run_started, generation, pid, truncated, kind, started_at,
                 last_started_at, count)
                 VALUES ('2026-12-06T09:00:00.000Z', 1, 4120, 0, 'node', '2026-12-06T09:00:00.000Z', '2026-12-06T09:00:00.000Z', 1);",
        )
        .unwrap();

        to_latest(&mut conn, &migrations).unwrap();

        let records = crate::players::open_records(&conn, "default").unwrap();
        assert_eq!(
            records.iter().map(|record| record.session).collect::<Vec<_>>(),
            [7]
        );
        assert_eq!(crate::players::open_records(&conn, "test").unwrap(), []);
        let now = "2026-12-07T09:00:00Z".parse().unwrap();
        assert_eq!(
            crate::diagnostics::crashes(&conn, "default", 10, now)
                .unwrap()
                .len(),
            1
        );
        let since = "2000-01-01T00:00:00Z".parse().unwrap();
        let connections = crate::diagnostics::connections_since(&conn, "default", since, 10).unwrap();
        assert_eq!(connections.len(), 1);
        let processes = crate::diagnostics::processes(&conn, "default", 10).unwrap();
        assert_eq!(processes.len(), 1);
    }

    #[test]
    fn a_0035_database_keeps_each_entry_s_server_and_takes_hub_actors() {
        let mut conn = Connection::open_in_memory().unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 35).unwrap();
        conn.execute_batch(
            "INSERT INTO audit_log (at, actor_kind, actor_id, actor_name, action, outcome, expires_at, server)
                 VALUES ('2026-12-06T09:00:00.000Z', 'user', 1, 'ada', 'server_started', 'success',
                     '2027-12-06T09:00:00.000Z', 'test');",
        )
        .unwrap();
        let refused = conn.execute(
            "INSERT INTO audit_log (at, actor_kind, action, outcome, expires_at)
                 VALUES ('2026-12-06T09:00:00.000Z', 'hub', 'server_started', 'success', '2027-12-06T09:00:00.000Z')",
            [],
        );
        assert!(refused.is_err(), "no hub actor before the nodes");

        migrations.to_latest(&mut conn).unwrap();

        let server: Option<String> = conn
            .query_row("SELECT server FROM audit_log WHERE id = 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(server.as_deref(), Some("test"));
        conn.execute(
            "INSERT INTO audit_log (at, actor_kind, actor_name, action, outcome, expires_at, server)
                 VALUES ('2026-12-07T09:00:00.000Z', 'hub', 'hub:ada', 'server_started', 'success',
                     '2027-12-07T09:00:00.000Z', 'default')",
            [],
        )
        .unwrap();
    }

    #[test]
    fn a_0035_database_keeps_its_players_bans_and_passes_on_the_default_server_and_loses_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let migrations = Migrations::from_slice(MIGRATIONS);
        migrations.to_version(&mut conn, 35).unwrap();
        fill_0035(&conn);
        let count = |conn: &Connection, table: &str| -> i64 {
            conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row.get(0))
                .unwrap()
        };
        let tables = [
            "player",
            "player_day",
            "player_open_session",
            "player_identifier",
            "player_name",
            "player_label",
            "player_forgotten",
            "ban",
            "ban_identifier",
            "crash_finding",
            "allowlist_approval",
            "allowlist_request",
            "maintenance_pass",
        ];
        let before: Vec<i64> = tables.iter().map(|table| count(&conn, table)).collect();

        to_latest(&mut conn, &migrations).unwrap();

        let after: Vec<i64> = tables.iter().map(|table| count(&conn, table)).collect();
        assert_eq!(after, before);
        assert!(after.iter().all(|rows| *rows == 1), "{after:?}");
        for table in [
            "player",
            "player_forgotten",
            "allowlist_approval",
            "allowlist_request",
            "maintenance_pass",
        ] {
            let elsewhere: i64 = conn
                .query_row(
                    &format!("SELECT count(*) FROM {table} WHERE server_id <> 'default'"),
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(elsewhere, 0, "{table}");
        }
        let profile = crate::players::profile(&conn, "default", 4, "2026-12-01")
            .unwrap()
            .unwrap();
        assert_eq!(
            (profile.summary.name.as_str(), profile.summary.play_ms),
            ("Ada", 3_600_000)
        );
        assert_eq!(
            crate::players::profile(&conn, "test", 4, "2026-12-01").unwrap(),
            None
        );
        let now = "2026-12-07T09:00:00Z".parse().unwrap();
        let ban = crate::bans::by_code(&conn, "test", "K7QM-2XPA", now)
            .unwrap()
            .unwrap();
        assert_eq!((ban.server, ban.player), (None, None));
        let ban = crate::bans::by_code(&conn, "default", "K7QM-2XPA", now)
            .unwrap()
            .unwrap();
        assert_eq!(ban.player, Some(4));
        let broken: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(broken, 0);
        let foreign_keys: bool = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert!(foreign_keys);
        conn.execute(
            "INSERT INTO player (server_id, license, pseudonym, name, first_seen, last_seen)
             VALUES ('test', 'license:00000000000000000000000000000000000000a1', zeroblob(16), 'Ada',
                 '2026-12-07T09:00:00.000Z', '2026-12-07T09:00:00.000Z')",
            [],
        )
        .unwrap();
        let again = conn.execute(
            "INSERT INTO player (server_id, license, pseudonym, name, first_seen, last_seen)
             VALUES ('default', 'license:00000000000000000000000000000000000000a1', randomblob(16), 'Ada',
                 '2026-12-07T09:00:00.000Z', '2026-12-07T09:00:00.000Z')",
            [],
        );
        assert!(again.is_err());
        assert_player_indexes(&conn);
    }

    /// A database at version 35 with a player and everything that hangs on them, a ban made from
    /// their profile, a finding, an approval, a request and a pass.
    fn fill_0035(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO player (id, license, pseudonym, name, first_seen, last_seen, play_ms, sessions)
                 VALUES (4, 'license:00000000000000000000000000000000000000a1', zeroblob(16), 'Ada',
                     '2026-12-01T09:00:00.000Z', '2026-12-06T09:00:00.000Z', 3600000, 2);
             INSERT INTO player_day (player, day, play_ms, sessions) VALUES (4, '2026-12-06', 3600000, 2);
             INSERT INTO player_open_session (key, player, started, session)
                 VALUES (zeroblob(16), 4, '2026-12-06T09:00:00.000Z', 7);
             INSERT INTO identifier (id, kind, value) VALUES (9, 'discord', '1234');
             INSERT INTO player_identifier (player, identifier, first_seen, last_seen, times)
                 VALUES (4, 9, '2026-12-01T09:00:00.000Z', '2026-12-06T09:00:00.000Z', 3);
             INSERT INTO player_name (player, name, first_seen, last_seen)
                 VALUES (4, 'Ada', '2026-12-01T09:00:00.000Z', '2026-12-06T09:00:00.000Z');
             INSERT INTO player_label (player, name, label_id, first_seen, last_seen)
                 VALUES (4, 'Ada Byron', '12', '2026-12-01T09:00:00.000Z', '2026-12-06T09:00:00.000Z');
             INSERT INTO player_forgotten (fingerprint, at) VALUES (randomblob(16), '2026-12-02T09:00:00.000Z');
             INSERT INTO ban (id, code, player, name, license, reason, by_name, created_at)
                 VALUES (2, 'K7QM-2XPA', 4, 'Ada', 'license:00000000000000000000000000000000000000a1',
                     'Aimbot', 'maxime', '2026-12-06T10:00:00.000Z');
             INSERT INTO ban_identifier (ban, kind, value) VALUES (2, 'license', '00000000000000000000000000000000000000a1');
             INSERT INTO crash_note (id, key, origin, note, author, written)
                 VALUES (1, '0123456789abcdef0123456789abcdef', 'server', '{}', 'maxime', '2026-12-06T10:00:00.000Z');
             INSERT INTO crash_finding (note, player, text, by, at)
                 VALUES (1, 4, 'Seen twice', 'maxime', '2026-12-06T10:00:00.000Z');
             INSERT INTO allowlist_approval (license, name, by_name, approved_at)
                 VALUES ('license:00000000000000000000000000000000000000a1', 'Ada', 'maxime', '2026-12-06T10:00:00.000Z');
             INSERT INTO allowlist_request (code, license, first_at, last_at)
                 VALUES ('ABC-DEF', 'license:00000000000000000000000000000000000000b2', '2026-12-06T10:00:00.000Z',
                     '2026-12-06T10:00:00.000Z');
             INSERT INTO maintenance_pass (license, by_name, added_at)
                 VALUES ('license:00000000000000000000000000000000000000a1', 'maxime', '2026-12-06T10:00:00.000Z');",
        )
        .unwrap();
    }

    fn assert_player_indexes(conn: &Connection) {
        let indexes: Vec<String> = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'player'
                     AND name LIKE 'player_by_%' ORDER BY name",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            indexes,
            [
                "player_by_first_seen",
                "player_by_last_seen",
                "player_by_name",
                "player_by_play",
                "player_by_sessions"
            ]
        );
    }
}
