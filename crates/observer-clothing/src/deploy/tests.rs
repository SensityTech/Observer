use std::fs;
use std::io::Write as _;
use std::path::Path;

use super::*;

fn manifest(files: &[(&str, &str)]) -> Manifest {
    Manifest {
        files: files
            .iter()
            .map(|(path, digest)| ((*path).to_owned(), ((*digest).to_owned(), 1)))
            .collect(),
    }
}

#[cfg(windows)]
fn link_folder(link: &Path, target: &Path) {
    // A junction needs no administrator, unlike a symbolic link: what FXServer's account can plant.
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("mklink runs");
    assert!(status.success());
}

#[cfg(unix)]
fn link_folder(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).expect("linked");
}

#[test]
fn the_files_of_a_resource_at_a_path_too_long_for_fxserver_on_windows_are_counted() {
    let resource = Path::new(r"C:\servers\deep\server-data\resources\[clothes]\clothes");
    let mut manifest = Manifest::default();
    let short = "stream/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd".to_owned();
    let long = format!(
        "stream/{}/jbib/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd",
        "x".repeat(200)
    );
    let longer = format!(
        "stream/{}/jbib/mp_m_freemode_01_mp_m_clothes^jbib_diff_000_a_uni.ytd",
        "x".repeat(200)
    );
    for file in [&short, &long, &longer] {
        manifest.files.insert(file.clone(), (String::new(), 0));
    }

    let (count, longest) = too_long_paths(resource, &manifest);

    assert_eq!(count, 2);
    let joined = longer
        .split('/')
        .fold(resource.to_path_buf(), |path, part| path.join(part));
    assert_eq!(longest, joined.as_os_str().len());
    assert!(longest >= PATH_TOO_LONG);
    let only_short = Manifest {
        files: [(short, (String::new(), 0))].into(),
    };
    assert_eq!(too_long_paths(Path::new(r"C:\s"), &only_short), (0, 0));
}

#[test]
fn a_deployment_keeps_what_did_not_change_and_can_go_back() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    fs::create_dir_all(places.resource.join("stream")).expect("made");
    fs::write(places.resource.join("stream/a.ydd"), "old a").expect("written");
    fs::write(places.resource.join("fxmanifest.lua"), "old").expect("written");
    fs::create_dir_all(build.path().join("stream")).expect("made");
    fs::write(build.path().join("stream/a.ydd"), "old a").expect("written");
    fs::write(build.path().join("fxmanifest.lua"), "new").expect("written");

    let deployed = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m1")]);
    let next = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m2")]);
    let cancel = AtomicBool::new(false);
    let prepared = prepare(
        &places,
        build.path(),
        &next,
        Some(&deployed),
        None,
        FromBuild::Link,
        &cancel,
    )
    .expect("prepared");
    assert_eq!(prepared, Prepared { linked: 1, copied: 1 });

    // Prepared again over itself: what did not change stays, a file gone goes, a change comes.
    fs::write(build.path().join("fxmanifest.lua"), "newer").expect("written");
    fs::write(places.prepared.join("stream/gone.ydd"), "gone").expect("written");
    let held = manifest(&[
        ("stream/a.ydd", "da"),
        ("fxmanifest.lua", "m2"),
        ("stream/gone.ydd", "dg"),
    ]);
    let newer = manifest(&[("stream/a.ydd", "da"), ("fxmanifest.lua", "m3")]);
    let again = prepare(
        &places,
        build.path(),
        &newer,
        Some(&deployed),
        Some(&held),
        FromBuild::Link,
        &cancel,
    )
    .expect("prepared");
    assert_eq!(again, Prepared { linked: 0, copied: 1 }, "only the change");
    assert!(!places.prepared.join("stream/gone.ydd").exists());
    assert_eq!(
        fs::read_to_string(places.prepared.join("fxmanifest.lua")).expect("read"),
        "newer"
    );
    assert_eq!(
        fs::read_to_string(places.prepared.join("stream/a.ydd")).expect("read"),
        "old a"
    );
    assert!(is_prepared(&places));

    swap(&places).expect("swapped");
    assert!(!is_prepared(&places));
    assert!(kept(&places));
    assert_eq!(
        fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
        "newer"
    );
    assert_eq!(
        fs::read_to_string(places.previous.join("fxmanifest.lua")).expect("read"),
        "old"
    );

    roll_back(&places).expect("rolled back");
    assert_eq!(
        fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
        "old"
    );
    assert!(places.failed.join("fxmanifest.lua").is_file());
}

#[test]
fn a_swap_stopped_between_its_renames_keeps_the_resource_it_set_aside_to_go_back_to() {
    let server = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    fs::create_dir_all(&places.previous).expect("made");
    fs::write(places.previous.join("fxmanifest.lua"), "started").expect("written");
    fs::create_dir_all(&places.prepared).expect("made");
    fs::write(places.prepared.join("fxmanifest.lua"), "next").expect("written");

    swap(&places).expect("swapped");

    assert_eq!(
        fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
        "next"
    );
    roll_back(&places).expect("the resource FXServer last started is still kept");
    assert_eq!(
        fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
        "started"
    );
}

#[test]
fn copied_files_are_the_resource_s_own_and_linked_ones_share_the_build_s() {
    for (from_build, follows) in [(FromBuild::Copy, false), (FromBuild::Link, true)] {
        let server = tempfile::tempdir().expect("a folder");
        let build = tempfile::tempdir().expect("a folder");
        let places = Places::new(server.path(), "[clothes]", "pack", "p1");
        fs::create_dir_all(build.path().join("stream")).expect("made");
        fs::write(build.path().join("stream/a.ydd"), "a").expect("written");
        let cancel = AtomicBool::new(false);
        let next = manifest(&[("stream/a.ydd", "da")]);
        prepare(&places, build.path(), &next, None, None, from_build, &cancel).expect("prepared");

        // Written in place, so that a hard link shows the change and a copy does not.
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(build.path().join("stream/a.ydd"))
            .expect("opened");
        file.write_all(b" changed").expect("written");
        drop(file);
        let prepared = fs::read_to_string(places.prepared.join("stream/a.ydd")).expect("read");
        assert_eq!(prepared == "a changed", follows, "{from_build:?}");
    }
}

#[test]
fn the_record_of_a_prepared_build_is_written_read_and_removed_in_place() {
    let server = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    assert_eq!(read_record(&places), None);
    write_record(&places, b"{\"version\":1}").expect("written");
    write_record(&places, b"{\"version\":2}").expect("written again");
    assert_eq!(read_record(&places).as_deref(), Some(&b"{\"version\":2}"[..]));
    remove_record(&places).expect("removed");
    remove_record(&places).expect("removed when absent");
    assert_eq!(read_record(&places), None);
}

/// Something of the owner's outside the server folder, which a junction FXServer's account plants
/// tries to have moved, written or deleted.
struct Outside {
    _dir: tempfile::TempDir,
    folder: PathBuf,
}

impl Outside {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = dir.path().join("owner");
        fs::create_dir_all(folder.join("stream")).expect("made");
        fs::write(folder.join("fxmanifest.lua"), "the owner's").expect("written");
        fs::write(folder.join("stream/kept.ydd"), "kept").expect("written");
        Self { _dir: dir, folder }
    }

    /// Everything below the folder, with its content: what must not change.
    fn snapshot(&self) -> Vec<(String, String)> {
        fn walk(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
            for entry in fs::read_dir(folder).expect("listed").flatten() {
                let path = entry.path();
                let name = path.strip_prefix(root).expect("below").display().to_string();
                if path.is_dir() {
                    found.push((name, String::new()));
                    walk(&path, root, found);
                } else {
                    found.push((name, fs::read_to_string(&path).unwrap_or_default()));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.folder, &self.folder, &mut found);
        found.sort();
        found
    }
}

/// A project with its resource deployed, its next build prepared and a resource kept from before,
/// so that every step has something to move.
fn deployed_project(server: &Path, build: &Path) -> Places {
    let places = Places::new(server, "[clothes]", "pack", "p1");
    for (folder, text) in [
        (&places.resource, "deployed"),
        (&places.prepared, "prepared"),
        (&places.previous, "previous"),
    ] {
        fs::create_dir_all(folder.join("stream")).expect("made");
        fs::write(folder.join("fxmanifest.lua"), text).expect("written");
        fs::write(folder.join("stream/a.ydd"), text).expect("written");
    }
    fs::create_dir_all(build.join("stream")).expect("made");
    fs::write(build.join("fxmanifest.lua"), "built").expect("written");
    fs::write(build.join("stream/a.ydd"), "built").expect("written");
    places
}

/// Every step of a deployment, each allowed to fail but never to reach outside the server folder.
fn every_step(places: &Places, build: &Path) {
    let cancel = AtomicBool::new(false);
    let next = manifest(&[("fxmanifest.lua", "m2"), ("stream/a.ydd", "d2")]);
    let deployed = manifest(&[("fxmanifest.lua", "m1"), ("stream/a.ydd", "d2")]);
    for from_build in [FromBuild::Link, FromBuild::Copy] {
        let _ = prepare(places, build, &next, Some(&deployed), None, from_build, &cancel);
        let _ = prepare(
            places,
            build,
            &next,
            Some(&deployed),
            Some(&next),
            from_build,
            &cancel,
        );
    }
    let _ = write_record(places, b"{}");
    let _ = read_record(places);
    let _ = remove_record(places);
    let _ = swap(places);
    let _ = roll_back(places);
    let _ = swap(places);
    let _ = is_prepared(places);
    let _ = kept(places);
    let _ = occupied(places);
    let _ = landed(places, &next);
}

/// One place of a project in the server folder.
type Place = fn(&Places) -> PathBuf;

#[test]
fn a_junction_planted_anywhere_moves_writes_and_deletes_nothing_outside_the_server_folder() {
    // Each place FXServer's account can write, turned into a junction to the owner's folder.
    let planted: [(&str, Place); 9] = [
        ("the resource's category", |places| {
            places.resource.parent().expect("a category").to_path_buf()
        }),
        ("the resource", |places| places.resource.clone()),
        ("a folder of the resource", |places| {
            places.resource.join("stream")
        }),
        ("the project's work folder", |places| {
            places.prepared.parent().expect("a work folder").to_path_buf()
        }),
        ("Observer's folder", |places| places.server.join(".observer")),
        ("the prepared resource", |places| places.prepared.clone()),
        ("a folder of the prepared resource", |places| {
            places.prepared.join("stream")
        }),
        ("the resource kept from before", |places| places.previous.clone()),
        ("a folder of the resource kept from before", |places| {
            places.previous.join("stream")
        }),
    ];
    for (what, place) in planted {
        let server = tempfile::tempdir().expect("a folder");
        let build = tempfile::tempdir().expect("a folder");
        let outside = Outside::new();
        let before = outside.snapshot();
        let places = deployed_project(server.path(), build.path());
        let at = place(&places);
        fs::remove_dir_all(&at).expect("the place cleared");
        link_folder(&at, &outside.folder);

        every_step(&places, build.path());

        assert_eq!(outside.snapshot(), before, "a junction at {what} reached outside");
    }
}

#[test]
fn a_junction_where_a_failed_resource_is_set_aside_is_neither_followed_nor_deleted() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let outside = Outside::new();
    let before = outside.snapshot();
    let places = deployed_project(server.path(), build.path());
    link_folder(&places.failed, &outside.folder);

    let refused = roll_back(&places);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(outside.snapshot(), before);
    assert_eq!(
        fs::read_to_string(places.resource.join("fxmanifest.lua")).expect("read"),
        "deployed",
        "the resource stays where it was"
    );
}

/// What preparing through the confined tree costs against plain hard links, on the same files in the
/// same run: twenty thousand files in two folders.
#[test]
#[ignore = "writes twenty thousand files: seconds"]
fn preparing_through_the_tree_costs_about_what_plain_links_do() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    let mut files = Vec::new();
    for gender in ["male", "female"] {
        fs::create_dir_all(build.path().join("stream").join(gender)).expect("made");
        for index in 0..10_000 {
            let relative = format!("stream/{gender}/jbib_{index:05}_u.ydd");
            fs::write(build.path().join(&relative), index.to_string()).expect("written");
            files.push(relative);
        }
    }
    let next = Manifest {
        files: files
            .iter()
            .map(|relative| (relative.clone(), (relative.clone(), 1)))
            .collect(),
    };
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    prepare(&places, build.path(), &next, None, None, FromBuild::Link, &cancel).expect("prepared");
    let confined = started.elapsed();

    let plain = server.path().join("plain");
    let started = std::time::Instant::now();
    for relative in &files {
        let to = plain.join(relative);
        fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        fs::hard_link(build.path().join(relative), &to).expect("linked");
    }
    let linked = started.elapsed();
    eprintln!("20 000 files prepared in {confined:.1?} through the tree, linked in {linked:.1?} plainly");
}
