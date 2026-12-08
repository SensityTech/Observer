//! The texture optimiser on synthetic servers: a heavy dictionary is planned from the name FXServer
//! gives it, its textures over the side are halved through the journal with the original kept, a
//! second pass adds to the first, and an undo by run or by file puts back what each took out. A
//! corpus test runs the same on real dictionaries when `OBSERVER_TEXTURE_CORPUS` names a folder of
//! copies.

// The helpers below are test code too, though not inside a `#[test]` function.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use common::Server;
use common::fixes::{Fixes, outcomes, sha256};
use observer_clothing::textures::{sample_ytd, weigh_ytd};
use observer_domain::tools::{TextureAsked, TextureLeft};
use observer_gamefiles::rsc7::memory;
use observer_tools::edit::Taken;
use observer_tools::fix::{CloseReason, Outcome, Selection, Skip};
use observer_tools::textures::{self, Gain, Plan, declared};

const PIER: &str = "resources/[maps]/maps/stream/pier.ytd";

/// A server whose `maps` resource streams `pier.ytd`: a 256-pixel wall, a 64-pixel sign and a
/// 512 × 128 floor.
fn maps() -> Server {
    let server = Server::new();
    server.resource("[maps]/maps", "");
    server.cfg("ensure [maps]\n");
    server.write(
        PIER,
        sample_ytd(&[("wall", 256, 256), ("sign", 64, 64), ("floor", 512, 128)]),
    );
    server
}

fn asked(resource: &str, file: &str) -> TextureAsked {
    TextureAsked {
        resource: resource.to_owned(),
        file: file.to_owned(),
    }
}

fn plan(server: &Server, files: &[TextureAsked], max_side: u32) -> Plan {
    textures::plan(
        &server.index(),
        &Fixes::folder(server),
        files,
        max_side,
        Gain::Measured,
        &AtomicBool::new(false),
    )
}

/// Each texture's sides, by name.
fn sides(path: &Path) -> Vec<(String, u32, u32)> {
    let mut sides: Vec<(String, u32, u32)> = weigh_ytd(&fs::read(path).unwrap())
        .unwrap()
        .into_iter()
        .map(|texture| (texture.name, texture.width, texture.height))
        .collect();
    sides.sort();
    sides
}

fn side(name: &str, width: u32, height: u32) -> (String, u32, u32) {
    (name.to_owned(), width, height)
}

#[test]
fn a_heavy_dictionary_is_planned_from_the_name_fxserver_gives_it() {
    let server = maps();

    let plan = plan(
        &server,
        &[asked("maps", "pier.ytd"), asked("maps", "pier.ytd")],
        128,
    );

    assert_eq!(plan.report.max_side, 128);
    assert_eq!(plan.report.files.len(), 1);
    let file = &plan.report.files[0];
    assert_eq!(file.path.as_deref(), Some(PIER));
    assert_eq!(file.left, None);
    let planned: Vec<(&str, u8, u32, u32)> = file
        .textures
        .iter()
        .map(|texture| {
            (
                texture.name.as_str(),
                texture.levels,
                texture.new_width,
                texture.new_height,
            )
        })
        .collect();
    assert_eq!(planned.len(), 2);
    assert!(planned.contains(&("wall", 1, 128, 128)));
    assert!(planned.contains(&("floor", 2, 128, 32)));
    assert!(file.planned_memory < file.memory);
    assert_eq!(
        Some(file.memory),
        declared(&fs::read(server.root().join(PIER)).unwrap())
    );
    assert_eq!(plan.edits.len(), 1);
    assert_eq!(
        plan.edits[0].sha256,
        sha256(&fs::read(server.root().join(PIER)).unwrap())
    );
    assert!(
        plan.edits[0]
            .removals
            .iter()
            .all(|removal| matches!(removal.taken, Taken::Levels(1 | 2)))
    );
}

#[test]
fn what_cannot_be_made_lighter_is_left_with_its_reason() {
    let server = maps();
    server.resource("[maps]/other", "");
    server.write(
        "resources/[maps]/other/stream/small.ytd",
        sample_ytd(&[("tile", 32, 32)]),
    );
    server.write("resources/[maps]/other/stream/dock.ydr", b"not a dictionary");
    server.write("resources/[maps]/other/stream/broken.ytd", b"not a dictionary");
    server.cfg("ensure [maps]\n");

    let plan = plan(
        &server,
        &[
            asked("other", "small.ytd"),
            asked("other", "dock.ydr"),
            asked("other", "broken.ytd"),
            asked("gone", "pier.ytd"),
            asked("maps", "PIER.ytd"),
        ],
        1024,
    );

    let left: Vec<Option<&TextureLeft>> = plan.report.files.iter().map(|file| file.left.as_ref()).collect();
    assert_eq!(left[0], Some(&TextureLeft::Small));
    assert_eq!(left[1], Some(&TextureLeft::NotYtd));
    assert!(matches!(left[2], Some(TextureLeft::Unreadable { .. })));
    assert_eq!(left[3], Some(&TextureLeft::NotFound));
    assert_eq!(left[4], Some(&TextureLeft::NotFound));
    assert_eq!(plan.edits, []);
}

#[test]
fn a_plan_is_written_through_the_journal_and_undone_to_the_very_original() {
    let server = maps();
    let original = fs::read(server.root().join(PIER)).unwrap();
    let mut fixes = Fixes::new();

    let report = fixes.apply(
        &server,
        &plan(&server, &[asked("maps", "pier.ytd")], 128).edits,
        1,
    );

    assert!(matches!(outcomes(&report)[..], [(PIER, Outcome::Written { .. })]));
    assert_eq!(
        sides(&server.root().join(PIER)),
        [
            side("floor", 128, 32),
            side("sign", 64, 64),
            side("wall", 128, 128)
        ]
    );
    assert_eq!(fixes.backup_names().len(), 2, "the original and its sidecar");

    let undone = fixes.undo(&server, &Selection::Paths(vec![PIER.to_owned()]), 2);

    assert!(matches!(
        outcomes(&undone)[..],
        [(
            PIER,
            Outcome::Closed {
                reason: CloseReason::Undone
            }
        )]
    ));
    assert_eq!(fs::read(server.root().join(PIER)).unwrap(), original);
    assert_eq!(fixes.journal.open_paths(), Vec::<String>::new());
}

#[test]
fn a_second_pass_adds_to_the_first_and_an_undo_of_it_alone_goes_back_to_the_first() {
    let server = maps();
    let mut fixes = Fixes::new();
    fixes.apply(
        &server,
        &plan(&server, &[asked("maps", "pier.ytd")], 256).edits,
        1,
    );
    assert_eq!(
        sides(&server.root().join(PIER)),
        [
            side("floor", 256, 64),
            side("sign", 64, 64),
            side("wall", 256, 256)
        ]
    );
    let first = fs::read(server.root().join(PIER)).unwrap();

    let second = plan(&server, &[asked("maps", "pier.ytd")], 64);
    fixes.apply(&server, &second.edits, 2);

    assert_eq!(
        sides(&server.root().join(PIER)),
        [side("floor", 64, 16), side("sign", 64, 64), side("wall", 64, 64)]
    );
    let record = fixes.journal.record(PIER).unwrap();
    assert_eq!(
        record
            .removals
            .iter()
            .filter(|recorded| recorded.run == 2)
            .count(),
        2
    );

    fixes.undo(&server, &Selection::Run(2), 3);

    assert_eq!(
        sides(&server.root().join(PIER)),
        [
            side("floor", 256, 64),
            side("sign", 64, 64),
            side("wall", 256, 256)
        ]
    );
    assert_eq!(fs::read(server.root().join(PIER)).unwrap(), first);
}

#[test]
fn a_dictionary_changed_since_its_plan_is_left_as_it_is() {
    let server = maps();
    let mut fixes = Fixes::new();
    let plan = plan(&server, &[asked("maps", "pier.ytd")], 128);
    server.write(PIER, sample_ytd(&[("wall", 256, 256)]));

    let report = fixes.apply(&server, &plan.edits, 1);

    assert!(matches!(
        outcomes(&report)[..],
        [(PIER, Outcome::Skipped { why: Skip::Changed })]
    ));
    assert_eq!(sides(&server.root().join(PIER)), [side("wall", 256, 256)]);
}

/// Real dictionaries, copied into a server of their own: each with a texture over 1024 pixels is
/// written smaller, still a dictionary of the same textures, and undone to its very bytes.
#[test]
fn real_dictionaries_are_made_lighter_and_undone() {
    let Ok(corpus) = std::env::var("OBSERVER_TEXTURE_CORPUS") else {
        return;
    };
    let server = Server::new();
    server.resource("corpus", "");
    server.cfg("ensure corpus\n");
    let mut asked_files = Vec::new();
    let mut originals = Vec::new();
    for entry in fs::read_dir(&corpus).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".ytd") {
            continue;
        }
        let bytes = fs::read(entry.path()).unwrap();
        let path = format!("resources/corpus/stream/{name}");
        server.write(&path, &bytes);
        asked_files.push(asked("corpus", &name));
        originals.push((path, bytes));
    }
    assert!(!originals.is_empty(), "no .ytd in {corpus}");
    let plan = plan(&server, &asked_files, 1024);
    let mut fixes = Fixes::new();

    let report = fixes.apply(&server, &plan.edits, 1);

    let written = report
        .files
        .iter()
        .filter(|file| matches!(file.outcome, Outcome::Written { .. }))
        .count();
    assert_eq!(written, plan.edits.len(), "{:#?}", report.files);
    for file in &plan.report.files {
        let before = originals
            .iter()
            .find(|(path, _)| Some(path) == file.path.as_ref())
            .unwrap();
        let after = fs::read(server.root().join(&before.0)).unwrap();
        let textures = weigh_ytd(&after).unwrap();
        let (memory_before, memory_after) = (memory(&before.1).unwrap(), memory(&after).unwrap());
        eprintln!(
            "{}: file {} → {} bytes; memory {:?} → {:?} (planned {} → {}), {:?}",
            file.file,
            before.1.len(),
            after.len(),
            memory_before,
            memory_after,
            file.memory,
            file.planned_memory,
            file.left
        );
        if file.left.is_none() {
            assert_eq!(memory_after.0 + memory_after.1, file.planned_memory);
            assert!(file.planned_memory < file.memory);
            assert!(
                textures
                    .iter()
                    .all(|texture| texture.width.max(texture.height) <= 1024 || !texture.reducible)
            );
        } else {
            assert_eq!(after, before.1);
        }
    }

    fixes.undo(&server, &Selection::All, 2);

    for (path, bytes) in &originals {
        assert_eq!(&fs::read(server.root().join(path)).unwrap(), bytes, "{path}");
    }
}
