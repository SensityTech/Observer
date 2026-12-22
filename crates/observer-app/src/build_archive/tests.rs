//! The build archive over a real database and folder, with a local server in place of Cfx.re and a
//! catalog that lists what each test needs.

use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use observer_artifacts::catalog::{Availability as Listed, Catalog, CatalogBuild, Listing};
use observer_artifacts::samples::{host_build, windows_build_7z};
use observer_artifacts::test_server::{Reply, TestServer};
use observer_domain::audit::{AuditEntry, AuditFilter};
use observer_domain::build_archive::ArchiveSettingsField;
use observer_store::scratch::Scratch;

use super::*;
use crate::{Accounts, AuditLog, Client, PasswordCost};

const WAIT: Duration = Duration::from_secs(30);

struct Lab {
    dir: Scratch,
    db: Database,
    clock: Clock,
    audit: AuditLog,
    owner: Caller,
    archive: BuildArchive,
    _server: TestServer,
    task: Option<BuildArchiveTask>,
}

impl Lab {
    /// Serves the host's sample build as `server.zip` or `fx.tar.xz`, and a 7z sample as
    /// `server.7z`; the catalog lists what `listed` returns.
    async fn new(listed: impl FnOnce(&TestServer) -> Vec<CatalogBuild>) -> Self {
        let dir = Scratch::new();
        let artifacts = dir.path().join("data/artifacts");
        Self::with_builds_in(artifacts, dir, listed).await
    }

    async fn with_builds_in(
        artifacts: PathBuf,
        dir: Scratch,
        listed: impl FnOnce(&TestServer) -> Vec<CatalogBuild>,
    ) -> Self {
        let server = TestServer::start(|request, _| {
            if request.path.starts_with("/slow/") {
                Reply::ok(host_build()).cut_after(16)
            } else if request.path.ends_with("server.7z") {
                Reply::ok(windows_build_7z())
            } else {
                Reply::ok(host_build())
            }
        })
        .await;
        let db = dir.database().await;
        let clock = Clock::manual("2026-12-07T19:00:00Z".parse().unwrap());
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let owner = owner(&accounts).await;
        let listing = Listing {
            program: ServerProgram::FxServer,
            platform: Platform::host(),
            builds: listed(&server),
            warnings: Vec::new(),
            answered: Vec::new(),
        };
        let (archive, task) = BuildArchive::start(BuildArchiveSetup {
            db: db.clone(),
            clock: clock.clone(),
            default_root: dir.path().join("data/build-archive"),
            artifacts,
            catalog: BuildCatalog::new(Catalog::fixed(Ok(listing)), db.clone(), clock.clone()),
            http: Http::local(server.port),
            servers: Servers::new(db.clone(), clock.clone()),
            own: vec![dir.path().join("data")],
        })
        .await
        .unwrap();
        Self {
            audit: AuditLog::new(db.clone(), clock.clone()),
            dir,
            db,
            clock,
            owner,
            archive,
            _server: server,
            task: Some(task),
        }
    }

    fn keeper(&self) -> Keeper {
        Keeper::new(Http::new().unwrap(), self.dir.path().join("data/build-archive"))
    }

    /// A kept build written as the archive writes one, claiming `mib` MiB.
    async fn place(&self, build: u32, mib: u64, offered: bool) -> Kept {
        let keeper = self.keeper();
        let kept = Kept {
            format: 1,
            build,
            program: ServerProgram::FxServer,
            platform: Platform::host(),
            content: KeptContent::Archive {
                archive: Platform::host().archive(),
                sha256: "a".repeat(64),
            },
            bytes: mib * MIB,
            kept_at: "2026-12-01T00:00:00Z".parse().unwrap(),
            from: KeptFrom::Import,
            pinned: false,
            offered,
            end_of_support: None,
            end_of_life: None,
        };
        let place = keeper.place(kept.program, kept.platform, build);
        fs::create_dir_all(&place).unwrap();
        fs::write(keeper.content(&kept), b"kept").unwrap();
        keeper.record(&kept).await.unwrap();
        kept
    }

    async fn settings(&self, change: impl FnOnce(&mut ArchiveSettings)) -> Result<ArchiveStatus, Error> {
        let status = self.archive.status(true);
        let mut settings = status.settings;
        change(&mut settings);
        self.archive
            .change_settings(
                &self.owner,
                ArchiveSettingsChange {
                    settings,
                    version: status.version,
                },
            )
            .await
    }

    /// Looks at the catalog, then waits for every download it queued.
    async fn look(&self) -> ArchiveStatus {
        self.archive.look(&self.owner).await.unwrap();
        let deadline = Instant::now() + WAIT;
        loop {
            let status = self.archive.status(true);
            if status.job.is_none() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "the archive's downloads never ended: {status:?}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn entries(&self, action: AuditAction) -> Vec<AuditEntry> {
        // The audit log reads up to a second before its clock.
        self.clock.advance(SignedDuration::from_secs(2));
        let filter = AuditFilter {
            action: Some(action),
            ..AuditFilter::default()
        };
        let mut entries = self.audit.page(filter).await.unwrap().entries;
        entries.reverse();
        entries
    }
}

async fn owner(accounts: &Accounts) -> Caller {
    let client = Client::new(IpAddr::V4(Ipv4Addr::LOCALHOST), Some("test"));
    let token = accounts
        .create_setup_token(ActorKind::System)
        .await
        .unwrap()
        .unwrap()
        .token;
    let signed_in = accounts
        .complete_setup(&token, "ada", "correct horse battery staple".to_owned(), &client)
        .await
        .unwrap();
    accounts
        .authenticate(&signed_in.token, &signed_in.key, client)
        .await
        .unwrap()
}

fn listed(server: &TestServer, build: u32, recommended: bool, latest: bool) -> CatalogBuild {
    CatalogBuild {
        build,
        commit: None,
        branch: None,
        recommended,
        latest,
        availability: Listed::Downloadable {
            url: server.url(&format!("/{build}/{}", Platform::host().archive().file_name())),
            kind: Platform::host().archive(),
            size: Some(1024),
            sha256: None,
        },
        published_at: None,
        end_of_support: None,
        end_of_life: None,
        predates_policy: false,
        listed: true,
    }
}

fn packed(server: &TestServer, build: u32) -> CatalogBuild {
    CatalogBuild {
        availability: Listed::Packed {
            url: server.url(&format!("/{build}/server.7z")),
            size: Some(1024),
        },
        ..listed(server, build, false, false)
    }
}

fn kept_builds(status: &ArchiveStatus) -> Vec<u32> {
    status.builds.iter().map(|build| build.build).collect()
}

/// A build imported by hand, which nothing can download again.
fn imported_build(artifacts: &Path, build: u32) {
    let folder = artifacts.join(build.to_string());
    let (server, programs) = match Platform::host() {
        Platform::Windows => (folder.clone(), vec![folder.join("FXServer.exe")]),
        Platform::Linux => {
            let server = folder.join("alpine/opt/cfx-server");
            let programs = vec![
                folder.join("run.sh"),
                server.join("FXServer"),
                server.join("ld-musl-x86_64.so.1"),
            ];
            (server, programs)
        }
    };
    fs::create_dir_all(server.join("citizen")).unwrap();
    for program in programs {
        fs::write(&program, b"not really").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let manifest = json!({
        "format": 2,
        "build": build,
        "platform": Platform::host(),
        "installedAt": "2026-12-01T00:00:00Z",
        "installedBy": null,
        "files": 1,
        "bytes": 10,
        "origin": { "kind": "import", "folder": "elsewhere" },
    });
    fs::write(folder.join(".observer-build.json"), manifest.to_string()).unwrap();
}

#[tokio::test]
async fn a_look_keeps_the_recommended_and_latest_builds_and_audits_each_download() {
    let lab = Lab::new(|server| {
        vec![
            listed(server, 38787, false, true),
            listed(server, 38784, false, false),
            listed(server, 38435, true, false),
        ]
    })
    .await;

    let status = lab.look().await;

    let archived = lab.entries(AuditAction::BuildArchived).await;
    let builds: Vec<&Value> = archived.iter().map(|entry| &entry.details["build"]).collect();
    assert_eq!(builds, [&json!(38787), &json!(38435)]);
    assert_eq!(archived[0].details["kind"], json!("download"));
    if cfg!(windows) {
        // The sample's FXServer.exe carries no signature: the trial refuses it and nothing is kept.
        assert!(archived.iter().all(|entry| entry.outcome == Outcome::Failure));
        assert_eq!(archived[0].details["reason"], json!("signature"));
        assert_eq!(kept_builds(&status), Vec::<u32>::new());
        let last = status.last.unwrap();
        assert_eq!(
            last.failure,
            Some(observer_domain::artifacts::InstallFailure::Signature)
        );
    } else {
        assert!(archived.iter().all(|entry| entry.outcome == Outcome::Success));
        assert_eq!(kept_builds(&status), [38787, 38435]);
        assert!(status.builds.iter().all(|build| build.offered));
    }
    assert_eq!(status.check.unwrap().over_budget, 0);
}

#[tokio::test]
async fn every_build_offered_is_downloaded_in_its_mode_a_7z_included() {
    let lab = Lab::new(|server| vec![listed(server, 38787, false, true), packed(server, 38758)]).await;
    lab.settings(|settings| settings.mode = KeepMode::Every)
        .await
        .unwrap();

    lab.look().await;

    let archived = lab.entries(AuditAction::BuildArchived).await;
    let builds: Vec<&Value> = archived.iter().map(|entry| &entry.details["build"]).collect();
    assert_eq!(builds, [&json!(38787), &json!(38758)]);
    if cfg!(windows) {
        // Extracted from the 7z, then refused for the sample's unsigned FXServer.exe.
        assert_eq!(archived[1].details["step"], json!("validate"));
        assert_eq!(archived[1].details["reason"], json!("signature"));
    }
}

/// As Observer knows its builds when it runs from its own folder, with `data` beside it.
#[tokio::test]
async fn an_installed_build_cfx_re_does_not_offer_is_copied_from_a_folder_given_by_a_relative_path() {
    let target = Path::new("../../target");
    fs::create_dir_all(target).unwrap();
    let builds = tempfile::tempdir_in(target).unwrap();
    let artifacts = target.join(builds.path().file_name().unwrap());
    imported_build(&artifacts, 35245);
    let lab = Lab::with_builds_in(artifacts, Scratch::new(), |_| Vec::new()).await;

    let status = lab.look().await;

    let archived = lab.entries(AuditAction::BuildArchived).await;
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].details["kind"], json!("copy"));
    if cfg!(windows) {
        // Read and checked as far as its signature, which the sample's FXServer.exe does not carry.
        assert_eq!(archived[0].details["reason"], json!("signature"));
    } else {
        assert_eq!(archived[0].outcome, Outcome::Success);
        assert_eq!(kept_builds(&status), [35245]);
    }
}

#[tokio::test]
async fn nothing_is_downloaded_with_the_archive_off() {
    let lab = Lab::new(|server| vec![listed(server, 38787, false, true)]).await;
    lab.settings(|settings| settings.mode = KeepMode::Off)
        .await
        .unwrap();

    lab.look().await;

    assert_eq!(lab.entries(AuditAction::BuildArchived).await, []);
}

#[tokio::test]
async fn the_budget_lets_the_oldest_builds_go_and_never_a_pinned_one_or_a_last_copy() {
    let lab = Lab::new(|server| {
        vec![
            listed(server, 30000, false, false),
            listed(server, 32000, false, false),
            listed(server, 33000, false, false),
        ]
    })
    .await;
    lab.place(30000, 300, true).await;
    lab.place(31000, 300, false).await;
    let mut pinned = lab.place(32000, 300, true).await;
    pinned.pinned = true;
    lab.keeper().record(&pinned).await.unwrap();
    lab.place(33000, 300, true).await;
    lab.settings(|settings| {
        settings.mode = KeepMode::Off;
        settings.budget_gib = 1;
    })
    .await
    .unwrap();

    let status = lab.look().await;

    assert_eq!(kept_builds(&status), [33000, 32000, 31000]);
    let pruned = lab.entries(AuditAction::BuildArchivePruned).await;
    assert_eq!(pruned.len(), 1);
    assert_eq!(pruned[0].details["build"], json!(30000));
    assert_eq!(pruned[0].details["budgetGib"], json!(1));
    let protected = |build: u32| {
        status
            .builds
            .iter()
            .find(|kept| kept.build == build)
            .unwrap()
            .protected
            .clone()
    };
    assert_eq!(protected(31000), [ArchiveProtection::NoLongerOffered]);
    assert_eq!(protected(32000), [ArchiveProtection::Pinned]);
    assert_eq!(protected(33000), []);
}

#[tokio::test]
async fn the_last_copy_of_a_build_cfx_re_no_longer_offers_goes_only_when_the_owner_says_so() {
    let lab = Lab::new(|_| Vec::new()).await;
    lab.place(31000, 10, false).await;
    lab.look().await;

    let refused = lab
        .archive
        .remove(&lab.owner, ServerProgram::FxServer, 31000, false)
        .await
        .unwrap_err();
    let removed = lab
        .archive
        .remove(&lab.owner, ServerProgram::FxServer, 31000, true)
        .await
        .unwrap();

    assert_eq!(refused.code(), Some(ErrorCode::ArchivedBuildProtected));
    assert_eq!(kept_builds(&removed), Vec::<u32>::new());
    let entries = lab.entries(AuditAction::ArchivedBuildRemoved).await;
    assert_eq!(
        entries[0].details,
        json!({ "program": "fxServer", "build": 31000, "bytes": 10 * MIB, "lastCopy": true })
    );
    assert!(
        !lab.keeper()
            .place(ServerProgram::FxServer, Platform::host(), 31000)
            .exists()
    );
}

#[tokio::test]
async fn a_pinned_build_stays_pinned_and_is_not_removed_until_it_is_let_go() {
    let lab = Lab::new(|server| vec![listed(server, 33000, false, false)]).await;
    lab.place(33000, 10, true).await;
    lab.look().await;

    lab.archive
        .pin(&lab.owner, ServerProgram::FxServer, 33000, true)
        .await
        .unwrap();
    let refused = lab
        .archive
        .remove(&lab.owner, ServerProgram::FxServer, 33000, true)
        .await
        .unwrap_err();

    assert_eq!(refused.code(), Some(ErrorCode::ArchivedBuildProtected));
    assert!(
        lab.keeper().scan().await.unwrap()[0].pinned,
        "the pin is in the record"
    );
    let pins = lab.entries(AuditAction::ArchivedBuildPinned).await;
    assert_eq!(pins[0].details["pinned"], json!(true));
}

#[tokio::test]
async fn the_settings_refuse_a_folder_of_observer_s_own_and_move_on_by_version() {
    let lab = Lab::new(|_| Vec::new()).await;
    let inside = lab.dir.path().join("data/elsewhere").display().to_string();
    let outside = lab.dir.path().join("builds").display().to_string();

    let refused = lab
        .settings(|settings| settings.folder = Some(inside))
        .await
        .unwrap_err();
    let saved = lab
        .settings(|settings| {
            settings.folder = Some(outside);
            settings.rate_mib = 20;
        })
        .await
        .unwrap();
    let stale = lab
        .archive
        .change_settings(
            &lab.owner,
            ArchiveSettingsChange {
                settings: ArchiveSettings::default(),
                version: None,
            },
        )
        .await
        .unwrap_err();

    assert_eq!(refused.code(), Some(ErrorCode::InvalidArchiveSettings));
    let Error::Refused(refusal) = &refused else {
        panic!("a refusal names its issues: {refused:?}");
    };
    assert_eq!(
        refusal.params["issues"][0]["field"],
        serde_json::to_value(ArchiveSettingsField::Folder).unwrap()
    );
    assert_eq!(saved.version, Some(1));
    assert!(saved.folder_pending, "a folder is taken when Observer starts");
    assert_eq!(stale.code(), Some(ErrorCode::Conflict));
    let changed = lab.entries(AuditAction::BuildArchiveSettingsChanged).await;
    assert_eq!(changed[0].details["rateMib"], json!({ "from": 5, "to": 20 }));
    let stored = lab
        .db
        .read(|conn| stored_settings::get(conn, SETTINGS_KEY))
        .await
        .unwrap();
    assert!(stored.is_some_and(|text| text.contains("\"rateMib\":20")));
}

/// A folder that does not exist yet, named past a link or a junction into the data folder, is
/// still in it: the part that exists is resolved before the rest is compared.
#[tokio::test]
async fn the_settings_refuse_a_folder_of_observer_s_own_named_past_a_link_before_it_exists() {
    let lab = Lab::new(|_| Vec::new()).await;
    let data = lab.dir.path().join("data");
    let link = lab.dir.path().join("link");
    fs::create_dir_all(&data).unwrap();
    observer_platform::test_support::folder_link(&link, &data);

    let refused = lab
        .settings(|settings| settings.folder = Some(link.join("elsewhere").display().to_string()))
        .await
        .unwrap_err();

    assert_eq!(refused.code(), Some(ErrorCode::InvalidArchiveSettings));
}

#[tokio::test]
async fn an_import_of_a_file_that_is_not_an_archive_is_refused_and_audited() {
    let lab = Lab::new(|_| Vec::new()).await;
    let file = lab.dir.path().join("notes.txt");
    fs::write(&file, b"not a build").unwrap();

    lab.archive
        .import(
            &lab.owner,
            ArchiveImport {
                program: ServerProgram::FxServer,
                build: 4752,
                path: file.display().to_string(),
            },
        )
        .await
        .unwrap();
    let status = lab.look().await;

    let archived = lab.entries(AuditAction::BuildArchived).await;
    assert_eq!(archived[0].outcome, Outcome::Failure);
    assert_eq!(archived[0].details["kind"], json!("import"));
    assert_eq!(archived[0].details["reason"], json!("notAnArchive"));
    assert_eq!(kept_builds(&status), Vec::<u32>::new());
}

#[tokio::test]
async fn a_download_under_way_stops_with_observer_and_its_end_is_audited() {
    let mut lab = Lab::new(|server| {
        vec![CatalogBuild {
            availability: Listed::Downloadable {
                url: server.url(&format!("/slow/{}", Platform::host().archive().file_name())),
                kind: Platform::host().archive(),
                size: Some(1024),
                sha256: None,
            },
            ..listed(server, 38787, false, true)
        }]
    })
    .await;
    lab.archive.look(&lab.owner).await.unwrap();
    let deadline = Instant::now() + WAIT;
    while lab.archive.status(true).job.is_none() {
        assert!(Instant::now() < deadline, "the download never started");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    lab.task.take().unwrap().close().await;

    let archived = lab.entries(AuditAction::BuildArchived).await;
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].outcome, Outcome::Failure);
    assert_eq!(archived[0].details["reason"], json!("interrupted"));
    let staging = lab.dir.path().join("data/build-archive/.staging");
    assert!(fs::read_dir(staging).map_or(true, |mut entries| entries.next().is_none()));
}
