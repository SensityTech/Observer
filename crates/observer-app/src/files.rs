//! File access: the groups of rules a server's files are reached by, and who holds them. The
//! SFTP server asks this service who may log in and what each session may do; the panel's routes
//! ask it to change both. Its commits share a gate with the server tools' writes.

use std::net::IpAddr;
use std::sync::Arc;

use observer_domain::audit::{ActorKind, AuditAction, Outcome};
use observer_domain::delegation::Account;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::features::Feature;
use observer_domain::files::{
    self, AccessChange, AccessHolder, AccessKey, CreateServiceRequest, CreatedServiceAccess, FileAccesses,
    FileGroup, FileGroupRequest, FileSession, FileSettings, FileSettingsChange, MyFileAccess, Reach,
    RotateKeyRequest, Rule, ServiceAccess, ServiceChange, UserAccess,
};
use observer_store::files::{self as store, FileAccessRow, FileGroupRow, FileKeyRow, HostKeyRow};
use observer_store::login_failures::FILES;
use observer_store::{Connection, Database, StoreError, launch, servers, settings, users};
use serde_json::{Value, json};
use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock, broadcast, watch};

use crate::audit::Record;
use crate::throttle;
use crate::{Accounts, Caller, Clock, Error, Features, Servers};

mod live;
#[cfg(test)]
mod service_tests;

pub use live::{Counts, LiveSession, Opened, Rate};
pub use observer_fxserver::bridge::{FileChangeKind, FolderChange};

const MAX_GROUP_NAME: usize = 64;
/// A deploy commits hundreds of files in a few seconds.
const FILE_CHANGES: usize = 8192;
const MAX_RULES: usize = 64;
/// The most keys one access holds.
const MAX_KEYS: usize = 10;
/// The key types accepted, by their label, with how their key data starts once base64-encoded:
/// the same name again. A plain label over a certificate's blob is refused before any parsing.
const KEY_TYPES: [(&str, &str); 3] = [
    ("ssh-ed25519", "AAAAC3NzaC1lZDI1NTE5"),
    ("ecdsa-sha2-nistp256", "AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY"),
    ("ecdsa-sha2-nistp384", "AAAAE2VjZHNhLXNoYTItbmlzdHAzODQ"),
];
const MAX_KEY_LINE: usize = 8 * 1024;
const MAX_KEY_COMMENT: usize = 255;
const MAX_SERVICE_NAME: usize = 32;
/// A pipeline key's life, by default and at most.
const SERVICE_KEY_DAYS: u32 = 90;
const MAX_SERVICE_KEY_DAYS: u32 = 365;
/// A row of SFTP login failures with no lock and no failure for this long is forgotten.
const FORGET_FAILURES_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);
/// The highest shared upload cap the settings take, in bytes per second (10 GB/s).
const MAX_SHARED_RATE: u64 = 10_000_000_000;
/// The Files settings, one `settings` row each.
const SETTING_MAX_RATE: &str = "files.max_rate";
const SETTING_DISK_FLOOR: &str = "files.disk_floor";
const SETTING_MAX_PENDING: &str = "files.max_pending";
const SETTING_MAX_PENDING_NETWORK: &str = "files.max_pending_network";
const SETTING_VERSION: &str = "files.version";

/// What a login came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    Granted(Grant),
    /// No such login, or not its key: never a failure.
    Refused,
    /// The key is the login's, but the access cannot log in now: counted toward the lock.
    Failed,
    Locked,
    /// No server its groups are on has a folder saved yet.
    NoServer,
}

/// A session's access, read once at its login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub access_id: i64,
    pub key_id: i64,
    /// The account's id; `None` for a pipeline.
    pub user_id: Option<i64>,
    /// The username as stored, or `+name` for a pipeline.
    pub login: String,
    /// Each server the access holds groups on, in the panel's order.
    pub sites: Vec<Site>,
    pub max_rate: Option<u64>,
    pub daily_budget: Option<u64>,
    /// The account's sign-in epoch at the login: signing out everywhere or a new password moves
    /// it, which ends the session.
    pub auth_epoch: Option<i64>,
}

/// A server a session reaches: its folder, and the rules of the groups the access holds on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub server: String,
    /// The server's data folder, as its launch settings hold it.
    pub root: String,
    /// The cfg FXServer is launched with, relative to `root`: where its exec chain starts.
    pub cfg_file: String,
    /// The other servers, sorted: no session reaches the folder of one through this one's, even when
    /// it lies inside, nor a file its cfg chain runs, even when they share a folder.
    pub others: Vec<OtherSite>,
    pub groups: Vec<(i64, Vec<Rule>)>,
}

/// Another server's data folder and the cfg it is launched with.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OtherSite {
    pub root: String,
    pub cfg_file: String,
}

#[derive(Clone)]
pub struct Files {
    db: Database,
    clock: Clock,
    accounts: Accounts,
    /// Whether the servers besides the first are served; every one when not given.
    features: Option<Features>,
    /// Bumped on every change to groups and accesses, so that live sessions check theirs again.
    changes: Arc<watch::Sender<()>>,
    gate: CommitGate,
    file_changes: broadcast::Sender<FileChange>,
    /// Whose additions, removals and folders end the sessions that reach them.
    servers: Option<Servers>,
    live: live::Registry,
    /// The Files settings in force, read from the state database by `load_settings`.
    settings: Arc<watch::Sender<FileSettings>>,
    /// The cap every upload shares.
    upload_rate: Arc<Rate>,
}

/// A change an SFTP session committed under a server folder, which the server's resources hear of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub server: String,
    /// The session's login.
    pub login: String,
    pub at: jiff::Timestamp,
    pub change: FolderChange,
}

/// What every SFTP commit under the server folder takes shared, and the server tools' writes take
/// exclusively: an upload, a rename or a removal never lands between a tool's check of a file and
/// its rename over it, and the tools never write over a commit under way. Commits wait while a tool
/// writes, which takes seconds at most.
#[derive(Debug, Clone, Default)]
pub struct CommitGate(Arc<RwLock<()>>);

impl CommitGate {
    /// For one SFTP commit: other commits pass beside it.
    pub async fn shared(&self) -> OwnedRwLockReadGuard<()> {
        Arc::clone(&self.0).read_owned().await
    }

    /// For a tool's writes: once every commit under way has landed, none starts until it is dropped.
    pub async fn exclusive(&self) -> OwnedRwLockWriteGuard<()> {
        Arc::clone(&self.0).write_owned().await
    }
}

/// A group with what it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub row: FileGroupRow,
    pub reach: Reach,
}

impl Files {
    pub fn new(db: Database, clock: Clock, accounts: Accounts) -> Self {
        Self {
            db,
            clock,
            accounts,
            features: None,
            changes: Arc::new(watch::Sender::new(())),
            gate: CommitGate::default(),
            file_changes: broadcast::Sender::new(FILE_CHANGES),
            servers: None,
            live: live::Registry::default(),
            settings: Arc::new(watch::Sender::new(FileSettings::default())),
            upload_rate: Arc::new(Rate::new(FileSettings::default().max_rate)),
        }
    }

    /// Ends the sessions of a server once it is removed or its folder moves, at once rather than at
    /// the next periodic check.
    #[must_use]
    pub fn with_servers(mut self, servers: Servers) -> Self {
        self.servers = Some(servers);
        self
    }

    /// Changes to the servers and their launch settings; nothing without `with_servers`.
    pub fn server_changes(&self) -> Option<(watch::Receiver<()>, watch::Receiver<()>)> {
        self.servers
            .as_ref()
            .map(|servers| (servers.registry_changes(), servers.launch_changes()))
    }

    /// Serves the servers besides the first only while `features` runs several servers.
    #[must_use]
    pub fn with_features(mut self, features: Features) -> Self {
        self.features = Some(features);
        self
    }

    /// Whether sessions reach the servers besides the first.
    fn several(&self) -> bool {
        self.features
            .as_ref()
            .is_none_or(|features| features.runs(Feature::Servers))
    }

    /// The gate SFTP commits take shared and the server tools' writes exclusively.
    pub fn commit_gate(&self) -> CommitGate {
        self.gate.clone()
    }

    /// Notes a change a session committed under `server`'s folder, for its resources to hear of.
    pub fn file_changed(&self, server: &str, login: &str, change: FolderChange) {
        let _ = self.file_changes.send(FileChange {
            server: server.to_owned(),
            login: login.to_owned(),
            at: self.clock.now(),
            change,
        });
    }

    /// The changes sessions commit, every server's.
    pub fn file_changes(&self) -> broadcast::Receiver<FileChange> {
        self.file_changes.subscribe()
    }

    /// Changes to groups and accesses, for the sessions they may end.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    /// The client network the pre-login caps count by: an IPv4 address, an IPv6 /64.
    pub fn network(ip: IpAddr) -> String {
        throttle::network(ip)
    }

    /// Reads the Files settings from the state database and puts them in force, unless a newer
    /// version is in force already.
    pub async fn load_settings(&self) -> Result<FileSettings, Error> {
        let loaded = self.settings().await?;
        self.apply(loaded);
        Ok(loaded)
    }

    /// The Files settings as stored, without putting them in force.
    pub async fn settings(&self) -> Result<FileSettings, Error> {
        Ok(self.db.read(load_settings).await?)
    }

    fn apply(&self, settings: FileSettings) {
        let applied = self.settings.send_if_modified(|current| {
            if settings.version < current.version {
                return false;
            }
            *current = settings;
            true
        });
        if applied {
            self.upload_rate.set(settings.max_rate);
        }
    }

    /// Asks every live session to end, as the SFTP server stops.
    pub fn end_sessions(&self) {
        self.live.end_all();
    }

    /// The Files settings in force, as they change.
    pub fn settings_watch(&self) -> watch::Receiver<FileSettings> {
        self.settings.subscribe()
    }

    /// The cap every upload shares.
    pub fn upload_rate(&self) -> Arc<Rate> {
        Arc::clone(&self.upload_rate)
    }

    /// Saves the Files settings at the version they were read at, audited with what changed. They
    /// apply at once: to the next write for the rate and the floor, to the next connection for the
    /// caps.
    pub async fn change_settings(
        &self,
        caller: &Caller,
        change: FileSettingsChange,
    ) -> Result<FileSettings, Error> {
        owner(caller)?;
        let invalid = |field: &str, max: u64| {
            Err(ApiError::new(ErrorCode::InvalidFileSettings)
                .with("field", field)
                .with("max", max)
                .into())
        };
        if change
            .max_rate
            .is_some_and(|rate| rate == 0 || rate > MAX_SHARED_RATE)
        {
            return invalid("maxRate", MAX_SHARED_RATE);
        }
        if change.max_pending == 0 || change.max_pending > FileSettings::MAX_PENDING {
            return invalid("maxPending", u64::from(FileSettings::MAX_PENDING));
        }
        if change.max_pending_per_network == 0 || change.max_pending_per_network > change.max_pending {
            return invalid("maxPendingPerNetwork", u64::from(change.max_pending));
        }
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::FileSettingsChanged);
        let saved = self
            .db
            .write(move |tx| {
                let before = load_settings(tx)?;
                if before.version != change.version {
                    return Err(ErrorCode::Conflict.into());
                }
                let after = FileSettings {
                    max_rate: change.max_rate,
                    disk_floor: change.disk_floor,
                    max_pending: change.max_pending,
                    max_pending_per_network: change.max_pending_per_network,
                    version: before.version + 1,
                };
                settings::set(tx, SETTING_MAX_RATE, &after.max_rate.unwrap_or(0).to_string())?;
                settings::set(tx, SETTING_DISK_FLOOR, &after.disk_floor.to_string())?;
                settings::set(tx, SETTING_MAX_PENDING, &after.max_pending.to_string())?;
                settings::set(
                    tx,
                    SETTING_MAX_PENDING_NETWORK,
                    &after.max_pending_per_network.to_string(),
                )?;
                settings::set(tx, SETTING_VERSION, &after.version.to_string())?;
                record
                    .details(json!({ "before": before, "after": after }))
                    .write(tx, now)?;
                Ok::<_, Error>(after)
            })
            .await?;
        self.apply(saved);
        Ok(saved)
    }

    /// Lists a session as live until what is returned drops. It shares its access's rate with the
    /// access's other sessions.
    pub fn open_session(&self, grant: &Grant, ip: IpAddr) -> LiveSession {
        self.live.open(
            Opened {
                access_id: grant.access_id,
                login: grant.login.clone(),
                pipeline: grant.user_id.is_none(),
                ip: ip.to_string(),
                servers: grant.sites.iter().map(|site| site.server.clone()).collect(),
                opened_at: self.clock.now(),
            },
            grant.max_rate,
        )
    }

    /// The SFTP sessions logged in now, oldest first.
    pub fn sessions(&self) -> Vec<FileSession> {
        self.live.list()
    }

    /// Ends a live session, audited. Its client may log in again: taking the access away is what
    /// keeps it out.
    pub async fn close_session(&self, caller: &Caller, id: u64) -> Result<(), Error> {
        let session = self.live.end(id).ok_or(ErrorCode::NotFound)?;
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::FileSessionDisconnected)
            .target(session.login.clone())
            .details(json!({
                "ip": session.ip,
                "servers": session.servers,
                "read": session.read,
                "written": session.written,
            }));
        self.db.write(move |tx| record.write(tx, now)).await?;
        Ok(())
    }

    /// Whether `access_id` may upload more today: always without a budget.
    pub async fn budget_left(&self, access_id: i64) -> Result<bool, Error> {
        let day = day(self.clock.now());
        Ok(self
            .db
            .read(move |conn| {
                let Some(access) = store::access(conn, access_id)? else {
                    return Ok::<_, StoreError>(false);
                };
                Ok(access.daily_budget.is_none_or(|budget| {
                    store::budget_used(conn, access_id, &day).is_ok_and(|used| used < budget)
                }))
            })
            .await?)
    }

    /// Counts `bytes` uploaded by `access_id` today; whether it stays within its budget.
    pub async fn spend(&self, access_id: i64, bytes: u64) -> Result<bool, Error> {
        let day = day(self.clock.now());
        Ok(self
            .db
            .write(move |tx| {
                let total = store::add_to_budget(tx, access_id, &day, bytes)?;
                let budget = store::access(tx, access_id)?.and_then(|access| access.daily_budget);
                Ok::<_, StoreError>(budget.is_none_or(|budget| total <= budget))
            })
            .await?)
    }

    /// Changes to accounts' sessions: a sign-out everywhere, a password changed or reset.
    pub fn account_changes(&self) -> watch::Receiver<()> {
        self.accounts.session_changes.subscribe()
    }

    /// The groups of `server`'s files.
    pub async fn groups(&self, server: &str) -> Result<Vec<Group>, Error> {
        let server = server.to_owned();
        let rows = self.db.read(move |conn| store::groups(conn, &server)).await?;
        Ok(rows.into_iter().map(group).collect())
    }

    /// Creates a group. Rules decide which parts of the host are reachable, so only the owner
    /// writes them.
    pub async fn create_group(
        &self,
        caller: &Caller,
        server: &str,
        name: String,
        description: String,
        rules: Vec<Rule>,
    ) -> Result<Group, Error> {
        owner(caller)?;
        check_group(&name, &rules)?;
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::FileGroupCreated).target(name.clone());
        let server = server.to_owned();
        let id = self
            .db
            .write(move |tx| {
                let id = store::insert_group(tx, &server, &name, &description, &rules, now)?
                    .ok_or(ErrorCode::NameTaken)?;
                record
                    .details(json!({ "rules": rules, "reach": files::reach(&rules) }))
                    .write(tx, now)?;
                Ok::<_, Error>(id)
            })
            .await?;
        self.changed();
        self.group(id).await
    }

    /// Saves group `id` of `server` as `change` says, at the version it was read at.
    pub async fn update_group(
        &self,
        caller: &Caller,
        server: &str,
        id: i64,
        change: FileGroupRequest,
    ) -> Result<Group, Error> {
        let FileGroupRequest {
            name,
            description,
            rules,
            version,
        } = change;
        let version = version.ok_or(ErrorCode::InvalidRequest)?;
        owner(caller)?;
        check_group(&name, &rules)?;
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::FileGroupChanged).target(name.clone());
        let server = server.to_owned();
        self.db
            .write(move |tx| {
                let before = store::group(tx, id)?
                    .filter(|group| group.server_id == server)
                    .ok_or(ErrorCode::NotFound)?;
                if name != before.name && store::groups(tx, &server)?.iter().any(|other| other.id != id && other.name.eq_ignore_ascii_case(&name)) {
                    return Err(ErrorCode::NameTaken.into());
                }
                if !store::update_group(tx, id, version, &name, &description, &rules, now)? {
                    return Err(ErrorCode::Conflict.into());
                }
                record
                    .details(json!({
                        "before": { "name": before.name, "rules": before.rules, "reach": files::reach(&before.rules) },
                        "after": { "name": name, "rules": rules, "reach": files::reach(&rules) },
                    }))
                    .write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await?;
        self.changed();
        self.group(id).await
    }

    pub async fn delete_group(&self, caller: &Caller, server: &str, id: i64) -> Result<(), Error> {
        owner(caller)?;
        let now = self.clock.now();
        let caller = caller.clone();
        let server = server.to_owned();
        self.db
            .write(move |tx| {
                let group = store::group(tx, id)?
                    .filter(|group| group.server_id == server)
                    .ok_or(ErrorCode::NotFound)?;
                store::delete_group(tx, id)?;
                Record::by(&caller, AuditAction::FileGroupDeleted)
                    .target(group.name)
                    .details(json!({ "rules": group.rules, "reach": files::reach(&group.rules) }))
                    .write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await?;
        self.changed();
        Ok(())
    }

    /// The groups an account holds, its access created empty the first time.
    pub async fn user_groups(&self, user_id: i64) -> Result<Vec<Group>, Error> {
        let rows = self
            .db
            .read(move |conn| match store::user_access(conn, user_id)? {
                Some(access) => store::access_groups(conn, access.id),
                None => Ok(Vec::new()),
            })
            .await?;
        Ok(rows.into_iter().map(group).collect())
    }

    /// Replaces the groups an account holds. A holder of `FILES_MANAGE` gives Read and Assets
    /// groups; a Code group, or a removal that lifts another group's denial, takes the owner.
    pub async fn set_user_groups(
        &self,
        caller: &Caller,
        user_id: i64,
        group_ids: Vec<i64>,
        previous: Option<Vec<i64>>,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::FileAccessChanged);
        let result = self
            .db
            .write(move |tx| {
                let user = users::get(tx, user_id)?.ok_or(ErrorCode::NotFound)?;
                let holder = AccessHolder {
                    user_id: user.id,
                    is_owner: user.is_owner,
                    permissions: crate::accounts::account(&user).effective(),
                };
                let access = store::user_access_or_new(tx, user_id, now)?;
                let before = store::access_groups(tx, access.id)?;
                if let Some(mut previous) = previous {
                    let mut held: Vec<i64> = before.iter().map(|group| group.id).collect();
                    previous.sort_unstable();
                    held.sort_unstable();
                    if previous != held {
                        return Err(ErrorCode::Conflict.into());
                    }
                }
                let mut after = Vec::with_capacity(group_ids.len());
                for id in &group_ids {
                    let group = store::group(tx, *id)?.ok_or(ErrorCode::NotFound)?;
                    if !after.iter().any(|kept: &FileGroupRow| kept.id == group.id) {
                        after.push(group);
                    }
                }
                let added: Vec<&FileGroupRow> = after
                    .iter()
                    .filter(|group| !before.iter().any(|old| old.id == group.id))
                    .collect();
                let removed: Vec<&FileGroupRow> = before
                    .iter()
                    .filter(|group| !after.iter().any(|new| new.id == group.id))
                    .collect();
                let kept: Vec<&[Rule]> = after.iter().map(|group| group.rules.as_slice()).collect();
                let lifts = removed
                    .iter()
                    .any(|group| files::lifts_denial(&group.rules, &kept));
                let change = if added.is_empty() && !lifts {
                    AccessChange::TakeAway
                } else {
                    AccessChange::Give
                };
                files::may_manage(&editor, Some(&holder), change)?;
                if !editor.is_owner
                    && (lifts
                        || added
                            .iter()
                            .any(|group| files::reach(&group.rules) == Reach::Code))
                {
                    return Err(ErrorCode::OwnerOnly.into());
                }
                let ids: Vec<i64> = after.iter().map(|group| group.id).collect();
                store::set_access_groups(tx, access.id, &ids)?;
                record
                    .target(user.username)
                    .details(json!({
                        "groupsAdded": added.iter().map(|group| &group.name).collect::<Vec<_>>(),
                        "groupsRemoved": removed.iter().map(|group| &group.name).collect::<Vec<_>>(),
                    }))
                    .write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await;
        match result {
            Ok(()) => {
                self.changed();
                Ok(())
            }
            Err(error) => self.audit_refusal(caller, user_id, error).await,
        }
    }

    /// The account's access, if it has one.
    pub async fn user_access(&self, user_id: i64) -> Result<Option<FileAccessRow>, Error> {
        Ok(self
            .db
            .read(move |conn| store::user_access(conn, user_id))
            .await?)
    }

    /// Whether `fingerprint` is one of the keys of the access `login` names. An offered key that is
    /// not is never a failure: clients offer every key they hold.
    pub async fn key_registered(&self, login: String, fingerprint: String) -> Result<bool, Error> {
        Ok(self
            .db
            .read(move |conn| {
                Ok::<_, StoreError>(match access_for_login(conn, &login)? {
                    Some((access, _)) => store::key(conn, access.id, &fingerprint)?.is_some(),
                    None => false,
                })
            })
            .await?)
    }

    /// Checks a login whose signature the SSH layer verified. A key registered to the login on an
    /// access that cannot log in now counts as a failure toward the pair's lock; anything else
    /// that refuses is not a failure.
    pub async fn login(&self, login: String, fingerprint: String, ip: IpAddr) -> Result<Login, Error> {
        let now = self.clock.now();
        let network = throttle::network(ip);
        let several = self.several();
        self.db
            .write(move |tx| {
                if let Some(row) = FILES.get(tx, &login, &network)?
                    && throttle::locked_for(&row, now).is_some()
                {
                    return Ok(Login::Locked);
                }
                let Some((access, user)) = access_for_login(tx, &login)? else {
                    return Ok(Login::Refused);
                };
                let Some(key) = store::key(tx, access.id, &fingerprint)? else {
                    return Ok(Login::Refused);
                };
                let groups = store::access_groups(tx, access.id)?;
                let usable = access.enabled
                    && access.expires_at.is_none_or(|end| end > now)
                    && key.expires_at.is_none_or(|end| end > now)
                    && !groups.is_empty()
                    && files::network_allows(&access.networks, ip)
                    && user.as_ref().is_none_or(|user| !user.must_change_password);
                if !usable {
                    let row = FILES.get(tx, &login, &network)?;
                    let (row, closed) = throttle::record_failure(row, &login, &network, now);
                    if let Some(failures) = closed {
                        Record::file_login_failures(&failures).write(tx, now)?;
                    }
                    FILES.save(tx, &row)?;
                    return Ok(Login::Failed);
                }
                let sites = sites(tx, &groups, several)?;
                if sites.is_empty() {
                    return Ok(Login::NoServer);
                }
                store::record_login(tx, access.id, key.id, &ip.to_string(), now)?;
                let epoch = user.as_ref().map(|user| user.auth_epoch);
                Ok::<_, Error>(Login::Granted(Grant {
                    access_id: access.id,
                    key_id: key.id,
                    user_id: user.as_ref().map(|user| user.id),

                    login: user.map_or_else(|| login.clone(), |user| user.username),
                    sites,
                    max_rate: access.max_rate,
                    daily_budget: access.daily_budget,
                    auth_epoch: epoch,
                }))
            })
            .await
    }

    /// Upkeep, run every minute: closed windows of failed SFTP logins go to the audit log, and
    /// quiet rows are forgotten.
    pub async fn sweep(&self) -> Result<(), Error> {
        let now = self.clock.now();
        self.db
            .write(move |tx| {
                for mut row in FILES.unaudited_since_before(tx, now - throttle::WINDOW)? {
                    if let Some(failures) = throttle::take_unaudited(&mut row) {
                        Record::file_login_failures(&failures).write(tx, now)?;
                        FILES.save(tx, &row)?;
                    }
                }
                FILES.delete_quiet(tx, now - FORGET_FAILURES_AFTER, now)?;
                store::trim_budget(tx, &day(now))?;
                Ok::<_, Error>(())
            })
            .await
    }

    pub async fn host_key(&self) -> Result<Option<HostKeyRow>, Error> {
        Ok(self.db.read(store::host_key).await?)
    }

    /// Stores the SFTP server's key at its first start, and audits it. Returns the key in force,
    /// which is another start's when one stored a key first.
    pub async fn store_host_key(&self, key: HostKeyRow) -> Result<HostKeyRow, Error> {
        let now = self.clock.now();
        self.db
            .write(move |tx| {
                if store::insert_host_key(tx, &key)? {
                    Record::operator(ActorKind::System, AuditAction::FileHostKeyCreated)
                        .details(json!({ "fingerprint": key.fingerprint }))
                        .write(tx, now)?;
                    return Ok(key);
                }
                store::host_key(tx)?.ok_or_else(|| StoreError::Sqlite(rusqlite_missing()).into())
            })
            .await
    }

    /// Records a temporary upload file in `site`'s folder before it is created, so that a crash
    /// leaves nothing behind the next start does not remove.
    pub async fn record_upload(&self, site: &Site, folder: String, name: String) -> Result<i64, Error> {
        let now = self.clock.now();
        let (server, root) = (site.server.clone(), site.root.clone());
        Ok(self
            .db
            .write(move |tx| store::record_upload(tx, &server, &root, &folder, &name, now))
            .await?)
    }

    pub async fn forget_upload(&self, id: i64) -> Result<(), Error> {
        Ok(self.db.write(move |tx| store::forget_upload(tx, id)).await?)
    }

    /// The temporary files a crash may have left, for the start's sweep.
    pub async fn uploads(&self) -> Result<Vec<store::UploadRow>, Error> {
        Ok(self.db.read(store::uploads).await?)
    }

    /// Writes one audit entry for what a session did or was refused in `server`'s folder, or above
    /// the folders of several when `None`.
    #[expect(
        clippy::too_many_arguments,
        reason = "one audit entry, every part of it named"
    )]
    pub async fn record_session(
        &self,
        grant: &Grant,
        server: Option<&str>,
        ip: String,
        action: AuditAction,
        outcome: Outcome,
        target: String,
        details: Value,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        let mut record = Record::file_session(grant.user_id, grant.access_id, &grant.login, &ip, action)
            .outcome(outcome)
            .target(target)
            .details(details);
        if let Some(server) = server {
            record = record.on(server);
        }
        Ok(self.db.write(move |tx| record.write(tx, now)).await?)
    }

    /// Whether a session may go on as it logged in: the same access, key, groups and folders,
    /// still usable. Any change ends the session rather than changing its rights mid-transfer.
    pub async fn still_granted(&self, grant: &Grant, ip: IpAddr) -> Result<bool, Error> {
        let now = self.clock.now();
        let grant = grant.clone();
        let several = self.several();
        Ok(self
            .db
            .read(move |conn| {
                let Some(access) = store::access(conn, grant.access_id)? else {
                    return Ok::<_, StoreError>(false);
                };
                let Some(key) = store::keys(conn, access.id)?
                    .into_iter()
                    .find(|key| key.id == grant.key_id)
                else {
                    return Ok(false);
                };
                let sites = sites(conn, &store::access_groups(conn, access.id)?, several)?;
                let user_usable = match access.user_id {
                    Some(id) => users::get(conn, id)?.is_some_and(|user| {
                        !user.must_change_password && Some(user.auth_epoch) == grant.auth_epoch
                    }),
                    None => true,
                };
                Ok(access.enabled
                    && access.expires_at.is_none_or(|end| end > now)
                    && key.expires_at.is_none_or(|end| end > now)
                    && files::network_allows(&access.networks, ip)
                    && user_usable
                    && sites == grant.sites)
            })
            .await?)
    }

    /// Every account and every pipeline, for a manager of file access.
    pub async fn accesses(&self) -> Result<FileAccesses, Error> {
        let today = day(self.clock.now());
        Ok(self
            .db
            .read(move |conn| {
                let mut people = Vec::new();
                for user in users::list(conn)? {
                    let (groups, keys) = match store::user_access(conn, user.id)? {
                        Some(access) => (
                            store::access_groups(conn, access.id)?
                                .into_iter()
                                .map(|group| group.id)
                                .collect(),
                            store::keys(conn, access.id)?.len(),
                        ),
                        None => (Vec::new(), 0),
                    };
                    people.push(UserAccess {
                        user_id: user.id,
                        username: user.username,
                        is_owner: user.is_owner,
                        groups,
                        keys,
                        last_login_at: None,
                    });
                }
                let mut services = Vec::new();
                for access in store::accesses(conn)?
                    .into_iter()
                    .filter(|access| access.service_name.is_some())
                {
                    services.push(service_access(conn, access, &today)?);
                }
                Ok::<_, StoreError>(FileAccesses {
                    users: people,
                    services,
                })
            })
            .await?)
    }

    /// Creates a pipeline with a key pair of Observer's making. The private key leaves only in
    /// the answer; Observer keeps the public half, which expires.
    pub async fn create_service(
        &self,
        caller: &Caller,
        request: CreateServiceRequest,
    ) -> Result<CreatedServiceAccess, Error> {
        owner(caller)?;
        let name = request.name.trim().to_owned();
        if name.is_empty()
            || name.len() > MAX_SERVICE_NAME
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(ApiError::new(ErrorCode::InvalidAccess)
                .with("field", "name")
                .into());
        }
        check_networks(&request.networks)?;
        let days = key_days(request.expires_in_days)?;
        let (private_text, public) = pipeline_key(&name)?;
        let now = self.clock.now();
        let expires_at = now + jiff::SignedDuration::from_hours(24 * i64::from(days));
        let record = Record::by(caller, AuditAction::ServiceAccessCreated).target(format!("+{name}"));
        let networks = request.networks.clone();
        let group_ids = request.groups.clone();
        let access = self
            .db
            .write(move |tx| {
                let row = FileAccessRow {
                    id: 0,
                    user_id: None,
                    service_name: Some(name.clone()),
                    enabled: true,
                    expires_at: None,
                    networks,
                    daily_budget: None,
                    max_rate: None,
                    version: 1,
                    created_at: now,
                    last_login_at: None,
                    last_login_ip: None,
                };
                let id = store::insert_service(tx, &row)?.ok_or(ErrorCode::NameTaken)?;
                let mut names = Vec::new();
                for group_id in &group_ids {
                    names.push(store::group(tx, *group_id)?.ok_or(ErrorCode::NotFound)?.name);
                }
                store::set_access_groups(tx, id, &group_ids)?;
                let key = key_row(id, &name, &public, now, expires_at)?;
                store::insert_key(tx, &key)?;
                record
                    .details(json!({
                        "groups": names,
                        "networks": row.networks,
                        "fingerprint": key.fingerprint,
                        "expiresAt": expires_at,
                    }))
                    .write(tx, now)?;
                let access = store::access(tx, id)?.ok_or(ErrorCode::NotFound)?;
                Ok::<_, Error>(service_access(tx, access, &day(now))?)
            })
            .await?;
        self.changed();
        Ok(CreatedServiceAccess {
            login: format!("+{}", access.name),
            access,
            private_key: private_text,
        })
    }

    /// Deletes a pipeline: taking access away, which any manager of file access may.
    pub async fn delete_service(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::ServiceAccessDeleted);
        self.db
            .write(move |tx| {
                let access = store::access(tx, id)?.ok_or(ErrorCode::NotFound)?;
                let name = access.service_name.ok_or(ErrorCode::NotFound)?;
                store::delete_access(tx, id)?;
                record.target(format!("+{name}")).write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await?;
        self.live.end_access(id);
        self.changed();
        Ok(())
    }

    /// Saves a pipeline's settings at the version they were read at. Taking away is any
    /// manager's; giving the pipeline more than it had (enabled again, a group, a wider network, a
    /// higher cap, a later end) is the owner's.
    pub async fn update_service(
        &self,
        caller: &Caller,
        id: i64,
        change: ServiceChange,
    ) -> Result<ServiceAccess, Error> {
        let now = self.clock.now();
        check_service_change(&change, now)?;
        let editor = caller.account();
        let record = Record::by(caller, AuditAction::ServiceAccessChanged);
        let max_rate = change.max_rate;
        let result = self
            .db
            .write(move |tx| {
                let before = store::access(tx, id)?
                    .filter(|access| access.service_name.is_some())
                    .ok_or(ErrorCode::NotFound)?;
                if before.version != change.version {
                    return Err(ErrorCode::Conflict.into());
                }
                let name = before.service_name.clone().unwrap_or_default();
                let held = store::access_groups(tx, id)?;
                let mut after: Vec<FileGroupRow> = Vec::with_capacity(change.groups.len());
                for group_id in &change.groups {
                    let group = store::group(tx, *group_id)?.ok_or(ErrorCode::NotFound)?;
                    if !after.iter().any(|kept| kept.id == group.id) {
                        after.push(group);
                    }
                }
                let added: Vec<&FileGroupRow> = after
                    .iter()
                    .filter(|group| !held.iter().any(|old| old.id == group.id))
                    .collect();
                let removed: Vec<&FileGroupRow> = held
                    .iter()
                    .filter(|group| !after.iter().any(|new| new.id == group.id))
                    .collect();
                let keys = store::keys(tx, id)?;
                files::may_manage(&editor, None, service_change(&before, &change, &added, &removed, &after, &keys))?;
                let saved = FileAccessRow {
                    enabled: change.enabled,
                    networks: change.networks.clone(),
                    max_rate: change.max_rate,
                    daily_budget: change.daily_budget,
                    ..before.clone()
                };
                if !store::update_access(tx, &saved)? {
                    return Err(ErrorCode::Conflict.into());
                }
                let ids: Vec<i64> = after.iter().map(|group| group.id).collect();
                store::set_access_groups(tx, id, &ids)?;
                if let Some(at) = change.expires_at {
                    for key in &keys {
                        store::set_key_expiry(tx, key.id, at)?;
                    }
                }
                record
                    .target(format!("+{name}"))
                    .details(json!({
                        "before": {
                            "enabled": before.enabled,
                            "networks": before.networks,
                            "maxRate": before.max_rate,
                            "dailyBudget": before.daily_budget,
                            "expiresAt": keys.iter().find_map(|key| key.expires_at),
                        },
                        "after": {
                            "enabled": change.enabled,
                            "networks": change.networks,
                            "maxRate": change.max_rate,
                            "dailyBudget": change.daily_budget,
                            "expiresAt": change.expires_at.or_else(|| keys.iter().find_map(|key| key.expires_at)),
                        },
                        "groupsAdded": added.iter().map(|group| &group.name).collect::<Vec<_>>(),
                        "groupsRemoved": removed.iter().map(|group| &group.name).collect::<Vec<_>>(),
                    }))
                    .write(tx, now)?;
                let access = store::access(tx, id)?.ok_or(ErrorCode::NotFound)?;
                Ok::<_, Error>(service_access(tx, access, &day(now))?)
            })
            .await;
        match result {
            Ok(access) => {
                self.live.set_rate(id, max_rate);
                self.changed();
                Ok(access)
            }
            Err(error) => {
                self.audit_service_refusal(caller, id, AuditAction::ServiceAccessChanged, error)
                    .await
            }
        }
    }

    /// Gives a pipeline a new key pair, its old keys revoked at once: the owner's, as making one is.
    /// The private key leaves only in the answer.
    pub async fn rotate_service_key(
        &self,
        caller: &Caller,
        id: i64,
        request: RotateKeyRequest,
    ) -> Result<CreatedServiceAccess, Error> {
        if let Err(error) = owner(caller) {
            return self
                .audit_service_refusal(caller, id, AuditAction::ServiceAccessChanged, error)
                .await;
        }
        let days = key_days(request.expires_in_days)?;
        let now = self.clock.now();
        let expires_at = now + jiff::SignedDuration::from_hours(24 * i64::from(days));
        let record = Record::by(caller, AuditAction::ServiceAccessChanged);
        let (private_text, access) = self
            .db
            .write(move |tx| {
                let access = store::access(tx, id)?
                    .filter(|access| access.service_name.is_some())
                    .ok_or(ErrorCode::NotFound)?;
                let name = access.service_name.clone().unwrap_or_default();
                let (private_text, public) = pipeline_key(&name)?;
                let revoked = store::delete_keys(tx, id)?;
                let key = key_row(id, &name, &public, now, expires_at)?;
                store::insert_key(tx, &key)?;
                record
                    .target(format!("+{name}"))
                    .details(json!({
                        "keyRotated": {
                            "revoked": revoked.iter().map(|key| &key.fingerprint).collect::<Vec<_>>(),
                            "fingerprint": key.fingerprint,
                            "expiresAt": expires_at,
                        },
                    }))
                    .write(tx, now)?;
                Ok::<_, Error>((private_text, service_access(tx, access, &day(now))?))
            })
            .await?;
        self.live.end_access(id);
        self.changed();
        Ok(CreatedServiceAccess {
            login: format!("+{}", access.name),
            access,
            private_key: private_text,
        })
    }

    /// Revokes a pipeline's keys, which keeps it from logging in until a new key is made: taking
    /// away, so any manager's, and answered while SFTP is off.
    pub async fn revoke_service_key(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let now = self.clock.now();
        let record = Record::by(caller, AuditAction::ServiceAccessChanged);
        self.db
            .write(move |tx| {
                let access = store::access(tx, id)?
                    .filter(|access| access.service_name.is_some())
                    .ok_or(ErrorCode::NotFound)?;
                let revoked = store::delete_keys(tx, id)?;
                record
                    .target(format!("+{}", access.service_name.unwrap_or_default()))
                    .details(json!({
                        "keyRevoked": revoked.iter().map(|key| &key.fingerprint).collect::<Vec<_>>(),
                    }))
                    .write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await?;
        self.live.end_access(id);
        self.changed();
        Ok(())
    }

    /// The signed-in account's login, keys and groups.
    pub async fn my_access(&self, caller: &Caller) -> Result<MyFileAccess, Error> {
        let user_id = caller.user_id;
        let several = self.several();
        let (keys, groups, sites) = self
            .db
            .read(move |conn| match store::user_access(conn, user_id)? {
                Some(access) => {
                    let groups = store::access_groups(conn, access.id)?;
                    let sites = sites(conn, &groups, several)?;
                    Ok::<_, StoreError>((store::keys(conn, access.id)?, groups, sites))
                }
                None => Ok((Vec::new(), Vec::new(), Vec::new())),
            })
            .await?;
        let folders = if sites.len() > 1 {
            sites.into_iter().map(|site| site.server).collect()
        } else {
            Vec::new()
        };
        Ok(MyFileAccess {
            login: caller.username.clone(),
            keys: keys.into_iter().map(access_key).collect(),
            groups: groups.into_iter().map(|row| file_group(group(row))).collect(),
            folders,
            running: self
                .features
                .as_ref()
                .is_none_or(|features| features.runs(Feature::Sftp)),
        })
    }

    /// Registers a key to the signed-in account. Only its holder adds one: a key someone else
    /// added could log in as them.
    pub async fn add_own_key(&self, caller: &Caller, line: &str) -> Result<AccessKey, Error> {
        let parsed = parse_key(line)?;
        let now = self.clock.now();
        let user_id = caller.user_id;
        let record = Record::by(caller, AuditAction::FileKeyAdded).target(caller.username.clone());
        let key = self
            .db
            .write(move |tx| {
                let access = store::user_access_or_new(tx, user_id, now)?;
                if store::keys(tx, access.id)?.len() >= MAX_KEYS {
                    return Err(ApiError::new(ErrorCode::TooManyKeys).with("max", MAX_KEYS).into());
                }
                let mut key = FileKeyRow {
                    id: 0,
                    access_id: access.id,
                    algorithm: parsed.algorithm,
                    public_key: parsed.blob,
                    fingerprint: parsed.fingerprint,
                    comment: parsed.comment,
                    created_at: now,
                    expires_at: None,
                    last_used_at: None,
                    last_used_ip: None,
                };
                key.id = store::insert_key(tx, &key)?.ok_or(ErrorCode::KeyInUse)?;
                record
                    .details(json!({ "fingerprint": key.fingerprint, "algorithm": key.algorithm, "comment": key.comment }))
                    .write(tx, now)?;
                Ok::<_, Error>(key)
            })
            .await?;
        self.changed();
        Ok(access_key(key))
    }

    pub async fn remove_own_key(&self, caller: &Caller, key_id: i64) -> Result<(), Error> {
        let now = self.clock.now();
        let user_id = caller.user_id;
        let record = Record::by(caller, AuditAction::FileKeyRemoved).target(caller.username.clone());
        self.db
            .write(move |tx| {
                let access = store::user_access(tx, user_id)?.ok_or(ErrorCode::NotFound)?;
                let key = store::delete_key(tx, access.id, key_id)?.ok_or(ErrorCode::NotFound)?;
                record
                    .details(json!({ "fingerprint": key.fingerprint, "algorithm": key.algorithm, "comment": key.comment }))
                    .write(tx, now)?;
                Ok::<_, Error>(())
            })
            .await?;
        self.changed();
        Ok(())
    }

    async fn group(&self, id: i64) -> Result<Group, Error> {
        let row = self.db.read(move |conn| store::group(conn, id)).await?;
        row.map(group).ok_or_else(|| ErrorCode::NotFound.into())
    }

    fn changed(&self) {
        self.changes.send_replace(());
    }

    /// Passes a refusal through, after auditing it when the delegation or the owner's rules
    /// refused it.
    async fn audit_refusal<T>(&self, caller: &Caller, user_id: i64, error: Error) -> Result<T, Error> {
        let Error::Refused(refusal) = &error else {
            return Err(error);
        };
        if !matches!(
            refusal.code,
            ErrorCode::SelfEdit | ErrorCode::OwnerProtected | ErrorCode::Hierarchy | ErrorCode::OwnerOnly
        ) {
            return Err(error);
        }
        let name = self
            .db
            .read(move |conn| users::get(conn, user_id))
            .await?
            .map(|user| user.username);
        let mut details = refusal.params.clone();
        details.insert("attempted".to_owned(), json!(AuditAction::FileAccessChanged));
        details.insert("refusal".to_owned(), json!(refusal.code));
        details.insert("userId".to_owned(), json!(user_id));
        let mut record = Record::by(caller, AuditAction::PermissionDenied)
            .outcome(Outcome::Denied)
            .details(Value::Object(details));
        if let Some(name) = name {
            record = record.target(name);
        }
        self.accounts
            .record_denial(caller, format!("file_access_changed {user_id}"), record)
            .await?;
        Err(error)
    }

    /// Passes a refusal through, after auditing it when only the owner may make the change.
    async fn audit_service_refusal<T>(
        &self,
        caller: &Caller,
        id: i64,
        attempted: AuditAction,
        error: Error,
    ) -> Result<T, Error> {
        let Error::Refused(refusal) = &error else {
            return Err(error);
        };
        if refusal.code != ErrorCode::OwnerOnly {
            return Err(error);
        }
        let name = self
            .db
            .read(move |conn| store::access(conn, id))
            .await?
            .and_then(|access| access.service_name);
        let mut record = Record::by(caller, AuditAction::PermissionDenied)
            .outcome(Outcome::Denied)
            .details(json!({ "attempted": attempted, "refusal": refusal.code, "serviceId": id }));
        if let Some(name) = name {
            record = record.target(format!("+{name}"));
        }
        self.accounts
            .record_denial(caller, format!("service_access_changed {id}"), record)
            .await?;
        Err(error)
    }
}

/// Whether `editor` may reset the password of `user_id`, given what its file access reaches: a
/// reset hands the account over, so an access holding a Code group takes the owner, and one
/// holding any group takes `FILES_MANAGE` as well.
/// The servers `groups` are on, in the panel's order, each with its folder and the rules of
/// its groups; the first one alone unless `several`. A server whose folder is not saved yet is
/// left out.
fn sites(conn: &Connection, groups: &[FileGroupRow], several: bool) -> Result<Vec<Site>, StoreError> {
    let servers = servers::list(conn)?;
    let mut folders = Vec::new();
    for server in &servers {
        if let Some(launch) = launch::get(conn, &server.id)? {
            let other = OtherSite {
                root: launch.settings.data_path,
                cfg_file: launch.settings.cfg_file,
            };
            folders.push((server.id.clone(), other));
        }
    }
    let mut sites = Vec::new();
    for server in servers {
        if !several && server.id != Servers::DEFAULT {
            continue;
        }
        let held: Vec<(i64, Vec<Rule>)> = groups
            .iter()
            .filter(|group| group.server_id == server.id)
            .map(|group| (group.id, group.rules.clone()))
            .collect();
        if held.is_empty() {
            continue;
        }
        let Some(launch) = launch::get(conn, &server.id)? else {
            continue;
        };
        let mut others: Vec<OtherSite> = folders
            .iter()
            .filter(|(id, _)| *id != server.id)
            .map(|(_, other)| other.clone())
            .collect();
        // So that the panel's order of the servers changes no session's grant.
        others.sort();
        sites.push(Site {
            server: server.id,
            root: launch.settings.data_path,
            cfg_file: launch.settings.cfg_file,
            others,
            groups: held,
        });
    }
    Ok(sites)
}

pub(crate) fn may_reset(conn: &Connection, editor: &Account, user_id: i64) -> Result<(), Error> {
    if editor.is_owner {
        return Ok(());
    }
    let Some(access) = store::user_access(conn, user_id)? else {
        return Ok(());
    };
    let groups = store::access_groups(conn, access.id)?;
    if groups
        .iter()
        .any(|group| files::reach(&group.rules) == Reach::Code)
    {
        return Err(ErrorCode::OwnerOnly.into());
    }
    if !groups.is_empty()
        && !editor
            .effective()
            .contains(observer_domain::permissions::Permissions::FILES_MANAGE)
    {
        return Err(ApiError::new(ErrorCode::Forbidden)
            .with("permission", "filesManage")
            .into());
    }
    Ok(())
}

/// Removes an account's SFTP keys as its password is reset, each removal audited by whoever
/// reset it.
pub(crate) fn forget_keys(
    conn: &Connection,
    user_id: i64,
    username: &str,
    record: &Record,
    now: jiff::Timestamp,
) -> Result<(), StoreError> {
    let Some(access) = store::user_access(conn, user_id)? else {
        return Ok(());
    };
    for key in store::delete_keys(conn, access.id)? {
        record
            .clone()
            .action(AuditAction::FileKeyRemoved)
            .target(username)
            .details(json!({
                "fingerprint": key.fingerprint,
                "algorithm": key.algorithm,
                "comment": key.comment,
                "reason": "passwordReset",
            }))
            .write(conn, now)?;
    }
    Ok(())
}

/// The access a login names, with its account: the username for a person, `+name` for a pipeline.
fn access_for_login(
    conn: &Connection,
    login: &str,
) -> Result<Option<(FileAccessRow, Option<users::UserRow>)>, StoreError> {
    if let Some(name) = login.strip_prefix('+') {
        return Ok(store::service_access(conn, name)?.map(|access| (access, None)));
    }
    let Some(user) = users::find(conn, login)? else {
        return Ok(None);
    };
    Ok(store::user_access(conn, user.id)?.map(|access| (access, Some(user))))
}

/// The address a CIDR block starts at, to check that it parses.
fn network_address(block: &str) -> IpAddr {
    block
        .split_once('/')
        .map_or(block, |(address, _)| address)
        .parse()
        .unwrap_or(IpAddr::from([255, 255, 255, 255]))
}

fn service_access(
    conn: &Connection,
    access: FileAccessRow,
    today: &str,
) -> Result<ServiceAccess, StoreError> {
    Ok(ServiceAccess {
        max_rate: access.max_rate,
        daily_budget: access.daily_budget,
        budget_used: store::budget_used(conn, access.id, today)?,
        id: access.id,
        name: access.service_name.unwrap_or_default(),
        enabled: access.enabled,
        networks: access.networks,
        groups: store::access_groups(conn, access.id)?
            .into_iter()
            .map(|row| file_group(group(row)))
            .collect(),
        keys: store::keys(conn, access.id)?
            .into_iter()
            .map(access_key)
            .collect(),
        last_login_at: access.last_login_at,
        last_login_ip: access.last_login_ip,
        version: access.version,
    })
}

/// The UTC day a budget counts in.
fn day(now: jiff::Timestamp) -> String {
    now.strftime("%Y-%m-%d").to_string()
}

/// The stored Files settings, each missing or unreadable one at its default.
fn load_settings(conn: &Connection) -> Result<FileSettings, StoreError> {
    let defaults = FileSettings::default();
    let read = |key: &str| -> Result<Option<u64>, StoreError> {
        Ok(settings::get(conn, key)?.and_then(|value| value.trim().parse::<u64>().ok()))
    };
    let pending = |key: &str, default: u32| -> Result<u32, StoreError> {
        Ok(read(key)?
            .and_then(|value| u32::try_from(value).ok())
            .filter(|&value| value > 0 && value <= FileSettings::MAX_PENDING)
            .unwrap_or(default))
    };
    let max_pending = pending(SETTING_MAX_PENDING, defaults.max_pending)?;
    Ok(FileSettings {
        max_rate: match read(SETTING_MAX_RATE)? {
            Some(0) => None,
            Some(rate) => Some(rate.min(MAX_SHARED_RATE)),
            None => defaults.max_rate,
        },
        disk_floor: read(SETTING_DISK_FLOOR)?.unwrap_or(defaults.disk_floor),
        max_pending,
        max_pending_per_network: pending(SETTING_MAX_PENDING_NETWORK, defaults.max_pending_per_network)?
            .min(max_pending),
        version: read(SETTING_VERSION)?
            .and_then(|version| i64::try_from(version).ok())
            .unwrap_or(defaults.version),
    })
}

fn check_service_change(change: &ServiceChange, now: jiff::Timestamp) -> Result<(), Error> {
    check_networks(&change.networks)?;
    let invalid = |field: &str| {
        Err(ApiError::new(ErrorCode::InvalidAccess)
            .with("field", field)
            .into())
    };
    if change.max_rate == Some(0) {
        return invalid("rate");
    }
    if change.daily_budget == Some(0) {
        return invalid("budget");
    }
    let last = now + jiff::SignedDuration::from_hours(24 * i64::from(MAX_SERVICE_KEY_DAYS));
    if change.expires_at.is_some_and(|at| at <= now || at > last) {
        return invalid("expiry");
    }
    Ok(())
}

/// Whether `change` gives a pipeline more than it had: enabled again, a group more, a removed
/// group's denial lifted, a wider network, a higher cap, a later end of its keys.
fn service_change(
    before: &FileAccessRow,
    change: &ServiceChange,
    added: &[&FileGroupRow],
    removed: &[&FileGroupRow],
    after: &[FileGroupRow],
    keys: &[FileKeyRow],
) -> AccessChange {
    let kept: Vec<&[Rule]> = after.iter().map(|group| group.rules.as_slice()).collect();
    let later = change
        .expires_at
        .is_some_and(|at| keys.iter().any(|key| key.expires_at.is_none_or(|end| at > end)));
    let gives = (change.enabled && !before.enabled)
        || !added.is_empty()
        || removed
            .iter()
            .any(|group| files::lifts_denial(&group.rules, &kept))
        || !files::networks_narrow(&before.networks, &change.networks)
        || !files::cap_narrows(before.max_rate, change.max_rate)
        || !files::cap_narrows(before.daily_budget, change.daily_budget)
        || later;
    if gives {
        AccessChange::Give
    } else {
        AccessChange::TakeAway
    }
}

fn check_networks(networks: &[String]) -> Result<(), Error> {
    if networks
        .iter()
        .any(|network| !files::network_allows(std::slice::from_ref(network), network_address(network)))
    {
        return Err(ApiError::new(ErrorCode::InvalidAccess)
            .with("field", "networks")
            .into());
    }
    Ok(())
}

/// A pipeline key's life in days, 90 unless asked.
fn key_days(asked: Option<u32>) -> Result<u32, Error> {
    let days = asked.unwrap_or(SERVICE_KEY_DAYS);
    if days == 0 || days > MAX_SERVICE_KEY_DAYS {
        return Err(ApiError::new(ErrorCode::InvalidAccess)
            .with("field", "expiry")
            .into());
    }
    Ok(days)
}

/// A new Ed25519 pair for pipeline `name`, from the OS random source: its private half in
/// OpenSSH's format, and its public half.
fn pipeline_key(name: &str) -> Result<(String, ssh_key::PublicKey), Error> {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(Error::Random)?;
    let private = ssh_key::PrivateKey::new(
        ssh_key::private::KeypairData::Ed25519(ssh_key::private::Ed25519Keypair::from_seed(&seed)),
        format!("+{name}"),
    )
    .map_err(|_| Error::Hashing("the pipeline key could not be made".to_owned()))?;
    let text = private
        .to_openssh(ssh_key::LineEnding::LF)
        .map_err(|_| Error::Hashing("the pipeline key could not be written".to_owned()))?
        .to_string();
    Ok((text, private.public_key().clone()))
}

fn key_row(
    access_id: i64,
    name: &str,
    public: &ssh_key::PublicKey,
    now: jiff::Timestamp,
    expires_at: jiff::Timestamp,
) -> Result<FileKeyRow, Error> {
    Ok(FileKeyRow {
        id: 0,
        access_id,
        algorithm: public.algorithm().to_string(),
        public_key: public.to_bytes().map_err(|_| ErrorCode::Internal)?,
        fingerprint: public.fingerprint(ssh_key::HashAlg::Sha256).to_string(),
        comment: format!("+{name}"),
        created_at: now,
        expires_at: Some(expires_at),
        last_used_at: None,
        last_used_ip: None,
    })
}

/// A pasted public key, checked.
struct ParsedKey {
    algorithm: String,
    blob: Vec<u8>,
    fingerprint: String,
    comment: String,
}

fn invalid_key(reason: &str) -> Error {
    ApiError::new(ErrorCode::InvalidPublicKey)
        .with("reason", reason)
        .into()
}

/// Reads one line of an OpenSSH `.pub` file: `type base64 [comment]`.
fn parse_key(line: &str) -> Result<ParsedKey, Error> {
    let line = line.trim();
    if line.is_empty() || line.len() > MAX_KEY_LINE || line.contains(['\n', '\r']) {
        return Err(invalid_key("format"));
    }
    let mut parts = line.splitn(3, char::is_whitespace);
    let label = parts.next().unwrap_or_default();
    let data = parts.next().unwrap_or_default().trim();
    if label.contains("-cert-v01@") {
        return Err(invalid_key("certificate"));
    }
    let Some((_, prefix)) = KEY_TYPES.iter().find(|(known, _)| *known == label) else {
        let ssh_like = label.starts_with("ssh-") || label.starts_with("ecdsa-") || label.starts_with("sk-");
        return Err(invalid_key(if ssh_like { "algorithm" } else { "format" }));
    };
    if !data.starts_with(prefix) {
        // The data names another type than the label: a certificate's blob behind a plain label
        // is refused here, before the parser sees it.
        return Err(invalid_key("certificate"));
    }
    let key =
        ssh_key::PublicKey::from_openssh(&format!("{label} {data}")).map_err(|_| invalid_key("format"))?;
    let blob = key.to_bytes().map_err(|_| invalid_key("format"))?;
    let comment: String = parts
        .next()
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_KEY_COMMENT)
        .collect();
    Ok(ParsedKey {
        algorithm: label.to_owned(),
        blob,
        fingerprint: key.fingerprint(ssh_key::HashAlg::Sha256).to_string(),
        comment,
    })
}

fn access_key(row: FileKeyRow) -> AccessKey {
    AccessKey {
        id: row.id,
        algorithm: row.algorithm,
        fingerprint: row.fingerprint,
        comment: row.comment,
        created_at: row.created_at,
        expires_at: row.expires_at,
        last_used_at: row.last_used_at,
        last_used_ip: row.last_used_ip,
    }
}

/// A group as the panel shows it.
pub fn file_group(group: Group) -> FileGroup {
    FileGroup {
        id: group.row.id,
        name: group.row.name,
        description: group.row.description,
        rules: group.row.rules,
        reach: group.reach,
        version: group.row.version,
    }
}

fn rusqlite_missing() -> observer_store::RusqliteError {
    observer_store::RusqliteError::QueryReturnedNoRows
}

fn group(row: FileGroupRow) -> Group {
    let reach = files::reach(&row.rules);
    Group { row, reach }
}

fn owner(caller: &Caller) -> Result<(), Error> {
    if caller.is_owner {
        Ok(())
    } else {
        Err(ErrorCode::OwnerOnly.into())
    }
}

fn check_group(name: &str, rules: &[Rule]) -> Result<(), Error> {
    if name.trim().is_empty()
        || name.len() > MAX_GROUP_NAME
        || name.chars().any(char::is_control)
        || rules.len() > MAX_RULES
    {
        return Err(ErrorCode::InvalidRequest.into());
    }
    for (index, rule) in rules.iter().enumerate() {
        if let Err(field) = rule.check() {
            return Err(ApiError::new(ErrorCode::InvalidRule)
                .with("index", index)
                .with("field", field.key())
                .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ssh_key::private::{Ed25519Keypair, KeypairData};

    use super::*;

    fn line(seed: u8) -> String {
        let key = ssh_key::PrivateKey::new(
            KeypairData::Ed25519(Ed25519Keypair::from_seed(&[seed; 32])),
            "ada@laptop",
        )
        .unwrap();
        key.public_key().to_openssh().unwrap()
    }

    fn reason(result: Result<ParsedKey, Error>) -> String {
        match result {
            Err(Error::Refused(refusal)) => refusal.params["reason"].as_str().unwrap().to_owned(),
            other => panic!("{:?}", other.map(|key| key.fingerprint)),
        }
    }

    #[test]
    fn a_pasted_key_is_one_plain_line_of_an_accepted_type() {
        let parsed = parse_key(&format!("  {}  \n", line(1))).unwrap();
        assert_eq!(parsed.algorithm, "ssh-ed25519");
        assert_eq!(parsed.comment, "ada@laptop");
        assert!(parsed.fingerprint.starts_with("SHA256:"));

        let data = line(1).split_whitespace().nth(1).unwrap().to_owned();
        assert_eq!(
            reason(parse_key(&format!("ssh-ed25519-cert-v01@openssh.com {data}"))),
            "certificate"
        );
        assert_eq!(
            reason(parse_key(&format!("ecdsa-sha2-nistp256 {data}"))),
            "certificate"
        );
        assert_eq!(reason(parse_key("ssh-rsa AAAAB3NzaC1yc2E= old")), "algorithm");
        assert_eq!(reason(parse_key("-----BEGIN OPENSSH PRIVATE KEY-----")), "format");
        assert_eq!(reason(parse_key(&format!("ssh-ed25519 {data}x"))), "format");
        assert_eq!(reason(parse_key(&format!("{}\n{}", line(1), line(2)))), "format");
    }
}

#[cfg(test)]
mod sites {
    use observer_domain::edition::Edition;
    use observer_domain::files::{Depth, Effect, Rights};
    use observer_domain::launch::{LaunchSettings, OneSync, StoredLaunch};
    use observer_store::scratch::Scratch;

    use super::*;

    fn stored(data_path: &str) -> StoredLaunch {
        StoredLaunch {
            settings: LaunchSettings {
                edition: Edition::FivemLegacy,
                data_path: data_path.to_owned(),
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
        }
    }

    #[tokio::test]
    async fn a_session_reaches_each_server_its_groups_are_on_and_only_the_first_while_several_do_not_run() {
        let dir = Scratch::new();
        let db = dir.database().await;
        let reached = db
            .write(|tx| {
                let now = jiff::Timestamp::now();
                servers::insert(tx, "test", "Test", now)?.unwrap();
                servers::insert(tx, "staging", "Staging", now)?.unwrap();
                launch::save(tx, "default", &stored("C:/servers/live"), now)?;
                launch::save(tx, "test", &stored("C:/servers/test"), now)?;
                let rules = vec![Rule {
                    effect: Effect::Allow,
                    folder: "resources".to_owned(),
                    depth: Depth::Tree,
                    names: Vec::new(),
                    rights: Rights::VIEW,
                    max_file_size: None,
                }];
                let mut held = Vec::new();
                for server in ["default", "test", "staging"] {
                    let id = store::insert_group(tx, server, "Readers", "", &rules, now)?.unwrap();
                    held.push(store::group(tx, id)?.unwrap());
                }
                let several = sites(tx, &held, true)?;
                let first_only = sites(tx, &held, false)?;
                Ok::<_, StoreError>((several, first_only))
            })
            .await
            .unwrap();
        let (several, first_only) = reached;

        let roots = |sites: &[Site]| -> Vec<(String, String)> {
            sites
                .iter()
                .map(|site| (site.server.clone(), site.root.clone()))
                .collect()
        };
        assert_eq!(
            roots(&several),
            [
                ("default".to_owned(), "C:/servers/live".to_owned()),
                ("test".to_owned(), "C:/servers/test".to_owned()),
            ],
            "staging has no folder saved yet"
        );
        assert_eq!(
            roots(&first_only),
            [("default".to_owned(), "C:/servers/live".to_owned())]
        );
        assert_eq!(several[1].groups.len(), 1);
    }
}
