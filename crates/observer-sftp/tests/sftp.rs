//! The SFTP server end to end: a real listener on loopback, a real database, a server folder in a
//! temporary directory, and `russh`'s own client.
// The helpers below are test code too, though not inside a `#[test]` function.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use observer_app::{Accounts, Clock, Features, FeaturesSetup, Files, PasswordCost, Servers};
use observer_domain::audit::AuditAction;
use observer_domain::edition::Edition;
use observer_domain::files::{Depth, Effect, Right, Rights, Rule};
use observer_domain::launch::{LaunchSettings, OneSync, StoredLaunch};
use observer_domain::permissions::Permissions;
use observer_store::files::{self as file_store, FileKeyRow};
use observer_store::scratch::Scratch;
use observer_store::users::{self, NewUser};
use observer_store::{Database, StoreError, launch};
use russh::keys::ssh_key::HashAlg;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg};
use russh_sftp::client::SftpSession;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

struct Lab {
    _dir: Scratch,
    root: std::path::PathBuf,
    db: Database,
    address: std::net::SocketAddr,
    stop: CancellationToken,
    serving: tokio::task::JoinHandle<std::io::Result<()>>,
    key: Arc<PrivateKey>,
    files: Files,
    servers: Servers,
    linus: i64,
}

struct Client;

// The trust check needs no I/O: the test's server is the one it started.
#[allow(clippy::unused_async_trait_impl)]
impl russh::client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

fn rule(effect: Effect, folder: &str, names: &[&str], rights: Rights) -> Rule {
    Rule {
        effect,
        folder: folder.to_owned(),
        depth: Depth::Tree,
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        rights,
        max_file_size: Some(1_000_000),
    }
}

/// `linus`, his group, his key, and the launch settings naming the server folder.
async fn seed(db: &Database, fingerprint: String, data_path: String) -> i64 {
    db.write(move |tx| {
        let now = jiff::Timestamp::now();
        let user = users::insert(
            tx,
            &NewUser {
                username: "linus",
                password_hash: "unused",
                is_owner: false,
                permissions: Permissions::NONE,
                must_change_password: false,
                password_expires_at: None,
                created_at: now,
                discord_id: None,
            },
        )?
        .unwrap();
        let rules = vec![
            rule(Effect::Allow, "resources", &[], Rights::FULL),
            rule(
                Effect::Deny,
                "",
                &["*.cfg"],
                Rights::of(&[Right::Read, Right::Modify]),
            ),
        ];
        let group = file_store::insert_group(tx, "default", "Developers", "", &rules, now)?.unwrap();
        let access = file_store::user_access_or_new(tx, user, now)?;
        file_store::set_access_groups(tx, access.id, &[group])?;
        file_store::insert_key(
            tx,
            &FileKeyRow {
                id: 0,
                access_id: access.id,
                algorithm: "ssh-ed25519".to_owned(),
                public_key: Vec::new(),
                fingerprint,
                comment: String::new(),
                created_at: now,
                expires_at: None,
                last_used_at: None,
                last_used_ip: None,
            },
        )?;
        launch::save(
            tx,
            "default",
            &StoredLaunch {
                settings: LaunchSettings {
                    edition: Edition::FivemLegacy,
                    data_path,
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
            },
            now,
        )?;
        Ok::<_, StoreError>(user)
    })
    .await
    .unwrap()
}

impl Lab {
    /// `linus` holds a group that edits `resources` but never a `*.cfg`, and one key.
    async fn new() -> Self {
        Self::serving(false).await
    }

    /// [`Lab::new`], with only the first server served while the `servers` feature, off in a new
    /// database, stays off.
    async fn first_server_only() -> Self {
        Self::serving(true).await
    }

    async fn serving(first_only: bool) -> Self {
        let dir = Scratch::new();
        let root = dir.path().join("server-data");
        std::fs::create_dir_all(root.join("resources/[maps]/harbour")).unwrap();
        std::fs::write(
            root.join("resources/[maps]/harbour/fxmanifest.lua"),
            "fx_version 'cerulean'",
        )
        .unwrap();
        std::fs::write(root.join("server.cfg"), "sv_licenseKey secret").unwrap();
        let db = dir.database().await;
        let clock = Clock::system();
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let servers = Servers::new(db.clone(), clock.clone());
        let mut files = Files::new(db.clone(), clock.clone(), accounts).with_servers(servers.clone());
        if first_only {
            let features = Features::load(FeaturesSetup {
                db: db.clone(),
                clock,
                host_off: std::collections::BTreeSet::new(),
                sftp: None,
                hub: None,
                data_dir: dir.path().join("observer-data"),
            })
            .await
            .unwrap();
            files = files.with_features(features);
        }

        let key =
            PrivateKey::new(KeypairData::Ed25519(Ed25519Keypair::from_seed(&[7; 32])), "linus").unwrap();
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        let data_path = root.to_string_lossy().into_owned();
        let linus = seed(&db, fingerprint, data_path).await;

        let host_key = observer_sftp::host_key(&files).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let stop = CancellationToken::new();
        let serving = tokio::spawn(observer_sftp::serve(
            listener,
            files.clone(),
            host_key,
            Vec::new(),
            stop.clone(),
        ));
        Self {
            _dir: dir,
            root,
            db,
            address,
            stop,
            serving,
            key: Arc::new(key),
            files,
            servers,
            linus,
        }
    }

    async fn connect(&self, login: &str, key: Arc<PrivateKey>) -> Option<SftpSession> {
        let config = Arc::new(russh::client::Config::default());
        let mut session = russh::client::connect(config, self.address, Client)
            .await
            .unwrap();
        let auth = session
            .authenticate_publickey(login, PrivateKeyWithHashAlg::new(key, None))
            .await
            .unwrap();
        if !auth.success() {
            return None;
        }
        let channel = session.channel_open_session().await.unwrap();
        channel.request_subsystem(true, "sftp").await.unwrap();
        Some(SftpSession::new(channel.into_stream()).await.unwrap())
    }

    /// Stops the server and waits for its sessions to end, which hold the server folder open.
    async fn close(self) {
        self.stop.cancel();
        self.serving.await.unwrap().unwrap();
    }

    async fn entries(&self, action: AuditAction) -> usize {
        let action = action.as_str();
        self.db
            .read(move |conn| {
                conn.query_row(
                    "SELECT count(*) FROM audit_log WHERE action = ?1",
                    [action],
                    |row| row.get::<_, i64>(0),
                )
                .map_err(StoreError::from)
            })
            .await
            .unwrap()
            .try_into()
            .unwrap()
    }
}

#[tokio::test]
async fn a_key_login_reads_writes_and_renames_within_its_rules_and_nothing_else() {
    let lab = Lab::new().await;
    let stranger =
        Arc::new(PrivateKey::new(KeypairData::Ed25519(Ed25519Keypair::from_seed(&[9; 32])), "eve").unwrap());
    assert!(lab.connect("linus", stranger).await.is_none());
    let sftp = lab.connect("linus", Arc::clone(&lab.key)).await.unwrap();

    let top: Vec<String> = sftp
        .read_dir("/")
        .await
        .unwrap()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(
        top,
        ["resources"],
        "server.cfg is denied and nothing else leads anywhere"
    );
    let manifest = sftp
        .read("/resources/[maps]/harbour/fxmanifest.lua")
        .await
        .unwrap();
    assert_eq!(manifest, b"fx_version 'cerulean'");
    assert!(sftp.read("/server.cfg").await.is_err());
    assert!(sftp.read("/../server.cfg").await.is_err());

    let mut upload = sftp.create("/resources/[maps]/harbour/client.lua").await.unwrap();
    upload.write_all(b"Citizen.Wait(0)").await.unwrap();
    upload.shutdown().await.unwrap();
    drop(upload);
    assert_eq!(
        std::fs::read_to_string(lab.root.join("resources/[maps]/harbour/client.lua")).unwrap(),
        "Citizen.Wait(0)"
    );
    let left: Vec<_> = std::fs::read_dir(lab.root.join("resources/[maps]/harbour"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        left.iter().all(|name| !name.starts_with(".observer-upload-")),
        "{left:?}"
    );

    sftp.rename(
        "/resources/[maps]/harbour/client.lua",
        "/resources/[maps]/harbour/main.lua",
    )
    .await
    .unwrap();
    assert!(lab.root.join("resources/[maps]/harbour/main.lua").exists());
    // Renaming into a name a deny covers is refused, so is writing outside the rules.
    assert!(
        sftp.rename(
            "/resources/[maps]/harbour/main.lua",
            "/resources/[maps]/harbour/main.cfg"
        )
        .await
        .is_err()
    );
    assert!(sftp.create("/server.cfg").await.is_err());
    assert!(sftp.create("/new.lua").await.is_err());
    assert_eq!(
        std::fs::read_to_string(lab.root.join("server.cfg")).unwrap(),
        "sv_licenseKey secret"
    );

    assert_eq!(lab.entries(AuditAction::FileWritten).await, 1);
    assert_eq!(lab.entries(AuditAction::FileRenamed).await, 1);
    lab.close().await;
}

#[tokio::test]
async fn a_stopped_server_returns_once_its_sessions_ended_and_their_uploads_are_gone() {
    let lab = Lab::new().await;
    let sftp = lab.connect("linus", Arc::clone(&lab.key)).await.unwrap();
    let mut upload = sftp.create("/resources/[maps]/harbour/client.lua").await.unwrap();
    upload.write_all(b"Citizen.Wait(").await.unwrap();
    upload.flush().await.unwrap();
    let folder = lab.root.join("resources/[maps]/harbour");
    let uploads = || {
        std::fs::read_dir(&folder)
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with(".observer-upload-")
            })
            .count()
    };
    assert_eq!(uploads(), 1, "the upload under way");

    lab.stop.cancel();
    lab.serving.await.unwrap().unwrap();

    assert_eq!(
        uploads(),
        0,
        "nothing of the session is left once the server returned"
    );
    assert!(!folder.join("client.lua").exists());
}

#[tokio::test]
async fn a_session_ends_as_soon_as_its_groups_are_taken_away() {
    let lab = Lab::new().await;
    let sftp = lab.connect("linus", Arc::clone(&lab.key)).await.unwrap();
    assert!(
        sftp.read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_ok()
    );
    let owner = observer_app::Caller {
        session_id: 0,
        user_id: 0,
        username: "ada".to_owned(),
        is_owner: true,
        permissions: Permissions::NONE,
        must_change_password: false,
        discord: false,
        reauthenticated_at: None,
        client: observer_app::Client {
            ip: "127.0.0.1".parse().unwrap(),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    };

    lab.files
        .set_user_groups(&owner, lab.linus, Vec::new(), None)
        .await
        .unwrap();

    let mut ended = false;
    for _ in 0..50 {
        if sftp
            .read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_err()
        {
            ended = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(ended, "the session still reads after its groups were taken away");
    assert!(lab.connect("linus", Arc::clone(&lab.key)).await.is_none());
    lab.close().await;
}

#[tokio::test]
async fn a_pipeline_uploads_with_the_key_observer_made_and_showed_once() {
    let lab = Lab::new().await;
    let owner = observer_app::Caller {
        session_id: 0,
        user_id: 0,
        username: "ada".to_owned(),
        is_owner: true,
        permissions: Permissions::NONE,
        must_change_password: false,
        discord: false,
        reauthenticated_at: None,
        client: observer_app::Client {
            ip: "127.0.0.1".parse().unwrap(),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    };
    let group = lab.files.groups("default").await.unwrap().remove(0);

    let created = lab
        .files
        .create_service(
            &owner,
            observer_domain::files::CreateServiceRequest {
                name: "deploy-main".to_owned(),
                groups: vec![group.row.id],
                networks: vec!["127.0.0.0/8".to_owned()],
                expires_in_days: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(created.login, "+deploy-main");
    assert!(created.access.keys[0].expires_at.is_some());
    let key = Arc::new(PrivateKey::from_openssh(&created.private_key).unwrap());

    let sftp = lab.connect("+deploy-main", key).await.unwrap();
    let mut upload = sftp.create("/resources/[maps]/harbour/stream.ytd").await.unwrap();
    upload.write_all(b"texture").await.unwrap();
    upload.shutdown().await.unwrap();
    drop(upload);
    assert_eq!(
        std::fs::read(lab.root.join("resources/[maps]/harbour/stream.ytd")).unwrap(),
        b"texture"
    );
    let actor: String = lab
        .db
        .read(|conn| {
            conn.query_row(
                "SELECT actor_kind || ' ' || actor_name FROM audit_log WHERE action = 'file_written'",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::from)
        })
        .await
        .unwrap();
    assert_eq!(actor, "service +deploy-main");
    lab.close().await;
}

#[tokio::test]
async fn a_refused_write_never_replaces_the_file_and_cfgs_and_folders_stay_put() {
    let lab = Lab::new().await;
    let sftp = lab.connect("linus", Arc::clone(&lab.key)).await.unwrap();
    let manifest = lab.root.join("resources/[maps]/harbour/fxmanifest.lua");

    // Past the rule's 1 MB, the write is refused and the close commits nothing.
    let mut upload = sftp
        .create("/resources/[maps]/harbour/fxmanifest.lua")
        .await
        .unwrap();
    let _ = upload.write_all(&vec![b'x'; 1_200_000]).await;
    let _ = upload.shutdown().await;
    drop(upload);
    assert_eq!(
        std::fs::read_to_string(&manifest).unwrap(),
        "fx_version 'cerulean'"
    );

    assert!(
        sftp.create("/resources/[maps]/harbour/permissions.cfg")
            .await
            .is_err()
    );
    assert!(sftp.rename("/resources/[maps]", "/resources/maps").await.is_err());
    assert!(lab.root.join("resources/[maps]/harbour").exists());
    let left: Vec<_> = std::fs::read_dir(lab.root.join("resources/[maps]/harbour"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, ["fxmanifest.lua"]);
    lab.close().await;
}

impl Lab {
    /// A second server, `test`, with a folder of its own and a group there that reaches all of it,
    /// which `linus` holds beside his group on the first server.
    async fn second_server(&self) -> std::path::PathBuf {
        let root = self.root.with_file_name("test-data");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("readme.txt"), "second").unwrap();
        std::fs::write(self.root.join("readme.txt"), "first").unwrap();
        let data_path = root.to_string_lossy().into_owned();
        let linus = self.linus;
        self.db
            .write(move |tx| {
                let now = jiff::Timestamp::now();
                observer_store::servers::insert(tx, "test", "Test", now)?.unwrap();
                let rules = vec![rule(Effect::Allow, "", &[], Rights::FULL)];
                let group = file_store::insert_group(tx, "test", "Testers", "", &rules, now)?.unwrap();
                let access = file_store::user_access_or_new(tx, linus, now)?;
                let mut held: Vec<i64> = file_store::access_groups(tx, access.id)?
                    .into_iter()
                    .map(|group| group.id)
                    .collect();
                held.push(group);
                file_store::set_access_groups(tx, access.id, &held)?;
                launch::save(
                    tx,
                    "test",
                    &StoredLaunch {
                        settings: LaunchSettings {
                            edition: Edition::FivemLegacy,
                            data_path,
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
                    },
                    now,
                )?;
                Ok::<_, StoreError>(())
            })
            .await
            .unwrap();
        root
    }

    async fn servers_of(&self, action: AuditAction) -> Vec<Option<String>> {
        let action = action.as_str();
        self.db
            .read(move |conn| {
                let mut statement =
                    conn.prepare("SELECT server FROM audit_log WHERE action = ?1 ORDER BY id")?;
                let rows = statement.query_map([action], |row| row.get::<_, Option<String>>(0))?;
                rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::from)
            })
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn an_access_with_groups_on_two_servers_reaches_each_folder_under_its_own_rules() {
    let lab = Lab::new().await;
    let test_root = lab.second_server().await;
    let sftp = lab.connect("linus", Arc::clone(&lab.key)).await.unwrap();

    let top: Vec<String> = sftp
        .read_dir("/")
        .await
        .unwrap()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(top, ["default", "test"], "a folder per server, named by its id");
    assert!(sftp.metadata("/").await.unwrap().is_dir());
    assert_eq!(
        sftp.read("/default/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .unwrap(),
        b"fx_version 'cerulean'"
    );
    assert!(
        sftp.read("/default/readme.txt").await.is_err(),
        "the group on the first server reaches its resources only"
    );
    assert_eq!(
        sftp.read("/test/readme.txt").await.unwrap(),
        b"second",
        "the group on the second server reaches all of it"
    );
    assert!(
        sftp.read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_err()
    );
    assert!(
        sftp.create("/notes.lua").await.is_err(),
        "nothing is written above the folders"
    );

    let mut upload = sftp.create("/test/notes.lua").await.unwrap();
    upload.write_all(b"-- notes").await.unwrap();
    upload.shutdown().await.unwrap();
    drop(upload);
    assert_eq!(
        std::fs::read_to_string(test_root.join("notes.lua")).unwrap(),
        "-- notes"
    );
    assert!(
        sftp.rename("/test/notes.lua", "/default/resources/[maps]/harbour/notes.lua")
            .await
            .is_err(),
        "a file never moves from one server's folder to another's"
    );
    assert!(test_root.join("notes.lua").exists());
    assert_eq!(
        lab.servers_of(AuditAction::FileWritten).await,
        [Some("test".to_owned())]
    );
    lab.close().await;
}

impl Lab {
    async fn connect_linus(&self) -> SftpSession {
        self.connect("linus", Arc::clone(&self.key)).await.unwrap()
    }

    /// The temporary uploads recorded, each with its server and the folder it is in.
    async fn uploads(&self) -> Vec<(String, String)> {
        self.db
            .read(|conn| {
                let mut statement = conn.prepare("SELECT server_id, root FROM file_uploads ORDER BY id")?;
                let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
                rows.collect::<Result<Vec<_>, _>>().map_err(StoreError::from)
            })
            .await
            .unwrap()
    }
}

async fn names(sftp: &SftpSession, path: &str) -> Vec<String> {
    sftp.read_dir(path)
        .await
        .unwrap()
        .map(|entry| entry.file_name())
        .collect()
}

#[tokio::test]
async fn nothing_is_made_renamed_or_removed_above_the_server_folders() {
    let lab = Lab::new().await;
    let test_root = lab.second_server().await;
    let sftp = lab.connect_linus().await;

    assert!(sftp.create("/notes.lua").await.is_err());
    assert!(sftp.create_dir("/staging").await.is_err());
    assert!(sftp.create_dir("/test").await.is_err());
    assert!(sftp.remove_dir("/test").await.is_err());
    assert!(sftp.remove_file("/test").await.is_err());
    assert!(sftp.rename("/test", "/renamed").await.is_err());
    assert!(sftp.rename("/default", "/test/default").await.is_err());

    assert_eq!(names(&sftp, "/").await, ["default", "test"]);
    assert!(test_root.join("readme.txt").exists());
    let above = test_root.parent().unwrap();
    for name in ["notes.lua", "staging", "renamed"] {
        assert!(!above.join(name).exists(), "{name} was made beside the folders");
    }
    lab.close().await;
}

#[tokio::test]
async fn a_file_never_moves_from_one_servers_folder_to_anothers() {
    let lab = Lab::new().await;
    let test_root = lab.second_server().await;
    let sftp = lab.connect_linus().await;

    let moved = sftp
        .rename("/test/readme.txt", "/default/resources/readme.txt")
        .await;
    let back = sftp
        .rename(
            "/default/resources/[maps]/harbour/fxmanifest.lua",
            "/test/fxmanifest.lua",
        )
        .await;

    assert!(moved.is_err());
    assert!(back.is_err());
    assert!(test_root.join("readme.txt").exists());
    assert!(!lab.root.join("resources/readme.txt").exists());
    assert!(!test_root.join("fxmanifest.lua").exists());
    assert_eq!(lab.entries(AuditAction::FileRenamed).await, 0);
    lab.close().await;
}

#[tokio::test]
async fn a_removed_server_leaves_the_root_and_the_folder_left_is_the_root_as_before() {
    let lab = Lab::new().await;
    lab.second_server().await;
    lab.db
        .write(|tx| observer_store::servers::delete(tx, "test"))
        .await
        .unwrap();

    let sftp = lab.connect_linus().await;

    assert_eq!(names(&sftp, "/").await, ["resources"]);
    assert!(
        sftp.read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_ok()
    );
    assert!(sftp.read("/test/readme.txt").await.is_err());
    lab.close().await;
}

#[tokio::test]
async fn with_the_servers_feature_off_a_login_sees_only_the_first_servers_folder_as_before() {
    let lab = Lab::first_server_only().await;
    lab.second_server().await;

    let sftp = lab.connect_linus().await;

    assert_eq!(names(&sftp, "/").await, ["resources"]);
    assert!(
        sftp.read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_ok()
    );
    assert!(sftp.read("/test/readme.txt").await.is_err());
    assert!(
        sftp.read("/default/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_err()
    );
    lab.close().await;
}

#[tokio::test]
async fn an_upload_cut_short_in_a_servers_folder_is_recorded_for_it_and_removed_with_the_session() {
    let lab = Lab::new().await;
    let test_root = lab.second_server().await;
    let sftp = lab.connect_linus().await;
    let mut upload = sftp.create("/test/big.bin").await.unwrap();
    upload.write_all(b"half of it").await.unwrap();
    upload.flush().await.unwrap();
    let temporary = || {
        std::fs::read_dir(&test_root)
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with(".observer-upload-")
            })
            .count()
    };
    let recorded = lab.uploads().await;
    let in_test = temporary();

    lab.stop.cancel();
    lab.serving.await.unwrap().unwrap();

    assert_eq!(
        recorded,
        [("test".to_owned(), test_root.to_string_lossy().into_owned())]
    );
    assert_eq!(in_test, 1);
    assert_eq!(temporary(), 0, "the session took its upload away as it ended");
    assert!(!test_root.join("big.bin").exists());
}

/// The owner, as the panel's routes hand them to the service.
fn owner() -> observer_app::Caller {
    observer_app::Caller {
        session_id: 0,
        user_id: 0,
        username: "ada".to_owned(),
        is_owner: true,
        permissions: Permissions::NONE,
        must_change_password: false,
        discord: false,
        reauthenticated_at: None,
        client: observer_app::Client {
            ip: "127.0.0.1".parse().unwrap(),
            user_agent: None,
        },
        server: None,
        access: observer_domain::access::Access::default(),
        hub: false,
    }
}

impl Lab {
    /// A pipeline holding the first server's group, from loopback, and its private key.
    async fn pipeline(&self) -> (observer_domain::files::ServiceAccess, Arc<PrivateKey>) {
        let group = self.files.groups("default").await.unwrap().remove(0);
        let created = self
            .files
            .create_service(
                &owner(),
                observer_domain::files::CreateServiceRequest {
                    name: "deploy".to_owned(),
                    groups: vec![group.row.id],
                    networks: vec!["127.0.0.0/8".to_owned()],
                    expires_in_days: None,
                },
            )
            .await
            .unwrap();
        let key = Arc::new(PrivateKey::from_openssh(&created.private_key).unwrap());
        (created.access, key)
    }

    /// Saves `pipeline` with `change` applied to its settings, as the owner.
    async fn change_pipeline(
        &self,
        pipeline: &observer_domain::files::ServiceAccess,
        change: impl FnOnce(&mut observer_domain::files::ServiceChange),
    ) -> observer_domain::files::ServiceAccess {
        let mut saved = observer_domain::files::ServiceChange {
            enabled: pipeline.enabled,
            groups: pipeline.groups.iter().map(|group| group.id).collect(),
            networks: pipeline.networks.clone(),
            expires_at: None,
            max_rate: pipeline.max_rate,
            daily_budget: pipeline.daily_budget,
            version: pipeline.version,
        };
        change(&mut saved);
        self.files
            .update_service(&owner(), pipeline.id, saved)
            .await
            .unwrap()
    }

    async fn change_settings(&self, change: impl FnOnce(&mut observer_domain::files::FileSettingsChange)) {
        let current = self.files.load_settings().await.unwrap();
        let mut saved = observer_domain::files::FileSettingsChange {
            max_rate: current.max_rate,
            disk_floor: current.disk_floor,
            max_pending: current.max_pending,
            max_pending_per_network: current.max_pending_per_network,
            version: current.version,
        };
        change(&mut saved);
        self.files.change_settings(&owner(), saved).await.unwrap();
    }
}

/// Whether `sftp` stops answering within a second.
async fn ends_soon(sftp: &SftpSession) -> bool {
    for _ in 0..50 {
        if sftp
            .read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_err()
        {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    false
}

#[tokio::test]
async fn a_turned_over_pipeline_key_logs_in_and_the_old_one_no_longer_does() {
    let lab = Lab::new().await;
    let (pipeline, old) = lab.pipeline().await;
    let before = lab.connect("+deploy", Arc::clone(&old)).await.unwrap();

    let turned = lab
        .files
        .rotate_service_key(
            &owner(),
            pipeline.id,
            observer_domain::files::RotateKeyRequest {
                expires_in_days: None,
            },
        )
        .await
        .unwrap();
    let new = Arc::new(PrivateKey::from_openssh(&turned.private_key).unwrap());

    assert!(ends_soon(&before).await, "the session of the old key still reads");
    assert!(lab.connect("+deploy", old).await.is_none());
    let after = lab.connect("+deploy", new).await.unwrap();
    assert!(
        after
            .read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_ok()
    );
    lab.close().await;
}

#[tokio::test]
async fn a_live_session_shows_what_it_read_and_ends_when_a_manager_closes_it() {
    let lab = Lab::new().await;
    let sftp = lab.connect_linus().await;
    let manifest = sftp
        .read("/resources/[maps]/harbour/fxmanifest.lua")
        .await
        .unwrap();

    let live = lab.files.sessions();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].login, "linus");
    assert_eq!(live[0].servers, ["default"]);
    assert_eq!(live[0].read.files, 1);
    assert_eq!(live[0].read.bytes, manifest.len() as u64);

    lab.files.close_session(&owner(), live[0].id).await.unwrap();
    assert!(ends_soon(&sftp).await, "the closed session still reads");
    for _ in 0..50 {
        if lab.entries(AuditAction::FileSessionClosed).await == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let closed: String = lab
        .db
        .read(|conn| {
            conn.query_row(
                "SELECT details FROM audit_log WHERE action = 'file_session_closed'",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::from)
        })
        .await
        .unwrap();
    let closed: serde_json::Value = serde_json::from_str(&closed).unwrap();
    assert_eq!(closed["read"]["bytes"], manifest.len());
    assert_eq!(lab.entries(AuditAction::FileSessionOpened).await, 1);
    assert_eq!(lab.entries(AuditAction::FileSessionDisconnected).await, 1);
    assert_eq!(lab.files.sessions(), []);
    assert!(
        lab.connect("linus", Arc::clone(&lab.key)).await.is_some(),
        "it may log in again"
    );
    lab.close().await;
}

#[tokio::test]
async fn a_session_ends_at_once_when_a_server_it_reaches_is_removed() {
    let lab = Lab::new().await;
    lab.second_server().await;
    let sftp = lab.connect_linus().await;
    assert_eq!(names(&sftp, "/").await, ["default", "test"]);

    lab.servers.remove(&owner(), "test").await.unwrap();

    let mut ended = false;
    for _ in 0..50 {
        if sftp
            .read("/default/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_err()
        {
            ended = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        ended,
        "the session reached the removed server's folder for another 15 s"
    );
    assert_eq!(names(&lab.connect_linus().await, "/").await, ["resources"]);
    lab.close().await;
}

#[tokio::test]
async fn an_upload_past_the_daily_budget_fails_and_the_next_is_refused() {
    let lab = Lab::new().await;
    let (pipeline, key) = lab.pipeline().await;
    lab.change_pipeline(&pipeline, |change| change.daily_budget = Some(1_000))
        .await;
    let sftp = lab.connect("+deploy", key).await.unwrap();

    let mut small = sftp.create("/resources/[maps]/harbour/a.ytd").await.unwrap();
    small.write_all(&[1; 600]).await.unwrap();
    small.shutdown().await.unwrap();
    drop(small);
    let mut large = sftp.create("/resources/[maps]/harbour/b.ytd").await.unwrap();
    let _ = large.write_all(&[2; 600]).await;
    let _ = large.shutdown().await;
    drop(large);

    let harbour = lab.root.join("resources/[maps]/harbour");
    assert_eq!(std::fs::read(harbour.join("a.ytd")).unwrap().len(), 600);
    assert!(
        !harbour.join("b.ytd").exists(),
        "1,200 bytes of 1,000 were committed"
    );
    assert!(sftp.create("/resources/[maps]/harbour/c.ytd").await.is_err());
    assert_eq!(lab.files.accesses().await.unwrap().services[0].budget_used, 1_200);
    lab.close().await;
}

#[tokio::test]
async fn an_access_rate_holds_its_reads_back_and_the_shared_rate_its_uploads() {
    let lab = Lab::new().await;
    std::fs::write(lab.root.join("resources/big.bin"), vec![0u8; 900_000]).unwrap();
    let (pipeline, key) = lab.pipeline().await;
    lab.change_pipeline(&pipeline, |change| change.max_rate = Some(300_000))
        .await;
    let sftp = lab.connect("+deploy", key).await.unwrap();
    let started = std::time::Instant::now();
    let read = sftp.read("/resources/big.bin").await.unwrap();
    let reading = started.elapsed();
    assert_eq!(read.len(), 900_000);
    assert!(
        reading >= std::time::Duration::from_millis(1_500),
        "900 kB at 300 kB/s took {reading:?}"
    );

    lab.change_settings(|change| change.max_rate = Some(300_000))
        .await;
    let linus = lab.connect_linus().await;
    let started = std::time::Instant::now();
    let mut upload = linus.create("/resources/upload.bin").await.unwrap();
    upload.write_all(&vec![3u8; 900_000]).await.unwrap();
    upload.shutdown().await.unwrap();
    drop(upload);
    let uploading = started.elapsed();
    assert!(
        uploading >= std::time::Duration::from_millis(1_500),
        "900 kB at 300 kB/s took {uploading:?}"
    );
    lab.close().await;
}

#[tokio::test]
async fn an_upload_that_would_leave_less_than_the_disk_floor_is_refused_audited() {
    let lab = Lab::new().await;
    lab.change_settings(|change| change.disk_floor = u64::MAX / 2)
        .await;
    let sftp = lab.connect_linus().await;

    assert!(sftp.create("/resources/[maps]/harbour/client.lua").await.is_err());
    assert!(!lab.root.join("resources/[maps]/harbour/client.lua").exists());
    let reason: String = lab
        .db
        .read(|conn| {
            conn.query_row(
                "SELECT details ->> 'reason' FROM audit_log WHERE action = 'file_refused'",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::from)
        })
        .await
        .unwrap();
    assert_eq!(reason, "diskFloor");
    lab.close().await;
}

#[tokio::test]
async fn connections_past_the_caps_before_login_are_closed_as_they_come() {
    use tokio::io::AsyncReadExt;

    let lab = Lab::new().await;
    lab.change_settings(|change| {
        change.max_pending = 2;
        change.max_pending_per_network = 1;
    })
    .await;
    let banner = |mut stream: tokio::net::TcpStream| async move {
        let mut first = [0u8; 4];
        let read = tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut first))
            .await
            .unwrap()
            .unwrap_or(0);
        (read, first, stream)
    };

    let waiting = tokio::net::TcpStream::connect(lab.address).await.unwrap();
    let (read, first, waiting) = banner(waiting).await;
    assert_eq!((read, &first), (4, b"SSH-"));
    let (read, _, _) = banner(tokio::net::TcpStream::connect(lab.address).await.unwrap()).await;
    assert_eq!(
        read, 0,
        "a second connection from the network that has not logged in yet is closed"
    );

    drop(waiting);
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let (read, first, _) = banner(tokio::net::TcpStream::connect(lab.address).await.unwrap()).await;
    assert_eq!((read, &first), (4, b"SSH-"));
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let logged_in = lab.connect_linus().await;
    drop(logged_in);
    lab.close().await;
}

#[tokio::test]
async fn idle_connections_filling_the_port_make_room_for_a_login_from_another_network() {
    use tokio::io::AsyncReadExt;

    let lab = Lab::new().await;
    lab.change_settings(|change| {
        change.max_pending = 2;
        change.max_pending_per_network = 2;
    })
    .await;
    // Another network than the login's: Windows and Linux answer on all of 127.0.0.0/8.
    let idle = || async {
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.2:0".parse().unwrap()).unwrap();
        let mut stream = socket.connect(lab.address).await.unwrap();
        let mut banner = [0u8; 4];
        stream.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-");
        stream
    };
    let mut oldest = idle().await;
    let _newest = idle().await;

    let sftp = lab.connect_linus().await;

    assert!(
        sftp.read("/resources/[maps]/harbour/fxmanifest.lua")
            .await
            .is_ok()
    );
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(std::time::Duration::from_secs(5), oldest.read_to_end(&mut rest)).await;
    assert!(
        closed.is_ok(),
        "the oldest idle connection was not closed to make room"
    );
    lab.close().await;
}

#[tokio::test]
async fn an_upload_grown_in_one_request_below_the_disk_floor_fails() {
    let lab = Lab::new().await;
    lab.change_settings(|change| change.disk_floor = 0).await;
    let sftp = lab.connect_linus().await;
    let upload = sftp.create("/resources/[maps]/harbour/client.lua").await.unwrap();
    lab.change_settings(|change| change.disk_floor = u64::MAX / 2)
        .await;

    let mut grown = russh_sftp::client::fs::Metadata::empty();
    grown.size = Some(500_000);
    let refused = upload.set_metadata(grown).await;

    assert!(refused.is_err(), "the upload grew below the disk floor");
    drop(upload);
    assert!(!lab.root.join("resources/[maps]/harbour/client.lua").exists());
    lab.close().await;
}
