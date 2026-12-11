//! The clothing service end to end, over a real database, a project store and a server folder in a
//! temporary directory: an import, edits over a revision, Undo and Redo, the trash, a build, its
//! deployment before a start, and the way back when FXServer does not start it.

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use observer_clothing::build::Manifest;
use observer_domain::clothing::{
    AssetFacts, ClothingProjectDelta, ClothingState, DeployOutcome, Edit, EditBatch, ImportApply, Issue,
    NewProject, ProjectOptions,
};
use observer_domain::edition::Edition;
use observer_domain::launch::{LaunchSettings, OneSync, StoredLaunch};
use observer_domain::permissions::Permissions;
use observer_domain::resources::{ResourceOrigin, ResourceRow, ResourceState, ResourcesStage, ResourcesView};
use observer_store::launch;
use observer_store::scratch::Scratch;

use super::*;
use crate::Client;

struct Lab {
    dir: Scratch,
    clothing: Clothing,
    hook: ClothingHook,
}

fn owner() -> Caller {
    Caller {
        session_id: 1,
        user_id: 1,
        username: "ada".to_owned(),
        is_owner: true,
        permissions: Permissions::NONE,
        must_change_password: false,
        discord: false,
        two_factor: false,
        must_set_up_two_factor: false,
        reauthenticated_at: None,
        client: Client {
            ip: IpAddr::from([127, 0, 0, 1]),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    }
}

impl Lab {
    async fn new() -> Self {
        Self::with_server(&["server-data"]).await
    }

    /// A lab whose server folder lies at `parts` under its folder.
    async fn with_server(parts: &[&str]) -> Self {
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-12-06T09:00:00Z".parse().unwrap());
        let folder = parts
            .iter()
            .fold(dir.path().to_path_buf(), |path, part| path.join(part));
        fs::create_dir_all(folder.join("resources")).unwrap();
        let stored = StoredLaunch {
            settings: LaunchSettings {
                edition: Edition::FivemLegacy,
                data_path: folder.to_string_lossy().into_owned(),
                cfg_file: "server.cfg".to_owned(),
                onesync: OneSync::On,
                auto_start: false,
                txadmin_events: false,
                extra_arguments: Vec::new(),
                hang_detection: true,
                hang_timeout_seconds: 360,
                stop_hold_seconds: 60,
            },
            version: 1,
            legacy_build_path: None,
        };
        let now = clock.now();
        db.write(move |tx| launch::save(tx, Servers::DEFAULT, &stored, now))
            .await
            .unwrap();
        let clothing = Clothing::new(ClothingSetup {
            server: "default".to_owned(),
            db: db.clone(),
            clock: clock.clone(),
            data_dir: dir.path().join("data"),
            servers: Servers::new(db, clock),
            own_paths: OwnPaths::of(vec![dir.path().join("data")]),
        })
        .unwrap();
        let hook = ClothingHook::default();
        hook.bind(clothing.clone());
        Self { dir, clothing, hook }
    }

    fn server(&self) -> PathBuf {
        self.dir.path().join("server-data")
    }

    /// The clothing service as Observer's next start makes it, over the same data and server
    /// folders: nothing of its builds is known but what the data folder holds.
    async fn restarted(&self) -> Clothing {
        let db = self.dir.database().await;
        let clock = Clock::manual("2026-12-06T10:00:00Z".parse().unwrap());
        Clothing::new(ClothingSetup {
            server: "default".to_owned(),
            db: db.clone(),
            clock: clock.clone(),
            data_dir: self.dir.path().join("data"),
            servers: Servers::new(db, clock),
            own_paths: OwnPaths::of(vec![self.dir.path().join("data")]),
        })
        .unwrap()
    }

    fn resource(&self) -> PathBuf {
        self.server().join("resources/[clothes]/clothes")
    }

    /// A project fed with one male top, its two textures and its first-person model.
    async fn project_with_a_top(&self) -> String {
        let caller = owner();
        let view = self
            .clothing
            .create(
                &caller,
                NewProject {
                    resource: "clothes".to_owned(),
                    category: "[clothes]".to_owned(),
                    target: observer_domain::clothing::ClothingTarget::default(),
                },
            )
            .await
            .unwrap();
        let id = view.project.id;
        let upload = self.clothing.new_upload(&caller).await.unwrap().id;
        for (path, bytes) in [
            ("male/jbib_000_u.ydd", &b"model"[..]),
            ("male/jbib_000_u_1.ydd", &b"first person"[..]),
            ("male/jbib_diff_000_a_uni.ytd", &b"texture a"[..]),
            ("male/jbib_diff_000_b_uni.ytd", &b"texture b"[..]),
            ("male/readme.txt", &b"notes"[..]),
        ] {
            self.clothing
                .upload_file(&upload, path, bytes.to_vec())
                .await
                .unwrap();
        }
        let analysis = self.clothing.analyse_import(&id, &upload).await.unwrap();
        assert_eq!((analysis.garments, analysis.textures, analysis.others), (1, 2, 1));
        let view = self
            .clothing
            .apply_import(&caller, &id, &upload, ImportApply::default())
            .await
            .unwrap();
        assert_eq!(view.project.items.len(), 1);
        assert_eq!(view.positions, [Some(0)]);
        id
    }

    async fn settle(&self, generation: u32, failed: bool) {
        let row = ResourceRow {
            name: "clothes".to_owned(),
            folder: "[clothes]".to_owned(),
            origin: ResourceOrigin::Server,
            version: None,
            state: if failed {
                ResourceState::Stopped
            } else {
                ResourceState::Started
            },
            failed_at: failed.then(|| "2026-12-06T09:01:00Z".parse().unwrap()),
            warnings: None,
            dependants: Vec::new(),
            controllable: true,
            last: None,
            asked: None,
        };
        let view = ResourcesView {
            stage: ResourcesStage::Listed,
            generation,
            resources: vec![row],
            truncated: false,
            rescan: None,
            rescanning: false,
        };
        self.clothing.settle(&view).await.unwrap();
    }
}

#[tokio::test]
async fn every_change_is_a_version_that_undo_and_redo_move_between() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let item = head.project.items[0].id.clone();

    let rename = EditBatch {
        base_revision: head.revision,
        edits: vec![Edit::RenameItem {
            id: item.clone(),
            label: "Hoodie".to_owned(),
        }],
    };
    let renamed = lab.clothing.edit(&caller, &id, rename.clone()).await.unwrap();
    assert_eq!(renamed.project.items[0].label, "Hoodie");
    assert_eq!(renamed.revision, head.revision + 1);

    let stale = lab.clothing.edit(&caller, &id, rename).await.unwrap_err();
    assert_eq!(
        stale.code(),
        Some(ErrorCode::ClothingRevisionMoved),
        "an edit over an old head is refused"
    );

    let behind = lab
        .clothing
        .undo(&caller, &id, Some(head.revision))
        .await
        .unwrap_err();
    assert_eq!(
        behind.code(),
        Some(ErrorCode::ClothingRevisionMoved),
        "an Undo of a head someone else moved since is refused"
    );
    let undone = lab
        .clothing
        .undo(&caller, &id, Some(renamed.revision))
        .await
        .unwrap();
    assert_eq!(undone.project.items[0].label, "jbib_000");
    assert!(undone.history.redo.is_some());
    let redone = lab.clothing.redo(&caller, &id, None).await.unwrap();
    assert_eq!(redone.project.items[0].label, "Hoodie");
}

#[tokio::test]
async fn a_model_imported_again_is_left_out_and_the_card_draws_its_first_texture() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let first_texture = head.project.items[0].textures[0].asset.clone().unwrap();

    let overview = lab.clothing.overview().await.unwrap();
    assert_eq!(overview.projects[0].thumbnails, [first_texture]);

    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    for (path, bytes) in [
        ("male/jbib_000_u.ydd", &b"model"[..]),
        ("male/jbib_diff_000_a_uni.ytd", &b"texture a"[..]),
        ("male/jbib_001_u.ydd", &b"model"[..]),
        ("male/jbib_diff_001_a_uni.ytd", &b"texture a"[..]),
    ] {
        lab.clothing
            .upload_file(&upload, path, bytes.to_vec())
            .await
            .unwrap();
    }
    let analysis = lab.clothing.analyse_import(&id, &upload).await.unwrap();
    assert_eq!((analysis.garments, analysis.duplicates), (0, 2));
    let refused = lab
        .clothing
        .apply_import(&caller, &id, &upload, ImportApply::default())
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingEditRefused));
    assert_eq!(lab.clothing.view(&id).await.unwrap().project.items.len(), 1);
}

#[tokio::test]
async fn a_deleted_garment_leaves_a_dummy_and_waits_in_the_trash() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let item = head.project.items[0].id.clone();
    let removed = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::RemoveItems {
                    ids: vec![item.clone()],
                }],
            },
        )
        .await
        .unwrap();
    assert!(removed.project.items[0].is_dummy(), "its place stays held");
    let trash = lab.clothing.trash(&id).await.unwrap();
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].item.id, item);
    let back = lab
        .clothing
        .restore_from_trash(&caller, &id, vec![item.clone()])
        .await
        .unwrap();
    assert!(back.project.items.iter().any(|garment| garment.id == item));
    assert_eq!(lab.clothing.trash(&id).await.unwrap().len(), 0);
}

/// FXServer as an account of its own may change the server folder, where Observer runs as the
/// system: a junction it plants is never followed.
#[tokio::test]
async fn a_deployment_follows_no_junction_planted_in_its_work_folder() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();

    let lines = lab.hook.before_spawn(&lab.server(), 1).await;

    assert!(
        lines.iter().any(|line| line.contains("put in place")),
        "{lines:?}"
    );
    let top = lab.clothing.view(&id).await.unwrap().project.items[0].clone();
    let digest = top.asset.clone().unwrap();
    let blob = lab.clothing.inner.store.read_blob(&digest).unwrap();
    let mut streamed = Vec::new();
    files_under(&lab.resource().join("stream"), &lab.resource(), &mut streamed);
    let model = streamed
        .iter()
        .find(|path| fs::read(lab.resource().join(path.as_str())).unwrap() == blob)
        .expect("the model is deployed")
        .clone();
    let refused = lab.clothing.roll_back(&owner(), &id).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingNothingToRollBack));

    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("owner.txt"), "the owner's").unwrap();
    fs::remove_dir_all(lab.server().join(".observer")).unwrap();
    junction(&lab.server().join(".observer"), outside.path());
    let head = lab.clothing.view(&id).await.unwrap();
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::RenameItem {
                    id: top.id.clone(),
                    label: "Renamed".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 2).await;

    let mut left = Vec::new();
    files_under(outside.path(), outside.path(), &mut left);
    assert_eq!(left, ["owner.txt"], "nothing went through the junction");
    assert!(lab.resource().join(&model).is_file(), "the resource stays");
}

/// Each file of the folder written as bytes, not linked from the store, with when it was written.
fn written_files(folder: &Path) -> Vec<(String, std::time::SystemTime)> {
    let mut names = Vec::new();
    files_under(folder, folder, &mut names);
    let mut written: Vec<_> = names
        .into_iter()
        .filter(|name| !name.starts_with("stream/"))
        .map(|name| {
            let modified = fs::metadata(folder.join(&name)).unwrap().modified().unwrap();
            (name, modified)
        })
        .collect();
    written.sort();
    written
}

#[tokio::test]
async fn a_restart_writes_nothing_of_a_build_that_did_not_change_and_prepares_nothing_deployed() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let view = lab.clothing.view(&id).await.unwrap();
    let folder = files::build_folder(&lab.clothing.inner.store, &id, view.revision).unwrap();
    let before = written_files(&folder);
    assert!(
        before.iter().any(|(name, _)| name == "fxmanifest.lua"),
        "{before:?}"
    );
    let places = files::places(&lab.server(), &view.project);
    assert!(!places.prepared.exists(), "the swap took the prepared folder");

    lab.restarted().await.build(&id).await.unwrap();

    assert_eq!(written_files(&folder), before, "no file written again");
    assert!(
        !places.prepared.exists(),
        "nothing prepared for the version the server holds"
    );
}

/// A junction at `link` to `target`, which FXServer's account can plant without any privilege.
fn junction(link: &Path, target: &Path) {
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[tokio::test]
async fn a_deployment_leaves_a_resource_the_project_did_not_put_in_place_alone() {
    let lab = Lab::new().await;
    fs::create_dir_all(lab.resource()).unwrap();
    fs::write(lab.resource().join("fxmanifest.lua"), "-- the server's own").unwrap();
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();

    let lines = lab.hook.before_spawn(&lab.server(), 1).await;

    assert!(lines[0].contains("not put in place"), "{lines:?}");
    assert_eq!(
        fs::read_to_string(lab.resource().join("fxmanifest.lua")).unwrap(),
        "-- the server's own"
    );
}

#[tokio::test]
async fn a_project_whose_category_leaves_resources_is_never_put_in_place() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let (_, mut project) = store.head(&id).unwrap();
    project.category = "../..".to_owned();
    store
        .commit(
            &project,
            lab.clothing.inner.clock.now(),
            None,
            VersionCause::Created,
        )
        .unwrap();
    lab.clothing.build(&id).await.unwrap();

    let lines = lab.hook.before_spawn(&lab.server(), 1).await;

    assert!(lines[0].contains("not put in place"), "{lines:?}");
    assert!(!lab.dir.path().join("clothes").exists());
}

#[tokio::test]
async fn a_project_moved_onto_another_resource_does_not_replace_it() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let other = lab.server().join("resources/[core]/core_stuff");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("fxmanifest.lua"), "-- the server's own").unwrap();
    let head = lab.clothing.view(&id).await.unwrap();
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetDetails {
                    resource: "core_stuff".to_owned(),
                    category: "[core]".to_owned(),
                    target: head.project.target,
                    description: String::new(),
                }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();

    let lines = lab.hook.before_spawn(&lab.server(), 2).await;

    assert!(lines[0].contains("not put in place"), "{lines:?}");
    assert_eq!(
        fs::read_to_string(other.join("fxmanifest.lua")).unwrap(),
        "-- the server's own"
    );
}

#[tokio::test]
async fn a_build_goes_in_place_before_the_next_start_and_back_when_fxserver_did_not_start_it() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    let view = lab.clothing.view(&id).await.unwrap();
    assert!(
        matches!(view.state, ClothingState::Ready { .. }),
        "{:?}",
        view.state
    );
    assert!(
        !lab.resource().exists(),
        "nothing is written in resources/ before a start"
    );

    let lines = lab.hook.before_spawn(&lab.server(), 1).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let top = "stream/mp_m_freemode_01_mp_m_clothes/jbib/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd";
    assert_eq!(fs::read(lab.resource().join(top)).unwrap(), b"model");
    let manifest = fs::read_to_string(lab.resource().join("fxmanifest.lua")).unwrap();
    assert!(
        manifest.contains("shared_script 'observer_clothing.lua'"),
        "{manifest}"
    );
    lab.settle(1, false).await;
    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(deployments[0].outcome, DeployOutcome::Started);

    let head = lab.clothing.view(&id).await.unwrap();
    let options = ProjectOptions {
        skip_alternate_variations: true,
        ..head.project.options.clone()
    };
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetOptions { options }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    let second = lab.hook.before_spawn(&lab.server(), 2).await;
    assert_eq!(second.len(), 1, "{second:?}");
    lab.settle(2, true).await;
    let failed = lab.clothing.view(&id).await.unwrap();
    assert!(
        matches!(failed.state, ClothingState::InError { .. }),
        "{:?}",
        failed.state
    );

    let back = lab.hook.before_spawn(&lab.server(), 3).await;
    assert!(back[0].contains("went back"), "{back:?}");
    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(deployments[0].outcome, DeployOutcome::RolledBack);
    assert!(
        lab.resource().join(top).is_file(),
        "the resource FXServer started is back"
    );
}

#[tokio::test]
async fn a_further_collection_already_deployed_under_vestiums_name_keeps_it_in_one_version() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let head = lab.clothing.view(&id).await.unwrap();
    let pack = head.project.packs[0].id.clone();
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::UpdatePack {
                    id: pack,
                    name: "c_pack_01".to_owned(),
                    auto_split: true,
                }],
            },
        )
        .await
        .unwrap();
    let deployed = Manifest {
        files: [
            (
                "stream/mp_m_freemode_01_mp_m_c_pack_01.ymt".to_owned(),
                (String::new(), 0),
            ),
            (
                "stream/mp_m_freemode_01_mp_m_c_pack_012.ymt".to_owned(),
                (String::new(), 0),
            ),
        ]
        .into(),
    };
    let project = id.clone();
    let latest = lab
        .clothing
        .blocking(move |store| {
            files::save_deployed_manifest(store, &project, &deployed)?;
            let before = store.record(&project).map_err(store_error)?.latest;
            keep_built_suites(store, Timestamp::UNIX_EPOCH);
            keep_built_suites(store, Timestamp::UNIX_EPOCH);
            let after = store.record(&project).map_err(store_error)?.latest;
            Ok((before, after))
        })
        .await
        .unwrap();

    assert_eq!(latest.1, latest.0 + 1, "one version, however many starts");
    let kept = lab.clothing.view(&id).await.unwrap();
    assert_eq!(kept.project.packs[0].kept_suites, ["c_pack_012"]);
    assert_eq!(
        plan::suite_name("c_pack_01", 3, &kept.project.packs[0].kept_suites),
        "c_pack_01_3",
        "a suite made from now on takes the new form"
    );
}

#[cfg(windows)]
#[tokio::test]
async fn a_deployment_says_how_many_files_lie_at_a_path_too_long_for_fxserver_on_windows() {
    let short = Lab::new().await;
    let id = short.project_with_a_top().await;
    short.clothing.build(&id).await.unwrap();
    let lines = short.hook.before_spawn(&short.server(), 1).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!lines[0].contains("FXServer on Windows"), "{lines:?}");

    let deep_folder = ["d".repeat(120), "e".repeat(60), "server-data".to_owned()];
    let deep = Lab::with_server(&deep_folder.iter().map(String::as_str).collect::<Vec<_>>()).await;
    let id = deep.project_with_a_top().await;
    deep.clothing.build(&id).await.unwrap();
    let server = deep_folder
        .iter()
        .fold(deep.dir.path().to_path_buf(), |path, part| path.join(part));
    let lines = deep.hook.before_spawn(&server, 1).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("put in place; "), "{lines:?}");
    assert!(
        lines[0].contains("characters or more") && lines[0].contains("move the server to a shorter folder"),
        "{lines:?}"
    );
}

#[tokio::test]
async fn a_deployment_whose_start_ended_before_fxserver_listed_its_resources_is_judged_at_the_next_start() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    let placed = lab.hook.before_spawn(&lab.server(), 1).await;
    assert_eq!(placed.len(), 1, "{placed:?}");

    lab.hook.before_spawn(&lab.server(), 2).await;
    lab.settle(2, true).await;

    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(deployments.len(), 1, "{deployments:?}");
    assert_eq!(deployments[0].outcome, DeployOutcome::Failed);
}

#[tokio::test]
async fn a_roll_back_asked_is_its_own_state_and_happens_at_the_next_start() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    lab.settle(1, false).await;
    let head = lab.clothing.view(&id).await.unwrap();
    let options = ProjectOptions {
        skip_alternate_variations: true,
        ..head.project.options.clone()
    };
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetOptions { options }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 2).await;
    lab.settle(2, false).await;

    let asked = lab.clothing.roll_back(&caller, &id).await.unwrap();
    assert!(
        matches!(asked.state, ClothingState::RollingBack { .. }),
        "{:?}",
        asked.state
    );
    let back = lab.hook.before_spawn(&lab.server(), 3).await;
    assert!(back[0].contains("went back"), "{back:?}");
    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(deployments[0].outcome, DeployOutcome::RolledBack);
}

/// Version 1 put in place and started at the first start, then a change built and prepared.
async fn a_second_version_prepared(lab: &Lab, id: &str) -> u32 {
    lab.clothing.build(id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    lab.settle(1, false).await;
    let head = lab.clothing.view(id).await.unwrap();
    let options = ProjectOptions {
        skip_alternate_variations: true,
        ..head.project.options.clone()
    };
    let edited = lab
        .clothing
        .edit(
            &owner(),
            id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetOptions { options }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(id).await.unwrap();
    edited.revision
}

#[tokio::test]
async fn a_build_is_prepared_only_once_the_deployment_under_way_is_done() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let (record, project) = lab.clothing.head(&id).await.unwrap();
    let built = lab
        .clothing
        .inner
        .store
        .project_folder(&id)
        .unwrap()
        .join("builds")
        .join(format!("{:06}", record.head));
    let prepared = files::places(&lab.server(), &project).record();

    let deploying = lab.clothing.inner.writer.lock().await;
    let building = tokio::spawn({
        let clothing = lab.clothing.clone();
        let id = id.clone();
        async move { clothing.build(&id).await }
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(1);
    while !built.is_dir() {
        assert!(
            std::time::Instant::now() < deadline,
            "the build is written meanwhile"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    // What the build does after writing takes milliseconds alone, longer on a loaded machine.
    for _ in 0..50 {
        if prepared.exists() || building.is_finished() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    assert!(!prepared.exists(), "nothing is prepared while a deployment runs");
    drop(deploying);
    building.await.unwrap().unwrap();
    assert!(prepared.is_file());
}

#[tokio::test]
async fn a_build_under_way_when_observer_stops_ends_without_writing_its_folder() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let (record, _) = lab.clothing.head(&id).await.unwrap();

    lab.clothing.stop();
    let stopped = lab.clothing.build(&id).await;

    assert!(stopped.is_err(), "{stopped:?}");
    let builds = lab
        .clothing
        .inner
        .store
        .project_folder(&id)
        .unwrap()
        .join("builds");
    assert!(!builds.join(format!("{:06}", record.head)).exists());
}

#[tokio::test]
async fn a_swap_observer_stopped_after_before_writing_it_down_is_written_down_at_the_next_start() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let version = a_second_version_prepared(&lab, &id).await;
    let (_, project) = lab.clothing.head(&id).await.unwrap();
    observer_clothing::deploy::swap(&files::places(&lab.server(), &project)).unwrap();

    let lines = lab.hook.before_spawn(&lab.server(), 2).await;

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("put in place"), "{lines:?}");
    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(
        (deployments[0].version, deployments[0].outcome),
        (version, DeployOutcome::Placed)
    );
    lab.settle(2, true).await;
    let back = lab.hook.before_spawn(&lab.server(), 3).await;
    assert!(back[0].contains("went back"), "{back:?}");
}

#[tokio::test]
async fn a_format_that_does_not_render_is_refused_and_one_that_does_is_built() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let broken = observer_domain::clothing::OutputFormat {
        name: "shop".to_owned(),
        file: "shop.json".to_owned(),
        language: observer_domain::clothing::FormatLanguage::Json,
        template: "{\n  \"resource\": {{ resource \n}".to_owned(),
        enabled: true,
    };
    let refused = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetFormat {
                    format: broken.clone(),
                }],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingEditRefused));

    let preview = lab.clothing.preview_format(&id, broken.clone()).await.unwrap();
    assert!(!preview.valid);
    let shop = observer_domain::clothing::OutputFormat {
        template: "{\"resource\": \"{{ resource }}\", \"garments\": {{ genders | length }}}\n".to_owned(),
        ..broken
    };
    let preview = lab.clothing.preview_format(&id, shop.clone()).await.unwrap();
    assert_eq!(preview.output, "{\"resource\": \"clothes\", \"garments\": 1}\n");
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetFormat { format: shop }],
            },
        )
        .await
        .unwrap();
    assert_eq!(lab.clothing.formats(&id).await.unwrap().len(), 3);
    lab.clothing.build(&id).await.unwrap();
    let state = lab.clothing.view(&id).await.unwrap().state;
    let lines = lab.hook.before_spawn(&lab.server(), 1).await;
    assert_eq!(lines.len(), 1, "{state:?} {lines:?}");
    assert_eq!(
        fs::read_to_string(lab.resource().join("shop.json")).unwrap(),
        "{\"resource\": \"clothes\", \"garments\": 1}\n"
    );
    assert!(lab.resource().join("clothes_hidden_indexes.lua").is_file());
}

#[tokio::test]
async fn an_enhanced_project_streams_its_gen9_models_and_its_textures_converted() {
    let lab = Lab::new().await;
    let caller = owner();
    let view = lab
        .clothing
        .create(
            &caller,
            NewProject {
                resource: "clothes".to_owned(),
                category: "[clothes]".to_owned(),
                target: observer_domain::clothing::ClothingTarget::Both,
            },
        )
        .await
        .unwrap();
    let id = view.project.id;
    let legacy_model = b"model".to_vec();
    let legacy_texture = build::empty_texture_dictionary().unwrap();
    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&upload, "male/jbib_000_u.ydd", legacy_model)
        .await
        .unwrap();
    lab.clothing
        .upload_file(&upload, "male/jbib_diff_000_a_uni.ytd", legacy_texture.clone())
        .await
        .unwrap();
    let view = lab
        .clothing
        .apply_import(&caller, &id, &upload, ImportApply::default())
        .await
        .unwrap();
    let item = view.project.items[0].id.clone();
    let missing = view
        .findings
        .iter()
        .any(|finding| matches!(&finding.issue, Issue::EnhancedModelMissing { item_id } if *item_id == item));
    assert!(missing, "a Legacy model alone does not stream to Enhanced");

    let refused_upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&refused_upload, "jbib_000_u.ydd", build::stub_ydd().unwrap())
        .await
        .unwrap();
    let refused = lab
        .clothing
        .attach_enhanced(&caller, &id, &item, &refused_upload)
        .await
        .unwrap_err();
    assert_eq!(
        refused.code(),
        Some(ErrorCode::ClothingUploadRefused),
        "a Legacy file is no Gen9 one"
    );

    let gen9 = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&gen9, "jbib_000_u.ydd", build::stub_ydd_gen9().unwrap())
        .await
        .unwrap();
    let view = lab
        .clothing
        .attach_enhanced(&caller, &id, &item, &gen9)
        .await
        .unwrap();
    assert!(
        view.project.items[0]
            .enhanced
            .as_ref()
            .is_some_and(|files| files.asset.is_some())
    );
    assert!(
        !view
            .findings
            .iter()
            .any(|finding| matches!(finding.issue, Issue::EnhancedModelMissing { .. }))
    );

    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let folder = "mp_m_freemode_01_mp_m_clothes/jbib";
    let legacy = lab.resource().join(format!(
        "stream/{folder}/mp_m_freemode_01_mp_m_clothes^jbib_diff_000_a_uni.ytd"
    ));
    let enhanced = lab.resource().join(format!(
        "stream_enhanced/{folder}/mp_m_freemode_01_mp_m_clothes^jbib_diff_000_a_uni.ytd"
    ));
    assert_eq!(fs::read(&legacy).unwrap(), legacy_texture);
    assert_ne!(
        fs::read(&enhanced).unwrap(),
        legacy_texture,
        "the texture is laid out for Enhanced"
    );
    let model = lab.resource().join(format!(
        "stream_enhanced/{folder}/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd"
    ));
    assert_eq!(fs::read(model).unwrap(), build::stub_ydd_gen9().unwrap());
}

#[tokio::test]
async fn a_garment_takes_new_textures_after_its_own_and_one_in_place_of_another() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let item = lab.clothing.view(&id).await.unwrap().project.items[0].id.clone();

    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    for (path, bytes) in [
        ("jbib_diff_000_d_uni.ytd", &b"texture d"[..]),
        ("jbib_diff_000_c_uni.ytd", &b"texture c"[..]),
    ] {
        lab.clothing
            .upload_file(&upload, path, bytes.to_vec())
            .await
            .unwrap();
    }
    let view = lab
        .clothing
        .attach_textures(&caller, &id, &item, &upload, None)
        .await
        .unwrap();
    let letters: Vec<Option<String>> = view.project.items[0]
        .textures
        .iter()
        .map(|texture| texture.source_letter.clone())
        .collect();
    assert_eq!(
        letters,
        [Some("a"), Some("b"), Some("c"), Some("d")].map(|l| l.map(str::to_owned))
    );

    let first = view.project.items[0].textures[0].clone();
    let two = lab.clothing.new_upload(&caller).await.unwrap().id;
    for path in ["one_diff_000_a_uni.ytd", "two_diff_000_b_uni.ytd"] {
        lab.clothing
            .upload_file(&two, path, path.as_bytes().to_vec())
            .await
            .unwrap();
    }
    let refused = lab
        .clothing
        .attach_textures(&caller, &id, &item, &two, Some(first.id.clone()))
        .await
        .unwrap_err();
    assert_eq!(
        refused.code(),
        Some(ErrorCode::ClothingUploadRefused),
        "one texture is replaced by one file"
    );

    let one = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&one, "new.ytd", b"new texture".to_vec())
        .await
        .unwrap();
    let view = lab
        .clothing
        .attach_textures(&caller, &id, &item, &one, Some(first.id.clone()))
        .await
        .unwrap();
    let replaced = &view.project.items[0].textures[0];
    assert_eq!(replaced.id, first.id);
    assert_ne!(replaced.asset, first.asset);
    assert_eq!(view.project.items[0].textures.len(), 4);
    let bytes = lab
        .clothing
        .asset_file(&id, replaced.asset.as_deref().unwrap())
        .await
        .unwrap();
    assert_eq!(bytes, b"new texture");
}

#[tokio::test]
async fn a_compaction_previewed_then_made_drops_the_dummies_after_the_last_garment() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let pack_id = head.project.packs[0].id.clone();
    let padded = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::AddDummies {
                    pack_id,
                    gender: observer_domain::clothing::Gender::Male,
                    slot: observer_domain::clothing::Slot::Jbib,
                    count: 3,
                }],
            },
        )
        .await
        .unwrap();
    assert_eq!(padded.project.items.len(), 4);

    let options = observer_domain::clothing::CompactionOptions::default();
    let plan = lab
        .clothing
        .plan_packs(
            &id,
            observer_domain::clothing::PacksPlanRequest::Compact { options },
        )
        .await
        .unwrap();
    let observer_domain::clothing::PacksPlan::Compact { summary } = plan else {
        panic!("a compaction's plan");
    };
    assert_eq!(
        (
            summary.removed_dummies,
            summary.reclaimed_entries,
            summary.shifted
        ),
        (3, 3, 0)
    );

    let compacted = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: padded.revision,
                edits: vec![Edit::CompactPacks { options }],
            },
        )
        .await
        .unwrap();
    assert_eq!(compacted.project.items.len(), 1);
}

#[tokio::test]
async fn a_garment_exported_as_a_vestfile_comes_into_another_project() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let top = lab.clothing.view(&id).await.unwrap().project.items[0].clone();
    let (name, bytes) = lab.clothing.export_vestfile(&id, &top.id).await.unwrap();
    assert!(
        name.starts_with("jbib_000_m_") && name.ends_with(".vestfile"),
        "{name}"
    );

    let other = lab
        .clothing
        .create(
            &caller,
            NewProject {
                resource: "others".to_owned(),
                category: "[clothes]".to_owned(),
                target: observer_domain::clothing::ClothingTarget::default(),
            },
        )
        .await
        .unwrap()
        .project
        .id;
    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing.upload_file(&upload, &name, bytes).await.unwrap();
    let view = lab
        .clothing
        .import_packages(
            &caller,
            &other,
            &upload,
            observer_domain::clothing::PackagesImport::default(),
        )
        .await
        .unwrap()
        .view;
    let came = &view.project.items[0];
    assert_eq!(view.project.items.len(), 1);
    assert_eq!(came.asset, top.asset);
    assert_eq!(came.first_person, top.first_person);
    assert_eq!(
        came.textures
            .iter()
            .map(|texture| &texture.asset)
            .collect::<Vec<_>>(),
        top.textures
            .iter()
            .map(|texture| &texture.asset)
            .collect::<Vec<_>>()
    );
    assert_eq!(view.positions, [Some(0)]);

    let junk = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&junk, "nope.vestfile", b"not one".to_vec())
        .await
        .unwrap();
    let refused = lab
        .clothing
        .import_packages(
            &caller,
            &other,
            &junk,
            observer_domain::clothing::PackagesImport::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingUploadRefused));
}

#[tokio::test]
async fn the_live_topic_follows_a_projects_head_and_its_build() {
    let lab = Lab::new().await;
    let mut live = lab.clothing.live();
    let id = lab.project_with_a_top().await;
    assert!(live.has_changed().unwrap());
    let seen = live.borrow_and_update().clone();
    let project = seen.projects.iter().find(|project| project.id == id).unwrap();
    assert_eq!(project.revision, lab.clothing.view(&id).await.unwrap().revision);

    lab.clothing.build(&id).await.unwrap();
    let seen = live.borrow_and_update().clone();
    let project = seen.projects.iter().find(|project| project.id == id).unwrap();
    assert!(
        matches!(project.state, ClothingState::Ready { .. }),
        "{:?}",
        project.state
    );
}

#[tokio::test]
async fn an_image_comes_in_as_a_texture_and_the_optimiser_remakes_it() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let item = lab.clothing.view(&id).await.unwrap().project.items[0].id.clone();
    let image = or_io::codec::texture::encode_png(&or_io::codec::texture::RgbaImage {
        width: 64,
        height: 64,
        data: vec![200; 64 * 64 * 4],
        is_srgb: true,
    })
    .unwrap();
    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&upload, "jbib_diff_000_c_uni.png", image)
        .await
        .unwrap();
    let view = lab
        .clothing
        .attach_textures(&caller, &id, &item, &upload, None)
        .await
        .unwrap();
    let added = view.project.items[0].textures.last().unwrap().clone();
    assert_eq!(added.source_letter.as_deref(), Some("c"));
    let digest = added.asset.clone().unwrap();
    assert!(
        matches!(&view.facts[&digest], AssetFacts::Textures { textures, .. } if textures[0].width == 64),
        "{:?}",
        view.facts.get(&digest)
    );

    let optimised = lab
        .clothing
        .optimise_textures(
            &caller,
            &id,
            observer_domain::clothing::TexturesOptimise {
                item_ids: vec![item.clone()],
                texture_ids: vec![added.id.clone()],
                options: observer_domain::clothing::TextureOptimise {
                    halve: true,
                    ..observer_domain::clothing::TextureOptimise::default()
                },
            },
        )
        .await
        .unwrap();
    assert_eq!((optimised.optimised, optimised.failed.len()), (1, 0));
    let remade = optimised.view.project.items[0]
        .textures
        .last()
        .unwrap()
        .asset
        .clone()
        .unwrap();
    assert!(
        matches!(&optimised.view.facts[&remade], AssetFacts::Textures { textures, .. } if textures[0].width == 32)
    );

    let broken = lab
        .clothing
        .optimise_textures(
            &caller,
            &id,
            observer_domain::clothing::TexturesOptimise {
                item_ids: vec![item],
                texture_ids: Vec::new(),
                options: observer_domain::clothing::TextureOptimise::default(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        broken.failed.len(),
        2,
        "the two textures of the fixture are no .ytd"
    );
    assert!(
        broken
            .failed
            .iter()
            .all(|failed| failed.cause == observer_domain::clothing::UnchangedCause::Unreadable),
        "{:?}",
        broken.failed
    );
}

#[tokio::test]
async fn the_settings_keep_the_latest_versions_and_refuse_what_is_out_of_bounds() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    for label in ["one", "two", "three", "four", "five", "six"] {
        let head = lab.clothing.view(&id).await.unwrap();
        let item = head.project.items[0].id.clone();
        lab.clothing
            .edit(
                &caller,
                &id,
                EditBatch {
                    base_revision: head.revision,
                    edits: vec![Edit::RenameItem {
                        id: item,
                        label: label.to_owned(),
                    }],
                },
            )
            .await
            .unwrap();
    }
    let too_few = observer_domain::clothing::ClothingSettings {
        keep_versions: Some(1),
        ..Default::default()
    };
    let refused = lab.clothing.change_settings(&caller, too_few).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::InvalidClothingSettings));

    let five = observer_domain::clothing::ClothingSettings {
        keep_versions: Some(5),
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, five.clone()).await.unwrap();
    assert_eq!(lab.clothing.settings().await.unwrap(), five);
    let before = lab.clothing.versions(&id).await.unwrap().len();
    let report = lab.clothing.prune(Some(&caller)).await.unwrap();
    let after = lab.clothing.versions(&id).await.unwrap().len();
    assert_eq!(before, 8);
    assert_eq!(after, 5);
    assert_eq!(report.versions, 3);
    assert_eq!(
        lab.clothing.view(&id).await.unwrap().project.items[0].label,
        "six"
    );
}

#[tokio::test]
async fn a_search_finds_a_garment_in_any_project() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let found = lab.clothing.search("JBIB clothes", 10).await.unwrap();
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].project_id, id);
    assert_eq!(found.hits[0].position, Some(0));
    assert!(found.hits[0].thumbnail.is_some());
    assert!(!found.truncated);
    assert_eq!(
        lab.clothing
            .search("nothing like it", 10)
            .await
            .unwrap()
            .hits
            .len(),
        0
    );
}

#[tokio::test]
async fn a_built_resource_downloads_as_a_zip_unless_exports_are_off() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let none = lab.clothing.export_zip(&caller, &id).await.unwrap_err();
    assert_eq!(
        none.code(),
        Some(ErrorCode::ClothingNotExportable),
        "nothing built yet"
    );

    lab.clothing.build(&id).await.unwrap();
    let (name, file, length) = lab.clothing.export_zip(&caller, &id).await.unwrap();
    assert!(
        name.starts_with("clothes-v") && name.to_ascii_lowercase().ends_with(".zip"),
        "{name}"
    );
    let file = file.into_std().await;
    assert_eq!(file.metadata().unwrap().len(), length);
    let archive = zip::ZipArchive::new(file).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert!(
        names.iter().any(|name| name == "clothes/fxmanifest.lua"),
        "{names:?}"
    );
    assert!(
        names
            .iter()
            .any(|name| name.starts_with("clothes/stream/") && name.to_ascii_lowercase().ends_with(".ydd")),
        "{names:?}"
    );

    let off = observer_domain::clothing::ClothingSettings {
        exports: false,
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, off).await.unwrap();
    let refused = lab.clothing.export_zip(&caller, &id).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingNotExportable));
}

#[tokio::test]
async fn a_garment_takes_a_first_person_model_and_physics_from_the_panel_and_gives_them_back() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let item = head.project.items[0].clone();
    let sent = |files: Vec<(&'static str, Vec<u8>)>| {
        let clothing = lab.clothing.clone();
        let caller = caller.clone();
        async move {
            let upload = clothing.new_upload(&caller).await.unwrap().id;
            for (path, bytes) in files {
                clothing.upload_file(&upload, path, bytes).await.unwrap();
            }
            upload
        }
    };
    let refused = |result: Result<ClothingProjectView, Error>, code| {
        assert_eq!(result.unwrap_err().code(), Some(code));
    };
    let not_linked = ErrorCode::ClothingUploadRefused;

    let gen9 = sent(vec![("jbib_000_u_1.ydd", build::stub_ydd_gen9().unwrap())]).await;
    refused(
        lab.clothing.attach_linked(&caller, &id, &item.id, &gen9).await,
        not_linked,
    );
    let two = sent(vec![
        ("jbib_000_u_1.ydd", build::stub_ydd().unwrap()),
        ("jbib_000_u.yld", b"RSC7 physics".to_vec()),
    ])
    .await;
    refused(
        lab.clothing.attach_linked(&caller, &id, &item.id, &two).await,
        not_linked,
    );
    let fake = sent(vec![("jbib_000_u.yld", b"physics".to_vec())]).await;
    refused(
        lab.clothing.attach_linked(&caller, &id, &item.id, &fake).await,
        not_linked,
    );

    let model = sent(vec![("anything.ydd", build::stub_ydd().unwrap())]).await;
    let with_model = lab
        .clothing
        .attach_linked(&caller, &id, &item.id, &model)
        .await
        .unwrap();
    let first_person = with_model.project.items[0].first_person.clone();
    assert!(first_person.is_some());
    assert_ne!(first_person, item.first_person, "replaced");
    let physics = sent(vec![("jbib_000_u.yld", b"RSC7 physics".to_vec())]).await;
    let with_physics = lab
        .clothing
        .attach_linked(&caller, &id, &item.id, &physics)
        .await
        .unwrap();
    assert!(with_physics.project.items[0].physics.is_some());
    let same = sent(vec![("again.yld", b"RSC7 physics".to_vec())]).await;
    let repeated = lab.clothing.attach_linked(&caller, &id, &item.id, &same).await;
    refused(repeated, ErrorCode::ClothingEditRefused);
    assert_eq!(
        lab.clothing.view(&id).await.unwrap().revision,
        with_physics.revision
    );

    let cleared = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: with_physics.revision,
                edits: vec![Edit::ClearLinked {
                    item_id: item.id.clone(),
                    file: observer_domain::clothing::LinkedFile::Physics,
                }],
            },
        )
        .await
        .unwrap();
    assert_eq!(cleared.project.items[0].physics, None);
    assert_eq!(cleared.project.items[0].first_person, first_person);
    let again = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: cleared.revision,
                edits: vec![Edit::ClearLinked {
                    item_id: item.id.clone(),
                    file: observer_domain::clothing::LinkedFile::Physics,
                }],
            },
        )
        .await;
    assert!(again.is_err(), "nothing left to take off");
    let undone = lab.clothing.undo(&caller, &id, None).await.unwrap();
    assert!(undone.project.items[0].physics.is_some());
}

#[tokio::test]
async fn a_prop_takes_no_first_person_model_nor_physics_since_the_build_streams_neither() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    for (path, bytes) in [
        ("male/p_head_000.ydd", &b"hat"[..]),
        ("male/p_head_diff_000_a.ytd", &b"hat texture"[..]),
    ] {
        lab.clothing
            .upload_file(&upload, path, bytes.to_vec())
            .await
            .unwrap();
    }
    lab.clothing.analyse_import(&id, &upload).await.unwrap();
    let view = lab
        .clothing
        .apply_import(&caller, &id, &upload, ImportApply::default())
        .await
        .unwrap();
    let hat = view
        .project
        .items
        .iter()
        .find(|item| item.slot.is_prop())
        .expect("the hat")
        .id
        .clone();
    let physics = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&physics, "p_head_000.yld", b"RSC7 physics".to_vec())
        .await
        .unwrap();
    let refused = lab
        .clothing
        .attach_linked(&caller, &id, &hat, &physics)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingUploadRefused));
    assert_eq!(lab.clothing.view(&id).await.unwrap().revision, view.revision);
}

#[tokio::test]
async fn turning_the_pool_check_off_leaves_its_warning_out_of_the_resource_and_the_overview() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let pool = |findings: &[Finding]| {
        findings
            .iter()
            .any(|finding| matches!(finding.issue, Issue::TxdStorePool { .. }))
    };
    let warned = lab.clothing.view(&id).await.unwrap();
    assert!(pool(&warned.findings));
    let warnings = lab.clothing.overview().await.unwrap().projects[0]
        .findings
        .warnings;

    let off = lab
        .clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: warned.revision,
                edits: vec![Edit::SetDisabledRules {
                    codes: vec!["txd-store-pool".to_owned()],
                }],
            },
        )
        .await
        .unwrap();
    assert!(!pool(&off.findings));
    assert!(!pool(&lab.clothing.view(&id).await.unwrap().findings));
    assert_eq!(
        lab.clothing.overview().await.unwrap().projects[0]
            .findings
            .warnings,
        warnings - 1
    );
}

#[tokio::test]
async fn clothing_that_streams_more_dictionaries_than_the_cfg_adds_to_the_pool_is_told_the_line_to_add() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let pool = |view: &ClothingProjectView| {
        view.findings.iter().find_map(|finding| match &finding.issue {
            issue @ Issue::TxdStorePool { .. } => Some((finding.severity, issue.clone())),
            _ => None,
        })
    };

    let bare = lab.clothing.view(&id).await.unwrap();
    assert_eq!(
        pool(&bare),
        Some((
            Severity::Warning,
            Issue::TxdStorePool {
                dictionaries: 2,
                increase: 0,
                suggested: 1_000,
            }
        ))
    );
    assert_eq!(
        bare.budgets.txd_store,
        TxdStore {
            clothing: 2,
            increase: 0,
            base: Some(TXD_STORE_POOL),
        }
    );

    // Past FiveM's limit, FXServer refuses the line and keeps the one before.
    fs::write(
        lab.server().join("pools.cfg"),
        "increase_pool_size \"TxdStore\" 60000
",
    )
    .unwrap();
    fs::write(
        lab.server().join("server.cfg"),
        "increase_pool_size \"TxdStore\" 1
exec pools.cfg
",
    )
    .unwrap();
    let small = lab.restarted().await.view(&id).await.unwrap();
    assert_eq!(
        pool(&small).map(|(_, issue)| issue),
        Some(Issue::TxdStorePool {
            dictionaries: 2,
            increase: 1,
            suggested: 1_000,
        })
    );

    fs::write(
        lab.server().join("pools.cfg"),
        "increase_pool_size \"TxdStore\" 6000
",
    )
    .unwrap();
    let grown = lab.restarted().await.view(&id).await.unwrap();
    assert_eq!(pool(&grown), None);
    assert_eq!(grown.budgets.txd_store.increase, 6_000);
}

#[test]
fn the_increase_offered_covers_the_dictionaries_up_to_what_fivem_takes() {
    assert_eq!(txd_store_increase_for(1), 1_000);
    assert_eq!(txd_store_increase_for(38_000), 38_000);
    assert_eq!(txd_store_increase_for(38_001), 39_000);
    assert_eq!(txd_store_increase_for(70_000), TXD_STORE_MAX_INCREASE);
}

#[tokio::test]
async fn a_budget_of_the_settings_warns_every_project_once_passed() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let quiet = lab.clothing.view(&id).await.unwrap();
    assert!(
        !quiet
            .findings
            .iter()
            .any(|finding| matches!(finding.issue, Issue::TextureDictionariesOverBudget { .. }))
    );

    let tight = observer_domain::clothing::ClothingSettings {
        texture_dictionary_budget: Some(100),
        stream_budget_mb: Some(10),
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, tight).await.unwrap();
    let within = lab.clothing.view(&id).await.unwrap();
    assert!(
        !within.findings.iter().any(|finding| matches!(
            finding.issue,
            Issue::TextureDictionariesOverBudget { .. } | Issue::StreamOverBudget { .. }
        )),
        "two textures and a few bytes are within both"
    );
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let passed = over_budget(
        &store,
        Streamed {
            txd_store: TxdStore {
                clothing: 150,
                increase: 1_000,
                base: Some(TXD_STORE_POOL),
            },
            bytes: Some(11 * 1024 * 1024),
        },
    );
    assert_eq!(
        passed,
        [
            Issue::TextureDictionariesOverBudget {
                count: 150,
                budget: 100
            },
            Issue::StreamOverBudget {
                megabytes: 11,
                budget: 10
            }
        ]
    );
    let out_of_bounds = observer_domain::clothing::ClothingSettings {
        texture_dictionary_budget: Some(1),
        ..Default::default()
    };
    let refused = lab
        .clothing
        .change_settings(&caller, out_of_bounds)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::InvalidClothingSettings));
}

#[tokio::test]
async fn files_dropped_in_the_watched_folder_come_into_the_project_and_are_filed_away() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let watched = observer_domain::clothing::ClothingSettings {
        drop_folder: Some(observer_domain::clothing::DropFolder {
            path: "clothing-drop".to_owned(),
            project_id: id.clone(),
            pack_id: None,
        }),
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, watched).await.unwrap();
    let escaping = observer_domain::clothing::ClothingSettings {
        drop_folder: Some(observer_domain::clothing::DropFolder {
            path: "../outside".to_owned(),
            project_id: id.clone(),
            pack_id: None,
        }),
        ..Default::default()
    };
    let refused = lab.clothing.change_settings(&caller, escaping).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::InvalidClothingSettings));

    let drop = lab.server().join("clothing-drop");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(120);
    for (path, bytes) in [
        ("male/jbib_001_u.ydd", &b"another model"[..]),
        ("male/jbib_diff_001_a_uni.ytd", &b"another texture"[..]),
        ("notes.txt", &b"read me"[..]),
    ] {
        let file = drop.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    lab.clothing.take_drops().await;

    let view = lab.clothing.view(&id).await.unwrap();
    assert_eq!(view.project.items.len(), 2, "the dropped top came in");
    assert!(!drop.join("male/jbib_001_u.ydd").exists());
    let filed: Vec<_> = fs::read_dir(drop.join("imported")).unwrap().flatten().collect();
    assert_eq!(filed.len(), 1);
    assert!(filed[0].path().join("male/jbib_001_u.ydd").is_file());
    assert!(filed[0].path().join("notes.txt").is_file());

    lab.clothing.take_drops().await;
    assert_eq!(
        lab.clothing.view(&id).await.unwrap().project.items.len(),
        2,
        "nothing twice"
    );
}

#[tokio::test]
async fn the_drop_folder_is_never_a_folder_that_holds_the_servers_files() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    fs::create_dir_all(lab.server().join("logs")).unwrap();
    fs::write(lab.server().join("logs/fxserver.log"), "a line").unwrap();

    for path in ["resources", "Resources/[clothes]", "cache", "logs"] {
        let watched = observer_domain::clothing::ClothingSettings {
            drop_folder: Some(observer_domain::clothing::DropFolder {
                path: path.to_owned(),
                project_id: id.clone(),
                pack_id: None,
            }),
            ..Default::default()
        };
        let refused = lab.clothing.change_settings(&owner(), watched).await.unwrap_err();
        assert_eq!(refused.code(), Some(ErrorCode::InvalidClothingSettings), "{path}");
    }
    assert!(lab.server().join("logs/fxserver.log").is_file());
}

/// FXServer may run as an account that writes the server folder, Observer as the system: a
/// junction it plants where dropped files go never leads Observer elsewhere.
#[tokio::test]
async fn a_junction_planted_where_dropped_files_go_never_takes_them_elsewhere() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let watched = observer_domain::clothing::ClothingSettings {
        drop_folder: Some(observer_domain::clothing::DropFolder {
            path: "clothing-drop".to_owned(),
            project_id: id.clone(),
            pack_id: None,
        }),
        ..Default::default()
    };
    lab.clothing.change_settings(&owner(), watched).await.unwrap();
    let drop = lab.server().join("clothing-drop");
    let file = drop.join("male/jbib_001_u.ydd");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"another model").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(120))
        .unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(elsewhere.path(), drop.join("imported")).unwrap();
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(drop.join("imported"))
            .arg(elsewhere.path())
            .output()
            .unwrap()
            .status
            .success()
    );

    lab.clothing.take_drops().await;

    assert_eq!(
        fs::read_dir(elsewhere.path()).unwrap().count(),
        0,
        "nothing went through the junction"
    );
    assert!(file.is_file(), "the file waits where it was dropped");
}

#[tokio::test]
async fn a_model_or_io_cannot_read_is_named_and_left_as_it_was() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let item = head.project.items[0].clone();
    let cleaned = lab
        .clothing
        .clean_models(
            &caller,
            &id,
            observer_domain::clothing::ModelsClean {
                item_ids: vec![item.id.clone()],
            },
        )
        .await
        .unwrap();
    assert_eq!((cleaned.models, cleaned.textures), (0, 0));
    assert_eq!(cleaned.failed.len(), 2, "the model and its first-person one");
    assert!(
        cleaned
            .failed
            .iter()
            .all(|failed| failed.cause == observer_domain::clothing::UnchangedCause::Unreadable),
        "{:?}",
        cleaned.failed
    );
    assert_eq!(
        cleaned.view.revision, head.revision,
        "no version for nothing done"
    );
    assert_eq!(cleaned.view.project.items[0], item);
}

#[tokio::test]
async fn a_roll_back_with_nothing_kept_from_before_is_refused_at_once() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    lab.settle(1, false).await;
    let refused = lab.clothing.roll_back(&caller, &id).await.unwrap_err();
    assert_eq!(
        refused.code(),
        Some(ErrorCode::ClothingNothingToRollBack),
        "the first deployment replaced nothing"
    );
    let deployments = lab.clothing.deployments(&id).await.unwrap();
    assert_eq!(deployments[0].outcome, DeployOutcome::Started);
}

#[tokio::test]
async fn each_version_names_the_garments_it_touched_and_shows_the_project_as_it_held_it() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let head = lab.clothing.view(&id).await.unwrap();
    let top = head.project.items[0].id.clone();
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::RenameItem {
                    id: top.clone(),
                    label: "Hoodie".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    let versions = lab.clothing.versions(&id).await.unwrap();
    assert_eq!(versions[0].touched, std::slice::from_ref(&top), "the rename");
    assert_eq!(versions[1].touched, std::slice::from_ref(&top), "the import");
    assert_eq!(versions[2].touched, Vec::<String>::new(), "the empty project");

    let imported = lab.clothing.version(&id, versions[1].number).await.unwrap();
    assert_eq!(imported.project.items[0].label, "jbib_000");
    assert_eq!(imported.positions, [Some(0)]);
    assert_eq!(imported.info.number, versions[1].number);
    let missing = lab.clothing.version(&id, 99).await.unwrap_err();
    assert_eq!(missing.code(), Some(ErrorCode::NotFound));

    let summary = lab.clothing.overview().await.unwrap().projects.remove(0);
    assert_eq!(
        summary.gen9,
        observer_domain::clothing::Gen9Coverage {
            covered: 0,
            garments: 1
        }
    );
}

#[tokio::test]
async fn a_file_lost_from_the_store_comes_back_from_the_deployed_resource() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let top = lab.clothing.view(&id).await.unwrap().project.items[0].clone();
    let model = top.asset.clone().unwrap();
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    // Nothing kept but the resource in place: the build that made it is swept.
    for entry in fs::read_dir(store.project_folder(&id).unwrap().join("builds"))
        .unwrap()
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(path).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
    }
    fs::remove_file(store.blob_path(&model).unwrap()).unwrap();

    let found = lab.clothing.check_store(&caller, false).await.unwrap();
    assert_eq!(found.missing.len(), 1);
    assert_eq!(found.missing[0].digest, model);
    let repaired = lab.clothing.check_store(&caller, true).await.unwrap();
    assert_eq!(repaired.repaired, std::slice::from_ref(&model));
    assert_eq!(store.read_blob(&model).unwrap(), b"model");
}

const DEPLOYED_TOP: &str =
    "stream/mp_m_freemode_01_mp_m_clothes/jbib/mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd";

/// The top's model written over where it is deployed, as an editor, `cp` or an SFTP server writes a
/// file: the same file, truncated, then the new bytes.
fn written_over_in_place(lab: &Lab) {
    fs::write(lab.resource().join(DEPLOYED_TOP), b"edited on the server").unwrap();
}

/// Every version names the model by its digest: the store's file is what they all hold.
async fn assert_the_store_holds_the_model(lab: &Lab, model: &str) {
    assert_eq!(lab.clothing.inner.store.read_blob(model).unwrap(), b"model");
    let health = lab.clothing.check_store(&owner(), false).await.unwrap();
    assert!(health.damaged.is_empty(), "{:?}", health.damaged);
}

#[tokio::test]
async fn a_deployed_file_written_over_in_place_leaves_the_store_and_its_versions_as_they_were() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let model = lab.clothing.view(&id).await.unwrap().project.items[0]
        .asset
        .clone()
        .unwrap();
    assert_eq!(fs::read(lab.resource().join(DEPLOYED_TOP)).unwrap(), b"model");

    written_over_in_place(&lab);

    assert_the_store_holds_the_model(&lab, &model).await;
}

#[tokio::test]
async fn a_resource_deployed_as_links_to_the_store_is_deployed_next_as_its_own_copies() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let view = lab.clothing.view(&id).await.unwrap();
    let top = view.project.items[0].clone();
    let model = top.asset.clone().unwrap();
    // As a deployment before copies were made left it: the store's own file in the resource.
    let deployed = lab.resource().join(DEPLOYED_TOP);
    fs::remove_file(&deployed).unwrap();
    fs::hard_link(lab.clothing.inner.store.blob_path(&model).unwrap(), &deployed).unwrap();
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: view.revision,
                edits: vec![Edit::RenameItem {
                    id: top.id.clone(),
                    label: "Renamed".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    let lines = lab.hook.before_spawn(&lab.server(), 2).await;
    assert!(
        lines.iter().any(|line| line.contains("put in place")),
        "{lines:?}"
    );

    written_over_in_place(&lab);

    assert_the_store_holds_the_model(&lab, &model).await;
}

#[tokio::test]
async fn a_new_resource_holds_its_first_addon_pack_named_after_it() {
    let lab = Lab::new().await;
    let view = lab
        .clothing
        .create(
            &owner(),
            NewProject {
                resource: "lab_clothes".to_owned(),
                category: "[clothes]".to_owned(),
                target: observer_domain::clothing::ClothingTarget::Both,
            },
        )
        .await
        .unwrap();
    let packs: Vec<(&str, observer_domain::clothing::PackMode)> = view
        .project
        .packs
        .iter()
        .map(|pack| (pack.name.as_str(), pack.mode))
        .collect();
    assert_eq!(
        packs,
        [("lab_clothes", observer_domain::clothing::PackMode::Addon)]
    );
}

#[tokio::test]
async fn the_ped_is_drawn_only_once_turned_on_and_sent() {
    let lab = Lab::new().await;
    let caller = owner();
    let male = observer_domain::clothing::Gender::Male;
    let off = lab.clothing.ped_glb(male, Vec::new(), None).await.unwrap_err();
    assert_eq!(
        off.code(),
        Some(ErrorCode::ClothingPedUnavailable),
        "off by default"
    );

    let on = observer_domain::clothing::ClothingSettings {
        ped_preview: true,
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, on).await.unwrap();
    let missing = lab.clothing.ped_glb(male, Vec::new(), None).await.unwrap_err();
    assert_eq!(
        missing.code(),
        Some(ErrorCode::ClothingPedUnavailable),
        "nothing sent yet"
    );
    let view = lab.clothing.ped(male).await.unwrap();
    assert!(view.enabled && !view.skeleton && view.parts.is_empty());

    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&upload, "uppr_000_r.ydd", b"no skeleton here".to_vec())
        .await
        .unwrap();
    let refused = lab.clothing.set_ped(&caller, male, &upload).await.unwrap_err();
    assert_eq!(
        refused.code(),
        Some(ErrorCode::ClothingUploadRefused),
        "a ped needs its .yft"
    );
}

#[tokio::test]
async fn the_ped_plays_clips_only_once_turned_on_and_refuses_files_that_are_not_clips() {
    let lab = Lab::new().await;
    let caller = owner();
    let male = observer_domain::clothing::Gender::Male;
    let upload = lab.clothing.new_upload(&caller).await.unwrap().id;
    lab.clothing
        .upload_file(&upload, "dance.ycd", b"not a clip dictionary".to_vec())
        .await
        .unwrap();
    let off = lab.clothing.set_ped_clips(&caller, &upload).await.unwrap_err();
    assert_eq!(
        off.code(),
        Some(ErrorCode::ClothingPedUnavailable),
        "off by default"
    );

    let preview_only = observer_domain::clothing::ClothingSettings {
        ped_preview: true,
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, preview_only).await.unwrap();
    let clip = ClipRef {
        file: "dance.ycd".into(),
        name: "dance".into(),
    };
    let still_off = lab
        .clothing
        .ped_glb(male, Vec::new(), Some(clip))
        .await
        .unwrap_err();
    assert_eq!(still_off.code(), Some(ErrorCode::ClothingPedUnavailable));

    let on = observer_domain::clothing::ClothingSettings {
        ped_preview: true,
        ped_animations: true,
        ..Default::default()
    };
    lab.clothing.change_settings(&caller, on).await.unwrap();
    let refused = lab.clothing.set_ped_clips(&caller, &upload).await.unwrap_err();
    assert_eq!(
        refused.code(),
        Some(ErrorCode::ClothingUploadRefused),
        "no .ycd that reads"
    );
    assert!(
        lab.clothing.ped(male).await.unwrap().clips.is_empty(),
        "no skeleton yet"
    );
}

#[tokio::test]
async fn a_model_change_names_what_it_could_not_change_and_refuses_what_makes_no_sense() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let item = lab.clothing.view(&id).await.unwrap().project.items[0].id.clone();
    let change = |distances: [f32; 4]| observer_domain::clothing::ModelsChange {
        item_ids: vec![item.clone()],
        change: observer_domain::clothing::ModelChangeKind::LodDistances { distances },
    };
    let refused = lab
        .clothing
        .change_models(&caller, &id, change([-1.0, 10.0, 20.0, 40.0]))
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingEditRefused));
    let done = lab
        .clothing
        .change_models(&caller, &id, change([5.0, 15.0, 40.0, 90.0]))
        .await
        .unwrap();
    assert_eq!(done.models, 0);
    assert_eq!(
        done.failed.len(),
        2,
        "the fixture's files are no .ydd or-io reads"
    );
}

#[tokio::test]
async fn a_build_after_an_edit_takes_the_earlier_build_and_holds_what_a_whole_build_would() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    let head = lab.clothing.view(&id).await.unwrap();
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::RenameItem {
                    id: head.project.items[0].id.clone(),
                    label: "Renamed".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let builds = store.project_folder(&id).unwrap().join("builds");
    let folders: Vec<String> = fs::read_dir(&builds)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        folders.len(),
        1,
        "the earlier build became the new one: {folders:?}"
    );
    let folder = builds.join(&folders[0]);
    let manifest = build::read_manifest(&folder).unwrap();
    let mut on_disk = Vec::new();
    files_under(&folder, &folder, &mut on_disk);
    on_disk.sort();
    assert_eq!(on_disk, manifest.files.keys().cloned().collect::<Vec<_>>());
    for (relative, (digest, _)) in &manifest.files {
        let bytes = fs::read(folder.join(relative)).unwrap();
        assert_eq!(&observer_clothing::store::digest_of(&bytes), digest, "{relative}");
    }
}

#[cfg(windows)]
#[tokio::test]
async fn a_build_whose_earlier_build_another_program_holds_is_written_whole_and_leaves_that_one_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let builds = store.project_folder(&id).unwrap().join("builds");
    let earlier = fs::read_dir(&builds)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .unwrap();
    let mut inside = Vec::new();
    files_under(&earlier, &earlier, &mut inside);
    let holder = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(earlier.join(&inside[0]))
        .unwrap();
    let head = lab.clothing.view(&id).await.unwrap();
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::RenameItem {
                    id: head.project.items[0].id.clone(),
                    label: "Renamed".to_owned(),
                }],
            },
        )
        .await
        .unwrap();

    lab.clothing.build(&id).await.unwrap();
    drop(holder);

    let view = lab.clothing.view(&id).await.unwrap();
    assert!(
        matches!(view.state, ClothingState::Ready { version, .. } if version == view.revision),
        "{:?}",
        view.state
    );
    let folder = builds.join(format!("{:06}", view.revision));
    let manifest = build::read_manifest(&folder).unwrap();
    let mut on_disk = Vec::new();
    files_under(&folder, &folder, &mut on_disk);
    on_disk.sort();
    assert_eq!(on_disk, manifest.files.keys().cloned().collect::<Vec<_>>());
}

#[tokio::test]
async fn levels_of_detail_are_refused_for_a_level_or_a_ratio_that_makes_no_sense_and_named_for_a_model_that_does_not_read()
 {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let item = lab.clothing.view(&id).await.unwrap().project.items[0].id.clone();
    let change = |change| observer_domain::clothing::ModelsChange {
        item_ids: vec![item.clone()],
        change,
    };
    for wrong in [
        observer_domain::clothing::ModelChangeKind::DecimateLod { level: 0, ratio: 0.5 },
        observer_domain::clothing::ModelChangeKind::DecimateLod { level: 2, ratio: 1.5 },
    ] {
        let refused = lab
            .clothing
            .change_models(&caller, &id, change(wrong))
            .await
            .unwrap_err();
        assert_eq!(refused.code(), Some(ErrorCode::ClothingEditRefused));
    }
    let preview = lab
        .clothing
        .preview_levels(
            &id,
            change(observer_domain::clothing::ModelChangeKind::GenerateLods),
        )
        .await
        .unwrap();
    assert_eq!(preview.levels, Vec::new());
    assert_eq!(
        preview.failed.len(),
        2,
        "the model and its first-person model do not read"
    );
    let revision = lab.clothing.view(&id).await.unwrap().revision;
    let made = lab
        .clothing
        .change_models(
            &caller,
            &id,
            change(observer_domain::clothing::ModelChangeKind::GenerateLods),
        )
        .await
        .unwrap();
    assert_eq!((made.models, made.levels, made.failed.len()), (0, 0, 2));
    assert_eq!(made.view.revision, revision, "nothing made, no version");
}

/// The view `before` once `delta` is laid over it, as the panel lays it.
fn applied(before: &ClothingProjectView, delta: ClothingProjectDelta) -> ClothingProjectView {
    let mut items: Vec<Item> = before
        .project
        .items
        .iter()
        .filter(|item| !delta.removed.contains(&item.id))
        .map(|item| {
            delta
                .items
                .iter()
                .find(|new| new.id == item.id)
                .unwrap_or(item)
                .clone()
        })
        .collect();
    items.extend(
        delta
            .items
            .iter()
            .filter(|new| !before.project.items.iter().any(|item| item.id == new.id))
            .cloned(),
    );
    if let Some(order) = &delta.order {
        items.sort_by_key(|item| order.iter().position(|id| *id == item.id));
    }
    let mut facts = before.facts.clone();
    facts.retain(|digest, _| !delta.forgotten.contains(digest));
    facts.extend(delta.facts);
    let mut project = delta.project;
    project.items = items;
    ClothingProjectView {
        project,
        revision: delta.revision,
        positions: delta.positions,
        facts,
        budgets: delta.budgets,
        findings: delta.findings,
        state: delta.state,
        history: delta.history,
        changed: delta.changed,
    }
}

#[tokio::test]
async fn a_delta_laid_over_the_view_before_gives_the_view_after() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    let before = lab.clothing.view(&id).await.unwrap();
    let item = before.project.items[0].id.clone();
    let renamed = lab
        .clothing
        .edit_delta(
            &caller,
            &id,
            EditBatch {
                base_revision: before.revision,
                edits: vec![Edit::RenameItem {
                    id: item.clone(),
                    label: "Delta".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    assert_eq!(
        (
            renamed.items.len(),
            renamed.removed.len(),
            renamed.order.is_none()
        ),
        (1, 0, true)
    );
    assert!(renamed.facts.is_empty(), "no new file");
    let after = lab.clothing.view(&id).await.unwrap();
    assert_eq!(applied(&before, renamed), after);

    let gone = lab
        .clothing
        .edit_delta(
            &caller,
            &id,
            EditBatch {
                base_revision: after.revision,
                edits: vec![Edit::RemoveItems { ids: vec![item] }],
            },
        )
        .await
        .unwrap();
    assert_eq!(gone.removed.len(), 1);
    let emptied = lab.clothing.view(&id).await.unwrap();
    assert_eq!(applied(&after, gone), emptied);

    let back = lab.clothing.step_delta(&caller, &id, true, None).await.unwrap();
    assert_eq!(back.items.len(), 1, "the garment comes back");
    assert_eq!(applied(&emptied, back), lab.clothing.view(&id).await.unwrap());
}

/// Every file under `folder`, by its path below `root`, with `/`.
fn files_under(folder: &Path, root: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, root, found);
        } else {
            found.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

/// A tree of hard links to `from` at `to`: the lab's server holds the real resource without a copy.
fn mirror(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            mirror(&path, &target);
        } else {
            fs::hard_link(&path, &target).unwrap();
        }
    }
}

/// A real resource taken over, built and prepared, then built again after one edit, each step
/// timed. Skipped unless `OBSERVER_CLOTHING_RESOURCE` names a resource's folder.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes a real resource over: minutes"]
#[expect(
    clippy::too_many_lines,
    reason = "one measured walk through take-over, builds and views"
)]
async fn a_large_resource_is_taken_over_and_built_in_measured_time() {
    let Ok(real) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let lab = Lab::new().await;
    let caller = owner();
    let name = Path::new(&real)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let started = std::time::Instant::now();
    mirror(
        Path::new(&real),
        &lab.server().join("resources/[clothes]").join(&name),
    );
    let mirrored = started.elapsed();

    let started = std::time::Instant::now();
    let taken = lab
        .clothing
        .take_over(
            &caller,
            TakeOver {
                path: format!("[clothes]/{name}"),
                single_pack: false,
            },
        )
        .await
        .unwrap();
    let taken_over = started.elapsed();
    let id = taken.view.project.id.clone();

    let started = std::time::Instant::now();
    lab.clothing.build(&id).await.unwrap();
    let first = started.elapsed();

    let item = taken
        .view
        .project
        .items
        .iter()
        .find(|item| !item.is_dummy())
        .unwrap()
        .id
        .clone();
    lab.clothing
        .edit(
            &caller,
            &id,
            EditBatch {
                base_revision: lab.clothing.view(&id).await.unwrap().revision,
                edits: vec![Edit::RenameItem {
                    id: item,
                    label: "Measured".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    let started = std::time::Instant::now();
    lab.clothing.build(&id).await.unwrap();
    let second = started.elapsed();
    let item = taken
        .view
        .project
        .items
        .iter()
        .rfind(|item| !item.is_dummy())
        .unwrap()
        .id
        .clone();
    let started = std::time::Instant::now();
    let delta = lab
        .clothing
        .edit_delta(
            &caller,
            &id,
            EditBatch {
                base_revision: lab.clothing.view(&id).await.unwrap().revision,
                edits: vec![Edit::RenameItem {
                    id: item,
                    label: "Delta".to_owned(),
                }],
            },
        )
        .await
        .unwrap();
    eprintln!(
        "an edit answered with its delta in {:.1?}: {} bytes",
        started.elapsed(),
        serde_json::to_vec(&delta).unwrap().len()
    );
    let started = std::time::Instant::now();
    let view = lab.clothing.view(&id).await.unwrap();
    let viewed = started.elapsed();
    let size = |value: &dyn erased::Json| value.bytes();
    eprintln!(
        "view in {viewed:.1?}: {} bytes; project {}, positions {}, facts {} ({} files), findings {} ({}), changed {}, history {}",
        size(&view),
        size(&view.project),
        size(&view.positions),
        size(&view.facts),
        view.facts.len(),
        size(&view.findings),
        view.findings.len(),
        size(&view.changed),
        size(&view.history)
    );
    eprintln!(
        "{} garments: mirrored in {mirrored:.1?}, taken over in {taken_over:.1?}, first build {first:.1?}, build after one edit {second:.1?}",
        taken.view.project.items.len()
    );

    // Observer starts again: once with the head prepared and not deployed, once deployed.
    lab.clothing.build(&id).await.unwrap();
    let started = std::time::Instant::now();
    lab.restarted().await.build(&id).await.unwrap();
    let prepared_restart = started.elapsed();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let started = std::time::Instant::now();
    lab.restarted().await.build(&id).await.unwrap();
    let deployed_restart = started.elapsed();
    eprintln!(
        "build at a restart: {prepared_restart:.1?} with the head prepared, {deployed_restart:.1?} with it deployed"
    );
}

mod erased {
    pub trait Json {
        fn bytes(&self) -> usize;
    }

    impl<T: serde::Serialize> Json for T {
        fn bytes(&self) -> usize {
            serde_json::to_vec(self).map_or(0, |bytes| bytes.len())
        }
    }
}

/// Every file of `from` copied below `to`, folders made on the way.
fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_folder(&path, &to.join(entry.file_name()));
        } else {
            fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

/// FXServer may run as an account that changes the server folder, Observer as the system: a
/// junction it plants in a resource, or in its place, never leads a take-over to files elsewhere.
#[tokio::test]
async fn a_take_over_reads_nothing_through_a_junction() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    // One component at a time: `mklink` reads a `/` as the start of an option.
    let taken = lab.server().join("resources").join("[taken]").join("taken");
    copy_folder(&lab.resource(), &taken);
    let top = "mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd";
    assert!(
        taken
            .join("stream/mp_m_freemode_01_mp_m_clothes/jbib")
            .join(top)
            .is_file()
    );
    let outside = tempfile::tempdir().unwrap();
    fs::write(
        outside
            .path()
            .join("mp_m_freemode_01_mp_m_clothes^jbib_001_u.ydd"),
        b"a file of the host",
    )
    .unwrap();
    junction(&taken.join("stream").join("planted"), outside.path());
    let elsewhere = tempfile::tempdir().unwrap();
    copy_folder(&taken, &elsewhere.path().join("taken"));
    junction(
        &lab.server().join("resources").join("[elsewhere]"),
        elsewhere.path(),
    );
    let caller = owner();

    let candidates: Vec<String> = lab
        .clothing
        .candidates()
        .await
        .unwrap()
        .into_iter()
        .map(|candidate| candidate.path)
        .collect();
    assert_eq!(candidates, ["[clothes]/clothes", "[taken]/taken"]);
    let refused = lab
        .clothing
        .take_over(
            &caller,
            TakeOver {
                path: "[elsewhere]/taken".to_owned(),
                single_pack: false,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::ClothingResourceUnreadable));
    let over = lab
        .clothing
        .take_over(
            &caller,
            TakeOver {
                path: "[taken]/taken".to_owned(),
                single_pack: false,
            },
        )
        .await
        .unwrap();

    let garments: Vec<_> = over
        .view
        .project
        .items
        .iter()
        .filter(|item| !item.is_dummy())
        .collect();
    assert_eq!(garments.len(), 1, "{garments:?}");
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    assert!(!store.has_blob(&observer_clothing::store::digest_of(b"a file of the host")));
}

/// A file another hard link leads to from outside the server folder, as FXServer's account could
/// plant to a file of the host, is never kept; one the store holds already, as a deployed resource's
/// files are, is.
#[tokio::test]
async fn a_take_over_keeps_no_file_linked_from_outside_the_server_folder() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let taken = lab.server().join("resources").join("[taken]").join("taken");
    copy_folder(&lab.resource(), &taken);
    let jbib = Path::new("stream/mp_m_freemode_01_mp_m_clothes/jbib");
    let top = jbib.join("mp_m_freemode_01_mp_m_clothes^jbib_000_u.ydd");
    fs::remove_file(taken.join(&top)).unwrap();
    fs::hard_link(lab.resource().join(&top), taken.join(&top)).unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("host.txt"), b"a file of the host").unwrap();
    let planted = taken
        .join(jbib)
        .join("mp_m_freemode_01_mp_m_clothes^jbib_001_u.ydd");
    fs::hard_link(outside.path().join("host.txt"), &planted).unwrap();
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let request = || TakeOver {
        path: "[taken]/taken".to_owned(),
        single_pack: false,
    };

    let first = lab.clothing.take_over(&owner(), request()).await;

    if cfg!(windows) {
        let refused = first.unwrap_err();
        assert_eq!(refused.code(), Some(ErrorCode::ClothingResourceUnreadable));
        assert!(!store.has_blob(&observer_clothing::store::digest_of(b"a file of the host")));
        fs::remove_file(&planted).unwrap();
        let over = lab.clothing.take_over(&owner(), request()).await.unwrap();
        let garments = over
            .view
            .project
            .items
            .iter()
            .filter(|item| !item.is_dummy())
            .count();
        assert_eq!(garments, 1, "the top linked to the store's own file is kept");
    } else {
        // Unix lists no link, and FXServer runs there as Observer does.
        first.unwrap();
    }
}

/// A junction planted in place of the deployed resource's `stream/` is not where the store's lost
/// files come back from.
#[tokio::test]
async fn a_lost_file_never_comes_back_through_a_junction() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let caller = owner();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let model = lab.clothing.view(&id).await.unwrap().project.items[0]
        .asset
        .clone()
        .unwrap();
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    fs::remove_dir_all(store.project_folder(&id).unwrap().join("builds")).unwrap();
    fs::remove_file(store.blob_path(&model).unwrap()).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let resource = lab.server().join("resources").join("[clothes]").join("clothes");
    fs::rename(resource.join("stream"), outside.path().join("stream")).unwrap();
    junction(&resource.join("stream"), &outside.path().join("stream"));

    let repaired = lab.clothing.check_store(&caller, true).await.unwrap();

    assert_eq!(repaired.repaired, Vec::<String>::new());
    assert_eq!(repaired.missing.len(), 1);
    assert!(!store.has_blob(&model));
}

/// A take-over, a check of the store or a change to the models holds the projects for minutes: a
/// start meanwhile goes on, and what is prepared goes in place at the next one.
#[tokio::test]
async fn a_start_during_a_long_change_goes_on_and_leaves_the_build_for_the_next() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    let hook = lab.hook.clone().waiting(std::time::Duration::from_millis(100));
    let change = lab.clothing.inner.writer.lock().await;

    let lines = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        hook.before_spawn(&lab.server(), 1),
    )
    .await
    .expect("the start waits for the change no longer than its bound");

    assert!(lines[0].contains("next start"), "{lines:?}");
    assert!(!lab.resource().exists());
    drop(change);
    let lines = hook.before_spawn(&lab.server(), 2).await;
    assert!(lines[0].contains("put in place"), "{lines:?}");
    assert!(lab.resource().join("fxmanifest.lua").is_file());
}

/// A resource FXServer did not start must not start again: going back waits for the change.
#[tokio::test]
async fn a_resource_that_must_go_back_waits_for_a_long_change_then_goes_back() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    lab.settle(1, false).await;
    let head = lab.clothing.view(&id).await.unwrap();
    let options = ProjectOptions {
        skip_alternate_variations: true,
        ..head.project.options.clone()
    };
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetOptions { options }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 2).await;
    lab.settle(2, true).await;
    let hook = lab.hook.clone().waiting(std::time::Duration::from_millis(100));
    let server = lab.server();
    let change = lab.clothing.inner.writer.lock().await;

    let back = tokio::spawn(async move { hook.before_spawn(&server, 3).await });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(!back.is_finished(), "going back waits for the change");
    drop(change);

    let lines = back.await.unwrap();
    assert!(lines[0].contains("went back"), "{lines:?}");
}

/// The history of deployments is written beside and renamed over the one before: a stop halfway
/// leaves one or the other, never a part read as no history at all.
#[tokio::test]
async fn the_deployments_are_written_whole_in_place_of_the_ones_before() {
    use std::io::Read as _;
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    let store = Store::open(&lab.dir.path().join("data").join("clothing")).unwrap();
    let path = store.project_folder(&id).unwrap().join("deployments.json");
    let before = fs::read(&path).unwrap();
    let mut reader = fs::File::open(&path).unwrap();

    lab.settle(1, false).await;

    let mut read = Vec::new();
    reader.read_to_end(&mut read).unwrap();
    assert_eq!(
        read, before,
        "the file read before is the one written before, whole"
    );
    let after = fs::read(&path).unwrap();
    assert_ne!(after, before);
    let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

/// Observer stopped between importing dropped files and filing them away: the next start files
/// them away as imported, and imports nothing twice.
#[tokio::test]
async fn dropped_files_imported_before_a_stop_are_filed_away_at_the_next_start() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let watched = observer_domain::clothing::ClothingSettings {
        drop_folder: Some(observer_domain::clothing::DropFolder {
            path: "clothing-drop".to_owned(),
            project_id: id.clone(),
            pack_id: None,
        }),
        ..Default::default()
    };
    lab.clothing.change_settings(&owner(), watched).await.unwrap();
    let drop = lab.server().join("clothing-drop");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(120);
    for (path, bytes) in [
        ("male/jbib_001_u.ydd", &b"another model"[..]),
        ("male/jbib_diff_001_a_uni.ytd", &b"another texture"[..]),
    ] {
        let file = drop.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    lab.clothing.take_drops_and_stop_before_filing().await;
    let versions = lab.clothing.versions(&id).await.unwrap().len();
    assert_eq!(lab.clothing.view(&id).await.unwrap().project.items.len(), 2);
    assert!(drop.join("male/jbib_001_u.ydd").is_file(), "the stop left it");

    lab.restarted().await.take_drops().await;

    assert_eq!(
        lab.clothing.view(&id).await.unwrap().project.items.len(),
        2,
        "nothing twice"
    );
    assert_eq!(lab.clothing.versions(&id).await.unwrap().len(), versions);
    assert!(!drop.join("male/jbib_001_u.ydd").exists());
    assert_eq!(
        fs::read_dir(drop.join("refused")).map_or(0, Iterator::count),
        0,
        "an import is not refused for being done"
    );
    let filed: Vec<_> = fs::read_dir(drop.join("imported")).unwrap().flatten().collect();
    assert_eq!(filed.len(), 1);
    assert!(filed[0].path().join("male/jbib_001_u.ydd").is_file());
}

/// A resource whose manifest shares its file with another hard link, as a deployed resource's
/// shares its build's, is still offered for a take-over: Unix's tree refuses such a file by itself.
#[tokio::test]
async fn a_resource_whose_manifest_shares_a_hard_link_is_offered() {
    let lab = Lab::new().await;
    let shared = lab.server().join("resources").join("[taken]").join("taken");
    fs::create_dir_all(shared.join("stream")).unwrap();
    fs::write(
        shared
            .join("stream")
            .join("mp_m_freemode_01_mp_m_pack^jbib_000_u.ydd"),
        b"model",
    )
    .unwrap();
    let kept = lab.dir.path().join("kept-fxmanifest.lua");
    fs::write(&kept, "fx_version 'cerulean'").unwrap();
    fs::hard_link(&kept, shared.join("fxmanifest.lua")).unwrap();

    let candidates: Vec<String> = lab
        .clothing
        .candidates()
        .await
        .unwrap()
        .into_iter()
        .map(|candidate| candidate.path)
        .collect();

    assert_eq!(candidates, ["[taken]/taken"]);
}

/// A roll back asked while a long change holds the projects waits behind it, and so does the start
/// that comes meanwhile: the resource asked back never starts again.
#[tokio::test]
async fn a_roll_back_asked_behind_a_long_change_goes_back_at_the_next_start() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 1).await;
    lab.settle(1, false).await;
    let head = lab.clothing.view(&id).await.unwrap();
    let options = ProjectOptions {
        skip_alternate_variations: true,
        ..head.project.options.clone()
    };
    lab.clothing
        .edit(
            &owner(),
            &id,
            EditBatch {
                base_revision: head.revision,
                edits: vec![Edit::SetOptions { options }],
            },
        )
        .await
        .unwrap();
    lab.clothing.build(&id).await.unwrap();
    lab.hook.before_spawn(&lab.server(), 2).await;
    lab.settle(2, false).await;
    let change = lab.clothing.inner.writer.lock().await;
    let clothing = lab.clothing.clone();
    let project = id.clone();
    let asked = tokio::spawn(async move { clothing.roll_back(&owner(), &project).await });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let hook = lab.hook.clone().waiting(std::time::Duration::from_millis(100));
    let server = lab.server();

    let start = tokio::spawn(async move { hook.before_spawn(&server, 3).await });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(!start.is_finished(), "the start waits for the roll back asked");
    drop(change);

    asked.await.unwrap().unwrap();
    let lines = start.await.unwrap();
    assert!(lines[0].contains("went back"), "{lines:?}");
}

/// The drop folder's project deleted, what is dropped there is refused with its reason, once.
#[tokio::test]
async fn files_dropped_for_a_deleted_project_are_filed_away_as_refused() {
    let lab = Lab::new().await;
    let id = lab.project_with_a_top().await;
    let watched = observer_domain::clothing::ClothingSettings {
        drop_folder: Some(observer_domain::clothing::DropFolder {
            path: "clothing-drop".to_owned(),
            project_id: id.clone(),
            pack_id: None,
        }),
        ..Default::default()
    };
    lab.clothing.change_settings(&owner(), watched).await.unwrap();
    lab.clothing.delete(&owner(), &id).await.unwrap();
    let drop = lab.server().join("clothing-drop");
    let file = drop.join("male").join("jbib_001_u.ydd");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"another model").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(120))
        .unwrap();

    lab.clothing.take_drops().await;

    assert!(!file.exists(), "the file is filed away");
    let refused: Vec<_> = fs::read_dir(drop.join("refused")).unwrap().flatten().collect();
    assert_eq!(refused.len(), 1);
    assert!(refused[0].path().join("reason.txt").is_file());
    assert!(refused[0].path().join("male").join("jbib_001_u.ydd").is_file());
}

#[tokio::test]
async fn the_clothing_work_runs_below_fxserver_on_the_threads_the_settings_give() {
    let lab = Lab::new().await;
    let lowered = lab
        .clothing
        .work(|_| Ok(observer_platform::this_thread_is_lowered()?))
        .await
        .unwrap();
    assert!(lowered);
    let read = lab
        .clothing
        .blocking(|_| Ok(observer_platform::this_thread_is_lowered()?))
        .await
        .unwrap();
    assert!(!read, "a read the panel waits on keeps the normal priority");
    assert_eq!(
        lab.clothing.inner.workers.threads(),
        observer_clothing::work::default_threads()
    );

    let one = observer_domain::clothing::ClothingSettings {
        work_threads: Some(1),
        ..Default::default()
    };
    lab.clothing.change_settings(&owner(), one).await.unwrap();
    assert_eq!(lab.clothing.inner.workers.threads(), 1);
    let too_many = observer_domain::clothing::ClothingSettings {
        work_threads: Some(observer_domain::clothing::MAX_WORK_THREADS + 1),
        ..Default::default()
    };
    let refused = lab
        .clothing
        .change_settings(&owner(), too_many)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::InvalidClothingSettings));
    assert_eq!(lab.clothing.inner.workers.threads(), 1);

    let restarted = lab.restarted().await;
    assert_eq!(
        restarted.inner.workers.threads(),
        1,
        "the setting holds after a restart"
    );
}
