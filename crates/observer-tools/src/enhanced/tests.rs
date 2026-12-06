use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use observer_domain::edition::Edition;
use observer_domain::launch::OneSync;
use observer_domain::readiness::{ReadinessNoteKind, ReadinessReport, ReadinessRule, ReadinessSeverity};

use super::{Input, report};
use crate::resources::scan_cfg;

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
    fs::write(path, text).expect("written");
}

fn manifest(root: &Path, resource: &str, text: &str) {
    write(
        root,
        &format!("resources/{resource}/fxmanifest.lua"),
        &format!("fx_version 'cerulean'\ngame 'gta5'\n{text}"),
    );
}

fn run(root: &Path, onesync: Option<OneSync>, extra: &[(String, String)]) -> ReadinessReport {
    let scan = scan_cfg(root, "server.cfg", Edition::FivemLegacy, None).ok();
    let input = Input {
        folder: root,
        edition: Edition::FivemLegacy,
        cfg: scan.as_ref(),
        system_resources: None,
        onesync,
        extra_arguments: extra,
    };
    report(&input, &AtomicBool::new(false)).expect("a report")
}

/// Each finding as (rule, severity, resource, file, line, subject).
type Row = (
    ReadinessRule,
    ReadinessSeverity,
    Option<String>,
    Option<String>,
    Option<u32>,
    Option<String>,
);

/// A finding's rule, file, line and subject.
type Place = (ReadinessRule, Option<String>, Option<u32>, Option<String>);

fn rows(report: &ReadinessReport) -> Vec<Row> {
    report
        .findings
        .iter()
        .map(|finding| {
            (
                finding.rule,
                finding.severity,
                finding.resource.clone(),
                finding.file.clone(),
                finding.line,
                finding.subject.clone(),
            )
        })
        .collect()
}

fn of(report: &ReadinessReport, rule: ReadinessRule) -> Vec<Row> {
    rows(report).into_iter().filter(|row| row.0 == rule).collect()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands for the optional fields it is compared with"
)]
fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn a_stream_folder_without_its_enhanced_twin_is_to_convert() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure cars\nensure maps\n");
    manifest(root, "cars", "");
    write(root, "resources/cars/stream/a.yft", "x");
    write(root, "resources/cars/stream/b.ytd", "x");
    manifest(root, "maps", "");
    write(root, "resources/maps/stream/a.ymap", "x");
    write(root, "resources/maps/stream_enhanced/a.ymap", "x");
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::StreamFolder),
        [(
            ReadinessRule::StreamFolder,
            ReadinessSeverity::Convert,
            some("cars"),
            some("resources/cars/stream"),
            None,
            None
        )]
    );
    assert_eq!(report.findings[0].count, 2);
    assert_eq!(report.counts.convert, 1);
    assert_eq!(report.counts.resources, 1);
}

#[test]
fn csharp_scripts_and_builders_block() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure sharp\nensure ui\n");
    manifest(
        root,
        "sharp",
        "client_script 'Sharp.Client.net.dll'\nserver_script 'Sharp.Server.net.dll'\n",
    );
    manifest(
        root,
        "ui",
        "dependency 'webpack'\nwebpack_config 'webpack.config.js'\n",
    );
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::CsharpScript)
            .into_iter()
            .map(|row| (row.4, row.5))
            .collect::<Vec<_>>(),
        [
            (Some(3), some("Sharp.Client.net.dll")),
            (Some(4), some("Sharp.Server.net.dll"))
        ]
    );
    assert_eq!(
        of(&report, ReadinessRule::NeedsBuilder)
            .into_iter()
            .map(|row| (row.1, row.5))
            .collect::<Vec<_>>(),
        [
            (ReadinessSeverity::Blocking, some("webpack")),
            (ReadinessSeverity::Check, some("webpack_config"))
        ]
    );
}

#[test]
fn key_value_calls_count_on_the_server_side_only() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure store\n");
    manifest(
        root,
        "store",
        "client_script 'client/*.lua'\nserver_script 'server/main.lua'\nshared_script 'shared.lua'\n",
    );
    write(root, "resources/store/client/a.lua", "SetResourceKvp('a', 'b')\n");
    write(
        root,
        "resources/store/server/main.lua",
        "\n\nlocal v = GetResourceKvpInt('a')\n",
    );
    write(root, "resources/store/shared.lua", "-- SetResourceKvp\n");
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::KvpScript),
        [(
            ReadinessRule::KvpScript,
            ReadinessSeverity::Check,
            some("store"),
            some("resources/store/server/main.lua"),
            Some(3),
            some("GetResourceKvpInt")
        )]
    );
    assert_eq!(report.files_read, 3);
}

#[test]
fn a_ui_calling_another_resources_strict_callbacks_blocks_and_an_opt_out_ends_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure bank\nensure phone\nensure open\n");
    manifest(
        root,
        "bank",
        "client_script 'cl.lua'\nui_page 'html/index.html'\nfiles { 'html/*' }\n",
    );
    write(
        root,
        "resources/bank/cl.lua",
        "RegisterNUICallback('pay', function(d, cb) cb({}) end)\n",
    );
    write(
        root,
        "resources/bank/html/index.html",
        "<script>fetch('https://bank/pay')</script>\n",
    );
    manifest(
        root,
        "open",
        "client_script 'cl.lua'\nnui_callback_strict_mode 'false'\n",
    );
    write(
        root,
        "resources/open/cl.lua",
        "RegisterNuiCallback('ping', function(d, cb) cb({}) end)\n",
    );
    manifest(root, "phone", "ui_page 'ui/app.html'\nfile 'ui/app.js'\n");
    write(
        root,
        "resources/phone/ui/app.html",
        "<script src='app.js'></script>\n",
    );
    write(
        root,
        "resources/phone/ui/app.js",
        "const a = 1;\n$.post('https://Bank/pay');\n$.post('https://open/ping');\n",
    );
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::NuiOtherResource),
        [(
            ReadinessRule::NuiOtherResource,
            ReadinessSeverity::Blocking,
            some("phone"),
            some("resources/phone/ui/app.js"),
            Some(2),
            some("bank")
        )]
    );
    assert_eq!(
        of(&report, ReadinessRule::NuiCallbacks)
            .into_iter()
            .map(|row| row.2)
            .collect::<Vec<_>>(),
        [some("bank")]
    );
}

#[test]
fn an_audio_data_file_found_only_by_its_gen8_suffix_is_reported_and_a_missing_one_is_not() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure sounds\n");
    manifest(
        root,
        "sounds",
        "data_file 'AUDIO_GAMEDATA' 'audio/a_game.dat'\n\
         data_file 'AUDIO_SOUNDDATA' 'audio/a_sounds.dat'\n\
         data_file 'AUDIO_WAVEPACK' 'audio/sfx/dlc_a'\n\
         data_file 'AUDIO_GAMEDATA' 'audio/gone_game.dat'\n",
    );
    write(root, "resources/sounds/audio/a_game.dat151.rel", "x");
    write(root, "resources/sounds/audio/a_sounds.dat54.rel", "x");
    write(root, "resources/sounds/audio/sfx/dlc_a/a.awc", "x");
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::AudioDataFile)
            .into_iter()
            .map(|row| (row.1, row.4, row.5))
            .collect::<Vec<_>>(),
        [
            (ReadinessSeverity::Blocking, Some(3), some("AUDIO_GAMEDATA")),
            (ReadinessSeverity::Check, Some(4), some("AUDIO_SOUNDDATA"))
        ]
    );
}

#[test]
fn mumble_deprecated_natives_and_builders_are_found_in_scripts() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure voice\n");
    manifest(root, "voice", "client_script 'c.lua'\nserver_script 's.js'\n");
    write(
        root,
        "resources/voice/c.lua",
        "MumbleSetVoiceTarget(1)\nMumbleClearVoiceTarget(1)\n",
    );
    write(
        root,
        "resources/voice/s.js",
        "SetPlayerCullingRadius(src, 0.0);\nRegisterResourceBuildTaskFactory('x', () => t);\n",
    );
    let report = run(root, None, &[]);
    let rules: Vec<(ReadinessRule, Option<u32>)> =
        rows(&report).into_iter().map(|row| (row.0, row.4)).collect();
    assert!(rules.contains(&(ReadinessRule::MumbleNative, Some(1))));
    assert!(rules.contains(&(ReadinessRule::DeprecatedNative, Some(1))));
    assert!(rules.contains(&(ReadinessRule::Builder, Some(2))));
    assert_eq!(
        report.findings[0].rule,
        ReadinessRule::Builder,
        "blocking findings come first"
    );
    assert_eq!(
        report
            .findings
            .iter()
            .find(|f| f.rule == ReadinessRule::MumbleNative)
            .map(|f| f.count),
        Some(2)
    );
}

#[test]
fn the_cfg_chain_and_the_launch_settings_are_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(
        root,
        "server.cfg",
        "endpoint_add_tcp \"0.0.0.0:30120\"\nendpoint_add_tcp \"[::]:30120\"\nexec extra.cfg\nsv_requestParanoia 2\n",
    );
    write(
        root,
        "extra.cfg",
        "increase_pool_size \"CMoveObject\" 1000\nset sv_netHttp2 true\n",
    );
    let extra = [("moo".to_owned(), "31337".to_owned())];
    let report = run(root, Some(OneSync::Legacy), &extra);
    let cfg: Vec<Place> = rows(&report)
        .into_iter()
        .map(|row| (row.0, row.3, row.4, row.5))
        .collect();
    assert!(cfg.contains(&(ReadinessRule::Endpoints, some("server.cfg"), Some(2), some("tcp"))));
    assert!(cfg.contains(&(
        ReadinessRule::CommandNotFound,
        some("server.cfg"),
        Some(4),
        some("sv_requestParanoia")
    )));
    assert!(cfg.contains(&(
        ReadinessRule::PoolNotAllowed,
        some("extra.cfg"),
        Some(1),
        some("CMoveObject")
    )));
    assert!(cfg.contains(&(
        ReadinessRule::RemovedConvar,
        some("extra.cfg"),
        Some(2),
        some("sv_netHttp2")
    )));
    assert!(cfg.contains(&(ReadinessRule::OnesyncMode, None, None, some("legacy"))));
    assert!(cfg.contains(&(ReadinessRule::DevMode, None, None, some("moo"))));
    assert_eq!(
        report.findings[0].rule,
        ReadinessRule::OnesyncMode,
        "Observer's OneSync setting blocks"
    );
}

#[test]
fn the_key_value_database_is_to_migrate_until_cfx_server_has_its_own() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "");
    write(root, "db/default/CURRENT", "x");
    let before = run(root, None, &[]);
    assert_eq!(
        of(&before, ReadinessRule::KvpDatabase),
        [(
            ReadinessRule::KvpDatabase,
            ReadinessSeverity::Convert,
            None,
            some("db"),
            None,
            some("default")
        )]
    );
    write(root, "local-database/default", "x");
    let after = run(root, None, &[]);
    assert_eq!(
        of(&after, ReadinessRule::KvpDatabase)[0].1,
        ReadinessSeverity::Check
    );
}

#[test]
fn an_escrowed_resource_blocks() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(
        root,
        "server.cfg",
        "ensure paid
",
    );
    manifest(
        root,
        "paid",
        "client_script 'c.lua'
",
    );
    write(root, "resources/paid/.fxap", "x");
    let report = run(root, None, &[]);
    assert_eq!(
        of(&report, ReadinessRule::Escrowed),
        [(
            ReadinessRule::Escrowed,
            ReadinessSeverity::Blocking,
            some("paid"),
            some("resources/paid"),
            None,
            None
        )]
    );
}

#[test]
fn without_a_cfg_every_resource_is_read_and_the_report_says_so() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    manifest(root, "cars", "");
    write(root, "resources/cars/stream/a.yft", "x");
    let report = run(root, None, &[]);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.kind == ReadinessNoteKind::CfgUnread)
    );
    assert_eq!(of(&report, ReadinessRule::StreamFolder).len(), 1);
    assert_eq!(report.resources.len(), 1);
}

#[test]
fn nothing_in_the_server_folder_is_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    write(root, "server.cfg", "ensure cars\n");
    manifest(root, "cars", "client_script 'c.lua'\n");
    write(root, "resources/cars/c.lua", "SetResourceKvp('a', 'b')\n");
    let listing = |root: &Path| {
        let mut all = Vec::new();
        let mut queue = vec![root.to_path_buf()];
        while let Some(folder) = queue.pop() {
            for entry in fs::read_dir(folder).expect("listed").flatten() {
                let meta = entry.metadata().expect("metadata");
                if meta.is_dir() {
                    // A folder's own times move lazily on NTFS: its entries are compared instead.
                    queue.push(entry.path());
                    all.push((entry.path(), 0, None));
                } else {
                    all.push((entry.path(), meta.len(), meta.modified().ok()));
                }
            }
        }
        all.sort();
        all
    };
    let before = listing(root);
    run(root, None, &[]);
    assert_eq!(listing(root), before);
}
