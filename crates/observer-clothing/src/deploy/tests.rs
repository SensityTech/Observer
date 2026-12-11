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
    let prepared = prepare(&places, build.path(), &next, Some(&deployed), None, &cancel).expect("prepared");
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

/// The build's file written in place, as a hard link to it would show and a copy would not.
fn written_in_place(build: &Path) {
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(build.join("stream/a.ydd"))
        .expect("opened");
    file.write_all(b" changed").expect("written");
}

#[test]
fn a_prepared_file_is_the_resource_s_own_copy_never_the_build_s() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    fs::create_dir_all(build.path().join("stream")).expect("made");
    fs::write(build.path().join("stream/a.ydd"), "a").expect("written");
    let cancel = AtomicBool::new(false);
    let next = manifest(&[("stream/a.ydd", "da")]);

    let prepared = prepare(&places, build.path(), &next, None, None, &cancel).expect("prepared");

    assert_eq!(prepared, Prepared { linked: 0, copied: 1 });
    written_in_place(build.path());
    assert_eq!(
        fs::read_to_string(places.prepared.join("stream/a.ydd")).expect("read"),
        "a"
    );
}

#[test]
fn a_file_that_is_the_build_s_own_is_copied_again_from_the_resource_and_from_the_prepared_folder() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    fs::create_dir_all(build.path().join("stream")).expect("made");
    fs::write(build.path().join("stream/a.ydd"), "a").expect("written");
    // As deployments before copies were made left them: the build's own file in both places.
    for folder in [&places.resource, &places.prepared] {
        fs::create_dir_all(folder.join("stream")).expect("made");
        fs::hard_link(build.path().join("stream/a.ydd"), folder.join("stream/a.ydd")).expect("linked");
    }
    let next = manifest(&[("stream/a.ydd", "da")]);
    let cancel = AtomicBool::new(false);

    let the_build_s = || {
        let tree = open(&places).expect("opened");
        let stream = places.relative(&places.prepared.join("stream")).expect("below");
        let folder = tree.open_folder(&stream).expect("opened");
        tree.same_file(&folder, "a.ydd", &build.path().join("stream/a.ydd"))
            .expect("compared")
    };

    let from_resource = prepare(&places, build.path(), &next, Some(&next), None, &cancel).expect("prepared");
    assert_eq!(from_resource, Prepared { linked: 0, copied: 1 });
    assert!(!the_build_s());
    fs::remove_file(places.prepared.join("stream/a.ydd")).expect("removed");
    fs::hard_link(
        build.path().join("stream/a.ydd"),
        places.prepared.join("stream/a.ydd"),
    )
    .expect("linked");
    let over_held =
        prepare(&places, build.path(), &next, Some(&next), Some(&next), &cancel).expect("prepared");
    assert_eq!(over_held, Prepared { linked: 0, copied: 1 });
    assert!(!the_build_s());
    assert_eq!(
        fs::read_to_string(places.prepared.join("stream/a.ydd")).expect("read"),
        "a"
    );
}

#[test]
fn a_file_the_prepared_folder_lost_is_taken_again() {
    let server = tempfile::tempdir().expect("a folder");
    let build = tempfile::tempdir().expect("a folder");
    let places = Places::new(server.path(), "[clothes]", "pack", "p1");
    fs::create_dir_all(build.path().join("stream")).expect("made");
    fs::write(build.path().join("stream/a.ydd"), "a").expect("written");
    let next = manifest(&[("stream/a.ydd", "da")]);
    let cancel = AtomicBool::new(false);
    prepare(&places, build.path(), &next, None, None, &cancel).expect("prepared");
    fs::remove_file(places.prepared.join("stream/a.ydd")).expect("removed");

    let again = prepare(&places, build.path(), &next, None, Some(&next), &cancel).expect("prepared");

    assert_eq!(again, Prepared { linked: 0, copied: 1 });
    assert!(places.prepared.join("stream/a.ydd").is_file());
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
    let _ = prepare(places, build, &next, Some(&deployed), None, &cancel);
    let _ = prepare(places, build, &next, Some(&deployed), Some(&next), &cancel);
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

/// A pack of `files` files and about `bytes` bytes, each file of the build a hard link to one of a
/// store's, as a build lays them out: two genders, a dozen slots each.
struct LargePack {
    _dir: tempfile::TempDir,
    store: PathBuf,
    build: PathBuf,
    server: PathBuf,
    manifest: Manifest,
    bytes: u64,
}

impl LargePack {
    fn new(files: usize, bytes: u64) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let (store, build, server) = (
            dir.path().join("store"),
            dir.path().join("build"),
            dir.path().join("server"),
        );
        fs::create_dir_all(&store).expect("made");
        fs::create_dir_all(&server).expect("made");
        let mean = bytes / u64::try_from(files).expect("a count");
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut noise = vec![0_u8; 4 << 20];
        for byte in &mut noise {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *byte = seed.to_le_bytes()[0];
        }
        let mut manifest = Manifest::default();
        let mut total = 0;
        for index in 0..files {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let size = mean / 20 + seed % (mean * 19 / 10);
            let gender = if index % 2 == 0 { "m" } else { "f" };
            let relative = format!(
                "stream/mp_{gender}_freemode_01_mp_{gender}_pack/slot_{:02}/pack^jbib_{index:05}_u.ydd",
                index % 12
            );
            let digest = format!("{index:064x}");
            let blob = store.join(&digest);
            let mut file = fs::File::create(&blob).expect("created");
            let mut left = usize::try_from(size).expect("a size");
            file.write_all(&index.to_le_bytes()).expect("written");
            while left > 0 {
                let chunk = left.min(noise.len());
                let at = (index * 4099) % (noise.len() - chunk + 1);
                file.write_all(&noise[at..at + chunk]).expect("written");
                left -= chunk;
            }
            drop(file);
            let size = fs::metadata(&blob).expect("written").len();
            let to = build.join(&relative);
            fs::create_dir_all(to.parent().expect("a folder")).expect("made");
            fs::hard_link(&blob, &to).expect("linked");
            manifest.files.insert(relative, (digest, size));
            total += size;
        }
        Self {
            _dir: dir,
            store,
            build,
            server,
            manifest,
            bytes: total,
        }
    }

    /// The manifest after one file of the build changed.
    fn one_changed(&self) -> Manifest {
        let mut next = self.manifest.clone();
        let (relative, entry) = next.files.iter_mut().next().expect("a file");
        let blob = self.store.join("changed");
        fs::write(&blob, "changed").expect("written");
        let to = self.build.join(relative);
        fs::remove_file(&to).expect("removed");
        fs::hard_link(&blob, &to).expect("linked");
        *entry = (format!("{:064x}", u64::MAX), 7);
        next
    }
}

fn size_from(variable: &str, default: u64) -> u64 {
    std::env::var(variable)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// What a first deployment, the deployment of one change and a second change prepared over the
/// first cost on a large pack, against a plain copy of its files: 39,352 files and 12 GiB by
/// default, as large as a big server's, or `OBSERVER_DEPLOY_FILES` and `OBSERVER_DEPLOY_BYTES`.
#[test]
#[ignore = "writes a large pack three times: minutes, and three times its size on the disk"]
fn a_large_pack_is_prepared_in_measured_time() {
    let files = usize::try_from(size_from("OBSERVER_DEPLOY_FILES", 39_352)).expect("a count");
    let bytes = size_from("OBSERVER_DEPLOY_BYTES", 12 << 30);
    let pack = LargePack::new(files, bytes);
    let places = Places::new(&pack.server, "[clothes]", "pack", "p1");
    let cancel = AtomicBool::new(false);
    let timed = |deployed: Option<&Manifest>, held: Option<&Manifest>, manifest: &Manifest| {
        let started = std::time::Instant::now();
        let prepared = prepare(&places, &pack.build, manifest, deployed, held, &cancel).expect("prepared");
        (started.elapsed(), prepared)
    };
    let (first, first_prepared) = timed(None, None, &pack.manifest);
    swap(&places).expect("swapped");
    let next = pack.one_changed();
    let (change, change_prepared) = timed(Some(&pack.manifest), None, &next);
    let (again, again_prepared) = timed(Some(&pack.manifest), Some(&next), &next);

    let plain = pack.server.join("plain");
    let started = std::time::Instant::now();
    for relative in pack.manifest.files.keys() {
        let to = plain.join(relative);
        fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        fs::copy(pack.build.join(relative), &to).expect("copied");
    }
    let copied = started.elapsed();
    #[expect(clippy::cast_precision_loss, reason = "a size to read")]
    let gib = pack.bytes as f64 / f64::from(1 << 30);
    eprintln!("{files} files, {gib:.2} GiB");
    eprintln!("first deployment: {first:.1?} {first_prepared:?}");
    eprintln!("one change: {change:.1?} {change_prepared:?}");
    eprintln!("prepared again over it: {again:.1?} {again_prepared:?}");
    eprintln!("plain fs::copy on one thread: {copied:.1?}");
}
