//! The clothing projects under Observer's data folder, by their files' fingerprints:
//!
//! - `blobs/<ab>/<digest>`: every file a project holds, named by its SHA-256 and never changed;
//!   `facts/<ab>/<digest>.json` beside it says what `or-io` read of it.
//! - `items/<ab>/<digest>.json`: every item a version names, by the digest of its JSON, so that a
//!   version only lists them and an edit adds only the items it changed.
//! - `projects/<id>/`: `record.json` (the head, Undo and Redo, what is deployed), each version as
//!   `versions/<n>.json`, the trash, the builds and the copies a deployment replaced.
//! - `trash/<id>/`: a deleted project, whole, until it is restored.
//!
//! Every write goes to a temporary file first and is renamed into place, so that a crash leaves
//! the old file or the new one, never half of one. A blob is removed only by a sweep that knows no
//! version, trash entry or deployment names it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod health;
mod prune;

pub use health::item_files;
pub use prune::Retention;

use observer_domain::clothing::{
    AssetFacts, Item, Pack, Project, ProjectOptions, TrashEntry, VersionCause, VersionInfo,
};

/// The most versions Undo goes back through.
pub const UNDO_DEPTH: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} cannot be read: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("no project {0}")]
    NoProject(String),
    #[error("project {project} has no version {version}")]
    NoVersion { project: String, version: u32 },
    #[error("{0} is not a digest")]
    BadDigest(String),
}

type Result<T> = std::result::Result<T, StoreError>;

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// A lowercase SHA-256 in hex, the only name a blob takes: nothing else reaches a path.
pub fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

pub fn digest_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The project's values without its items, which a version stores apart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    resource: String,
    category: String,
    target: observer_domain::clothing::ClothingTarget,
    description: String,
    options: ProjectOptions,
    packs: Vec<Pack>,
    duplicate_exclusions: Vec<String>,
    #[serde(default)]
    formats: Option<Vec<observer_domain::clothing::OutputFormat>>,
    #[serde(default)]
    rules: observer_domain::clothing::RuleSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredVersion {
    number: u32,
    at: Timestamp,
    by: Option<String>,
    cause: VersionCause,
    header: Header,
    /// The digests of the items, in the project's order.
    items: Vec<String>,
}

/// Where a project stands: its head, what Undo and Redo move to, and its deployment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: String,
    pub created_at: Timestamp,
    pub head: u32,
    pub latest: u32,
    #[serde(default)]
    pub undo: Vec<u32>,
    #[serde(default)]
    pub redo: Vec<u32>,
    /// The version the server's resource was last built from and put in place.
    #[serde(default)]
    pub deployed: Option<u32>,
    /// Where under `resources/` the project put its resource or took one over, `/` separated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed: Option<String>,
}

pub struct Store {
    root: PathBuf,
    /// Each file's facts once read: they follow from its content, which its digest names.
    facts: Memo<AssetFacts>,
    items: Memo<Item>,
}

/// Values kept once read from files named by their digest, which never go stale, and a snapshot of
/// them in one file, read whole at the first need: a file each is one open each, and Windows opens
/// them slowly enough that a large resource takes minutes to read again after a start.
struct Memo<T> {
    folder: &'static str,
    snapshot: &'static str,
    known: std::sync::RwLock<std::collections::HashMap<String, T>>,
    snapshot_read: std::sync::Once,
}

impl<T: Clone + Serialize + for<'de> Deserialize<'de> + Send + Sync> Memo<T> {
    fn new(folder: &'static str, snapshot: &'static str) -> Self {
        Self {
            folder,
            snapshot,
            known: std::sync::RwLock::default(),
            snapshot_read: std::sync::Once::new(),
        }
    }

    fn read_snapshot(&self, root: &Path) {
        self.snapshot_read.call_once(|| {
            let Ok(snapshot) = read_json::<std::collections::HashMap<String, T>>(&root.join(self.snapshot))
            else {
                return;
            };
            if let Ok(mut known) = self.known.write() {
                for (digest, value) in snapshot {
                    known.entry(digest).or_insert(value);
                }
            }
        });
    }

    fn get(&self, root: &Path, digest: &str) -> Result<T> {
        if !is_digest(digest) {
            return Err(StoreError::BadDigest(digest.to_owned()));
        }
        self.read_snapshot(root);
        if let Some(known) = self
            .known
            .read()
            .ok()
            .and_then(|known| known.get(digest).cloned())
        {
            return Ok(known);
        }
        let read: T = read_json(&sharded(&root.join(self.folder), digest, ".json"))?;
        self.insert(digest, read.clone());
        Ok(read)
    }

    fn insert(&self, digest: &str, value: T) {
        if let Ok(mut known) = self.known.write() {
            known.insert(digest.to_owned(), value);
        }
    }

    /// Puts in memory the values of `digests` not there yet: the snapshot's first, then each one it
    /// lacks from its own file, on several threads. Returns how many came from their own files.
    fn warm<'a>(&self, root: &Path, digests: impl IntoIterator<Item = &'a str>) -> usize {
        self.read_snapshot(root);
        let missing: Vec<&str> = {
            let Ok(known) = self.known.read() else {
                return 0;
            };
            digests
                .into_iter()
                .filter(|digest| is_digest(digest) && !known.contains_key(*digest))
                .collect()
        };
        if missing.is_empty() {
            return 0;
        }
        let folder = root.join(self.folder);
        let read = crate::work::each(&missing, |digest| {
            read_json::<T>(&sharded(&folder, digest, ".json")).ok()
        });
        let mut found = 0;
        if let Ok(mut known) = self.known.write() {
            for (digest, value) in missing.into_iter().zip(read) {
                if let Some(value) = value {
                    known.entry(digest.to_owned()).or_insert(value);
                    found += 1;
                }
            }
        }
        found
    }

    /// Writes the values in memory of `digests` as the snapshot the next start reads at once.
    fn save<'a>(&self, root: &Path, digests: impl IntoIterator<Item = &'a str>) -> Result<()> {
        let path = root.join(self.snapshot);
        let snapshot: BTreeMap<&str, T> = {
            let Ok(known) = self.known.read() else {
                return Ok(());
            };
            digests
                .into_iter()
                .filter_map(|digest| Some((digest, known.get(digest)?.clone())))
                .collect()
        };
        let bytes = serde_json::to_vec(&snapshot).map_err(|source| StoreError::Json {
            path: path.clone(),
            source,
        })?;
        write_atomic(&path, &bytes)
    }
}

/// Writes `bytes` to a temporary file beside `path`, flushed to the disk, then renamed over it: a
/// stop at any point leaves the file before or the file after, never a part of one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(io_error(parent))?;
    let temporary = parent.join(format!(
        ".{}.{}.{}.tmp",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id(),
        unique()
    ));
    let mut file = fs::File::create(&temporary).map_err(io_error(&temporary))?;
    file.write_all(bytes).map_err(io_error(&temporary))?;
    file.sync_all().map_err(io_error(&temporary))?;
    drop(file);
    fs::rename(&temporary, path).map_err(io_error(path))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| StoreError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    write_atomic(path, &bytes)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(io_error(path))?;
    serde_json::from_slice(&bytes).map_err(|source| StoreError::Json {
        path: path.to_path_buf(),
        source,
    })
}

fn sharded(folder: &Path, digest: &str, extension: &str) -> PathBuf {
    folder.join(&digest[..2]).join(format!("{digest}{extension}"))
}

/// A project id or a version is all a path below `projects/` takes: letters, digits and `-`.
fn safe_id(id: &str) -> Result<&str> {
    let fine = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    if fine {
        Ok(id)
    } else {
        Err(StoreError::NoProject(id.to_owned()))
    }
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        for folder in ["blobs", "facts", "items", "projects", "trash"] {
            let path = root.join(folder);
            fs::create_dir_all(&path).map_err(io_error(&path))?;
        }
        Ok(Self {
            facts: Memo::new("facts", "facts-snapshot.json"),
            items: Memo::new("items", "items-snapshot.json"),
            root: root.to_path_buf(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The clothing settings, the defaults until someone changes them.
    pub fn settings(&self) -> observer_domain::clothing::ClothingSettings {
        read_json(&self.root.join("settings.json")).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &observer_domain::clothing::ClothingSettings) -> Result<()> {
        write_json(&self.root.join("settings.json"), settings)
    }

    pub fn blob_path(&self, digest: &str) -> Result<PathBuf> {
        if !is_digest(digest) {
            return Err(StoreError::BadDigest(digest.to_owned()));
        }
        Ok(sharded(&self.root.join("blobs"), digest, ""))
    }

    pub fn has_blob(&self, digest: &str) -> bool {
        self.blob_path(digest).is_ok_and(|path| path.is_file())
    }

    /// Takes a copy of the file, hashed as it is read; a file already held is not copied again.
    pub fn add_file(&self, path: &Path) -> Result<String> {
        let mut source = fs::File::open(path).map_err(io_error(path))?;
        let incoming = self
            .root
            .join("blobs")
            .join(format!(".incoming.{}.{}", std::process::id(), unique()));
        let mut copy = fs::File::create(&incoming).map_err(io_error(&incoming))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 1 << 20];
        loop {
            let read = source.read(&mut buffer).map_err(io_error(path))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            copy.write_all(&buffer[..read]).map_err(io_error(&incoming))?;
        }
        copy.sync_all().map_err(io_error(&incoming))?;
        drop(copy);
        let digest = hex(&hasher.finalize());
        self.settle(&incoming, &digest)?;
        Ok(digest)
    }

    pub fn add_bytes(&self, bytes: &[u8]) -> Result<String> {
        let digest = digest_of(bytes);
        if !self.has_blob(&digest) {
            write_atomic(&self.blob_path(&digest)?, bytes)?;
        }
        Ok(digest)
    }

    fn settle(&self, incoming: &Path, digest: &str) -> Result<()> {
        let target = self.blob_path(digest)?;
        if target.is_file() {
            return fs::remove_file(incoming).map_err(io_error(incoming));
        }
        let parent = target.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(io_error(parent))?;
        fs::rename(incoming, &target).map_err(io_error(&target))
    }

    /// The digest of a file converted from the one `digest` names, once it was.
    pub fn converted(&self, digest: &str) -> Option<String> {
        if !is_digest(digest) {
            return None;
        }
        let text = fs::read_to_string(sharded(&self.root.join("converted"), digest, ".txt")).ok()?;
        let converted = text.trim();
        (is_digest(converted) && self.has_blob(converted)).then(|| converted.to_owned())
    }

    pub fn remember_converted(&self, from: &str, to: &str) -> Result<()> {
        if !is_digest(from) || !is_digest(to) {
            return Err(StoreError::BadDigest(from.to_owned()));
        }
        write_atomic(
            &sharded(&self.root.join("converted"), from, ".txt"),
            to.as_bytes(),
        )
    }

    pub fn read_blob(&self, digest: &str) -> Result<Vec<u8>> {
        let path = self.blob_path(digest)?;
        fs::read(&path).map_err(io_error(&path))
    }

    pub fn facts(&self, digest: &str) -> Option<AssetFacts> {
        self.facts.get(&self.root, digest).ok()
    }

    /// Puts in memory the facts of `digests` not there yet. Returns how many came from their own
    /// files rather than the snapshot.
    pub fn warm_facts<'a>(&self, digests: impl IntoIterator<Item = &'a str>) -> usize {
        self.facts.warm(&self.root, digests)
    }

    /// Writes the facts in memory of `digests` as the snapshot the next start reads at once.
    pub fn save_facts_snapshot<'a>(&self, digests: impl IntoIterator<Item = &'a str>) -> Result<()> {
        self.facts.save(&self.root, digests)
    }

    pub fn put_facts(&self, digest: &str, facts: &AssetFacts) -> Result<()> {
        if !is_digest(digest) {
            return Err(StoreError::BadDigest(digest.to_owned()));
        }
        write_json(&sharded(&self.root.join("facts"), digest, ".json"), facts)?;
        self.facts.insert(digest, facts.clone());
        Ok(())
    }

    fn put_item(&self, item: &Item) -> Result<String> {
        let bytes = serde_json::to_vec(item).map_err(|source| StoreError::Json {
            path: self.root.join("items"),
            source,
        })?;
        let digest = digest_of(&bytes);
        let path = sharded(&self.root.join("items"), &digest, ".json");
        if !path.is_file() {
            write_atomic(&path, &bytes)?;
        }
        self.items.insert(&digest, item.clone());
        Ok(digest)
    }

    fn get_item(&self, digest: &str) -> Result<Item> {
        self.items.get(&self.root, digest)
    }

    /// Every project head's items in memory, read from the snapshot or on several threads, then the
    /// snapshot written again when some came from their own files. Returns how many did.
    pub fn warm_items(&self) -> Result<usize> {
        let mut digests = Vec::new();
        for id in self.project_ids()? {
            let record = self.record(&id)?;
            let stored: StoredVersion = read_json(&self.version_path(&id, record.head)?)?;
            digests.extend(stored.items);
        }
        let read = self.items.warm(&self.root, digests.iter().map(String::as_str));
        if read > 0 {
            self.items.save(&self.root, digests.iter().map(String::as_str))?;
        }
        Ok(read)
    }

    fn project_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.root.join("projects").join(safe_id(id)?))
    }

    pub fn record(&self, id: &str) -> Result<Record> {
        let path = self.project_dir(id)?.join("record.json");
        if !path.is_file() {
            return Err(StoreError::NoProject(id.to_owned()));
        }
        read_json(&path)
    }

    pub fn save_record(&self, record: &Record) -> Result<()> {
        write_json(&self.project_dir(&record.id)?.join("record.json"), record)
    }

    /// The ids of the projects held, in no order.
    pub fn project_ids(&self) -> Result<Vec<String>> {
        let folder = self.root.join("projects");
        let mut ids = Vec::new();
        for entry in fs::read_dir(&folder).map_err(io_error(&folder))? {
            let entry = entry.map_err(io_error(&folder))?;
            if entry.path().join("record.json").is_file() {
                ids.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        Ok(ids)
    }

    fn version_path(&self, id: &str, number: u32) -> Result<PathBuf> {
        Ok(self
            .project_dir(id)?
            .join("versions")
            .join(format!("{number:06}.json")))
    }

    fn write_version(
        &self,
        project: &Project,
        number: u32,
        at: Timestamp,
        by: Option<&str>,
        cause: VersionCause,
    ) -> Result<()> {
        let items = project
            .items
            .iter()
            .map(|item| self.put_item(item))
            .collect::<Result<Vec<_>>>()?;
        let stored = StoredVersion {
            number,
            at,
            by: by.map(str::to_owned),
            cause,
            header: Header {
                resource: project.resource.clone(),
                category: project.category.clone(),
                target: project.target,
                description: project.description.clone(),
                options: project.options.clone(),
                packs: project.packs.clone(),
                duplicate_exclusions: project.duplicate_exclusions.clone(),
                formats: project.formats.clone(),
                rules: project.rules.clone(),
            },
            items,
        };
        write_json(&self.version_path(&project.id, number)?, &stored)
    }

    /// A new project, at version 1.
    pub fn create(
        &self,
        project: &Project,
        at: Timestamp,
        by: Option<&str>,
        cause: VersionCause,
    ) -> Result<Record> {
        self.write_version(project, 1, at, by, cause)?;
        let record = Record {
            id: project.id.clone(),
            created_at: at,
            head: 1,
            latest: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            deployed: None,
            placed: None,
        };
        self.save_record(&record)?;
        Ok(record)
    }

    /// The project after a change: a new version at the head, the one before it on the Undo list,
    /// and nothing left to redo.
    pub fn commit(
        &self,
        project: &Project,
        at: Timestamp,
        by: Option<&str>,
        cause: VersionCause,
    ) -> Result<Record> {
        let mut record = self.record(&project.id)?;
        let number = record.latest + 1;
        self.write_version(project, number, at, by, cause)?;
        record.undo.push(record.head);
        if record.undo.len() > UNDO_DEPTH {
            record.undo.remove(0);
        }
        record.redo.clear();
        record.head = number;
        record.latest = number;
        self.save_record(&record)?;
        Ok(record)
    }

    /// Back to the version before the latest change; none when there is nothing to undo.
    pub fn undo(&self, id: &str) -> Result<Option<Record>> {
        let mut record = self.record(id)?;
        let Some(previous) = record.undo.pop() else {
            return Ok(None);
        };
        record.redo.push(record.head);
        record.head = previous;
        self.save_record(&record)?;
        Ok(Some(record))
    }

    pub fn redo(&self, id: &str) -> Result<Option<Record>> {
        let mut record = self.record(id)?;
        let Some(next) = record.redo.pop() else {
            return Ok(None);
        };
        record.undo.push(record.head);
        record.head = next;
        self.save_record(&record)?;
        Ok(Some(record))
    }

    pub fn load(&self, id: &str, number: u32) -> Result<Project> {
        let path = self.version_path(id, number)?;
        if !path.is_file() {
            return Err(StoreError::NoVersion {
                project: id.to_owned(),
                version: number,
            });
        }
        let stored: StoredVersion = read_json(&path)?;
        self.items
            .warm(&self.root, stored.items.iter().map(String::as_str));
        let items = stored
            .items
            .iter()
            .map(|digest| self.get_item(digest))
            .collect::<Result<Vec<_>>>()?;
        let header = stored.header;
        Ok(Project {
            id: id.to_owned(),
            resource: header.resource,
            category: header.category,
            target: header.target,
            description: header.description,
            options: header.options,
            packs: header.packs,
            items,
            duplicate_exclusions: header.duplicate_exclusions,
            formats: header.formats,
            rules: header.rules,
        })
    }

    /// Why a version was made.
    pub fn cause(&self, id: &str, number: u32) -> Option<VersionCause> {
        let path = self.version_path(id, number).ok()?;
        read_json::<StoredVersion>(&path).ok().map(|stored| stored.cause)
    }

    pub fn head(&self, id: &str) -> Result<(Record, Project)> {
        let record = self.record(id)?;
        let project = self.load(id, record.head)?;
        Ok((record, project))
    }

    /// Every version, the latest first, with the items each touched.
    pub fn versions(&self, id: &str) -> Result<Vec<VersionInfo>> {
        let record = self.record(id)?;
        let mut versions = Vec::new();
        let mut before: Vec<String> = Vec::new();
        for number in 1..=record.latest {
            let path = self.version_path(id, number)?;
            let Ok(stored) = read_json::<StoredVersion>(&path) else {
                continue;
            };
            let touched = self.touched(&before, &stored.items);
            versions.push(VersionInfo {
                number,
                at: stored.at,
                by: stored.by,
                cause: stored.cause,
                items: u32::try_from(stored.items.len()).unwrap_or(u32::MAX),
                head: number == record.head,
                deployed: record.deployed == Some(number),
                touched,
            });
            before = stored.items;
        }
        versions.reverse();
        Ok(versions)
    }

    /// The ids of the items whose stored form one version holds and the other does not: added
    /// and changed in `after`'s order, then the removed.
    fn touched(&self, before: &[String], after: &[String]) -> Vec<String> {
        let held: BTreeSet<&str> = before.iter().map(String::as_str).collect();
        let kept: BTreeSet<&str> = after.iter().map(String::as_str).collect();
        let id_of = |digest: &str| self.get_item(digest).ok().map(|item| item.id);
        let mut touched: Vec<String> = after
            .iter()
            .filter(|digest| !held.contains(digest.as_str()))
            .filter_map(|digest| id_of(digest))
            .collect();
        for id in before
            .iter()
            .filter(|digest| !kept.contains(digest.as_str()))
            .filter_map(|digest| id_of(digest))
        {
            if !touched.contains(&id) {
                touched.push(id);
            }
        }
        touched
    }

    fn trash_path(&self, id: &str) -> Result<PathBuf> {
        Ok(self.project_dir(id)?.join("trash.json"))
    }

    /// The items an edit took out of the project, newest first.
    pub fn trash(&self, id: &str) -> Result<Vec<TrashEntry>> {
        let path = self.trash_path(id)?;
        if !path.is_file() {
            return Ok(Vec::new());
        }
        read_json(&path)
    }

    pub fn put_in_trash(&self, id: &str, entries: Vec<TrashEntry>) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut trash = self.trash(id)?;
        let mut all = entries;
        all.append(&mut trash);
        write_json(&self.trash_path(id)?, &all)
    }

    /// Takes entries out of the trash, to put them back in the project.
    pub fn take_from_trash(&self, id: &str, ids: &BTreeSet<String>) -> Result<Vec<TrashEntry>> {
        let trash = self.trash(id)?;
        let (taken, kept): (Vec<_>, Vec<_>) = trash.into_iter().partition(|entry| ids.contains(&entry.id));
        write_json(&self.trash_path(id)?, &kept)?;
        Ok(taken)
    }

    pub fn project_folder(&self, id: &str) -> Result<PathBuf> {
        self.project_dir(id)
    }

    /// A deleted project goes whole under `trash/`, from where it can come back.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        let from = self.project_dir(id)?;
        if !from.is_dir() {
            return Err(StoreError::NoProject(id.to_owned()));
        }
        let to = self.root.join("trash").join(safe_id(id)?);
        if to.exists() {
            fs::remove_dir_all(&to).map_err(io_error(&to))?;
        }
        fs::rename(&from, &to).map_err(io_error(&to))?;
        let marker = to.join("deleted-at");
        fs::write(&marker, Timestamp::now().to_string()).map_err(io_error(&marker))
    }

    pub fn deleted_projects(&self) -> Result<Vec<String>> {
        let folder = self.root.join("trash");
        let mut ids = Vec::new();
        for entry in fs::read_dir(&folder).map_err(io_error(&folder))? {
            let entry = entry.map_err(io_error(&folder))?;
            if entry.path().join("record.json").is_file() {
                ids.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        Ok(ids)
    }

    pub fn restore_project(&self, id: &str) -> Result<()> {
        let from = self.root.join("trash").join(safe_id(id)?);
        let to = self.project_dir(id)?;
        if !from.is_dir() || to.exists() {
            return Err(StoreError::NoProject(id.to_owned()));
        }
        fs::rename(&from, &to).map_err(io_error(&to))
    }
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use observer_domain::clothing::{ClothingTarget, ItemKind, Skin, Slot};

    use super::*;

    fn project(labels: &[&str]) -> Project {
        Project {
            id: "p1".to_owned(),
            resource: "clothes".to_owned(),
            category: String::new(),
            target: ClothingTarget::Legacy,
            description: String::new(),
            options: ProjectOptions::default(),
            packs: Vec::new(),
            items: labels
                .iter()
                .map(|label| Item {
                    id: (*label).to_owned(),
                    kind: ItemKind::Drawable,
                    gender: observer_domain::clothing::Gender::Male,
                    slot: Slot::Jbib,
                    skin: Some(Skin::U),
                    label: (*label).to_owned(),
                    asset: Some("a".repeat(64)),
                    first_person: None,
                    physics: None,
                    alternates: Vec::new(),
                    textures: Vec::new(),
                    high_heels: None,
                    hair_switch: None,
                    hair_scale: None,
                    behaviour_flags: 0,
                    audio_preset: None,
                    prop_render_alpha: false,
                    shop_hidden: false,
                    tags: Vec::new(),
                    source_file_name: None,
                    creator: None,
                    creator_url: None,
                    pack_id: None,
                    set_aside: None,
                    enhanced: None,
                })
                .collect(),
            duplicate_exclusions: Vec::new(),
            formats: None,
            rules: observer_domain::clothing::RuleSettings::default(),
        }
    }

    #[test]
    fn every_change_is_a_version_that_undo_and_redo_move_between() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        let at = Timestamp::UNIX_EPOCH;
        store
            .create(&project(&["a"]), at, Some("owner"), VersionCause::Created)
            .expect("created");
        let edited = VersionCause::Edited {
            edit: "renameItem".to_owned(),
            count: 1,
        };
        let record = store
            .commit(&project(&["a", "b"]), at, Some("owner"), edited)
            .expect("committed");
        assert_eq!((record.head, record.latest), (2, 2));

        let back = store.undo("p1").expect("read").expect("undone");
        assert_eq!(back.head, 1);
        assert_eq!(store.head("p1").expect("loaded").1, project(&["a"]));
        let again = store.redo("p1").expect("read").expect("redone");
        assert_eq!(again.head, 2);
        assert_eq!(store.head("p1").expect("loaded").1, project(&["a", "b"]));
        assert_eq!(store.versions("p1").expect("listed").len(), 2);
        assert!(store.redo("p1").expect("read").is_none(), "nothing left to redo");
    }

    #[test]
    fn warmed_facts_are_answered_from_memory_once_their_files_are_gone() {
        let folder = tempfile::tempdir().expect("a folder");
        let sizes: Vec<u64> = (0..40).collect();
        let digests: Vec<String> = sizes.iter().map(|size| format!("{size:064x}")).collect();
        let written = Store::open(folder.path()).expect("opened");
        for (digest, size) in digests.iter().zip(&sizes) {
            written
                .put_facts(digest, &AssetFacts::Other { size: *size })
                .expect("kept");
        }
        let store = Store::open(folder.path()).expect("opened again");
        store.warm_facts(digests.iter().map(String::as_str).chain(["not a digest"]));
        fs::remove_dir_all(folder.path().join("facts")).expect("facts removed");

        for (digest, size) in digests.iter().zip(&sizes) {
            assert_eq!(store.facts(digest), Some(AssetFacts::Other { size: *size }));
        }
    }

    #[test]
    fn a_start_reads_every_fact_back_from_the_snapshot_alone() {
        let folder = tempfile::tempdir().expect("a folder");
        let sizes: Vec<u64> = (0..40).collect();
        let digests: Vec<String> = sizes.iter().map(|size| format!("{size:064x}")).collect();
        let written = Store::open(folder.path()).expect("opened");
        for (digest, size) in digests.iter().zip(&sizes) {
            written
                .put_facts(digest, &AssetFacts::Other { size: *size })
                .expect("kept");
        }
        written
            .save_facts_snapshot(digests.iter().map(String::as_str))
            .expect("snapshot written");
        fs::remove_dir_all(folder.path().join("facts")).expect("facts removed");

        let store = Store::open(folder.path()).expect("opened again");
        assert_eq!(
            store.warm_facts(digests.iter().map(String::as_str)),
            0,
            "no file of its own read"
        );
        for (digest, size) in digests.iter().zip(&sizes) {
            assert_eq!(store.facts(digest), Some(AssetFacts::Other { size: *size }));
        }
    }

    #[test]
    fn a_start_reads_the_heads_items_back_from_their_snapshot_once_it_was_written() {
        let folder = tempfile::tempdir().expect("a folder");
        let made = Store::open(folder.path()).expect("opened");
        made.create(
            &project(&["a", "b", "c"]),
            Timestamp::UNIX_EPOCH,
            Some("owner"),
            VersionCause::Created,
        )
        .expect("created");
        let first = Store::open(folder.path()).expect("opened after a start");
        assert_eq!(
            first.warm_items().expect("warmed"),
            3,
            "read from their own files"
        );
        fs::remove_dir_all(folder.path().join("items")).expect("items removed");

        let second = Store::open(folder.path()).expect("opened after another start");
        assert_eq!(second.warm_items().expect("warmed"), 0, "read from the snapshot");
        assert_eq!(second.head("p1").expect("loaded").1, project(&["a", "b", "c"]));
    }

    #[test]
    fn a_blob_is_kept_once_by_its_digest_and_a_path_is_never_built_from_anything_else() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        let first = store.add_bytes(b"drawable").expect("added");
        assert_eq!(store.add_bytes(b"drawable").expect("added"), first);
        assert_eq!(store.read_blob(&first).expect("read"), b"drawable");
        assert!(store.blob_path("../../etc/passwd").is_err());
        assert!(store.record("../p1").is_err());
    }

    #[test]
    fn a_sweep_keeps_the_latest_versions_and_the_files_still_named() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        let at = Timestamp::UNIX_EPOCH;
        let named = store.add_bytes(b"model").expect("added");
        let stray = store.add_bytes(b"left over").expect("added");
        let mut first = project(&["a"]);
        first.items[0].asset = Some(named.clone());
        store
            .create(&first, at, None, VersionCause::Created)
            .expect("created");
        for label in ["b", "c", "d", "e"] {
            let mut next = project(&["a", label]);
            next.items[0].asset = Some(named.clone());
            let cause = VersionCause::Edited {
                edit: "renameItem".to_owned(),
                count: 1,
            };
            store.commit(&next, at, None, cause).expect("committed");
        }
        let mut record = store.record("p1").expect("read");
        record.deployed = Some(1);
        store.save_record(&record).expect("saved");

        let retention = Retention {
            versions: Some(2),
            trash_before: None,
            files_before: SystemTime::now() + std::time::Duration::from_secs(3600),
        };
        let report = store.prune(&retention).expect("swept");
        let kept: Vec<u32> = store
            .versions("p1")
            .expect("listed")
            .iter()
            .map(|version| version.number)
            .collect();
        assert_eq!(kept, [5, 4, 1], "the latest two and the deployed one");
        assert_eq!(report.versions, 2);
        assert_eq!(store.record("p1").expect("read").undo, [1, 4]);
        assert!(store.has_blob(&named), "a file a version names stays");
        assert!(!store.has_blob(&stray), "a file nothing names goes");
        assert_eq!(store.head("p1").expect("loaded").1.items.len(), 2);

        let young = store.add_bytes(b"just in").expect("added");
        let gentle = Retention {
            files_before: SystemTime::now() - std::time::Duration::from_secs(3600),
            ..retention
        };
        store.prune(&gentle).expect("swept");
        assert!(store.has_blob(&young), "a file younger than the grace stays");
    }

    #[test]
    fn an_upload_left_past_the_grace_goes_with_its_files() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        let sent = store
            .add_bytes(b"a model sent and never imported")
            .expect("added");
        let upload = folder.path().join("uploads").join("0123456789abcdef01234567");
        fs::create_dir_all(&upload).expect("made");
        fs::write(
            upload.join("upload.json"),
            format!("{{\"files\":{{\"male/jbib_000_u.ydd\":\"{sent}\"}},\"bytes\":31,\"archive\":0}}"),
        )
        .expect("written");
        let under_way = Retention {
            versions: None,
            trash_before: None,
            files_before: SystemTime::now() - std::time::Duration::from_secs(3600),
        };
        store.prune(&under_way).expect("swept");
        assert!(upload.is_dir(), "an upload sent within the grace stays");
        assert!(store.has_blob(&sent));

        let later = Retention {
            files_before: SystemTime::now() + std::time::Duration::from_secs(3600),
            ..under_way
        };
        store.prune(&later).expect("swept");
        assert!(!upload.exists(), "an upload left past the grace goes");
        assert!(!store.has_blob(&sent), "and the files only it named");
    }

    #[test]
    fn a_damaged_or_missing_file_is_found_and_comes_back_from_a_build() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        let model = store.add_bytes(b"the model").expect("added");
        let texture = store.add_bytes(b"the texture").expect("added");
        let mut first = project(&["a"]);
        first.items[0].asset = Some(model.clone());
        first.items[0].textures = vec![observer_domain::clothing::TextureRef {
            id: "t".to_owned(),
            kind: observer_domain::clothing::TextureKind::File,
            asset: Some(texture.clone()),
            source_letter: None,
        }];
        store
            .create(&first, Timestamp::UNIX_EPOCH, None, VersionCause::Created)
            .expect("created");
        let sound = store.check_health(false, &[]).expect("checked");
        assert_eq!((sound.files, sound.damaged.len(), sound.missing.len()), (2, 0, 0));

        fs::write(store.blob_path(&model).unwrap(), b"bit rot").expect("damaged");
        fs::remove_file(store.blob_path(&texture).unwrap()).expect("lost");
        let found = store.check_health(false, &[]).expect("checked");
        assert_eq!(found.damaged, std::slice::from_ref(&model));
        assert_eq!(found.missing.len(), 1);
        assert_eq!(found.missing[0].digest, texture);
        assert_eq!(found.missing[0].project_ids, ["p1"]);

        let build = store.project_folder("p1").unwrap().join("builds").join("000001");
        fs::create_dir_all(build.join("stream")).expect("made");
        fs::write(build.join("stream/a.ydd"), b"the model").expect("written");
        fs::write(build.join("stream/a.ytd"), b"the texture").expect("written");
        let manifest = crate::build::Manifest {
            files: [
                ("stream/a.ydd".to_owned(), (model.clone(), 9)),
                ("stream/a.ytd".to_owned(), (texture.clone(), 11)),
            ]
            .into_iter()
            .collect(),
        };
        fs::write(
            crate::build::manifest_of(&build),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .expect("written");
        let repaired = store.check_health(true, &[]).expect("repaired");
        assert_eq!(repaired.repaired.len(), 2);
        assert_eq!(store.read_blob(&model).unwrap(), b"the model");
        assert_eq!(store.read_blob(&texture).unwrap(), b"the texture");
        let again = store.check_health(false, &[]).expect("checked");
        assert_eq!((again.damaged.len(), again.missing.len()), (0, 0));
    }

    #[test]
    fn a_deleted_project_comes_back_whole() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = Store::open(folder.path()).expect("opened");
        store
            .create(
                &project(&["a"]),
                Timestamp::UNIX_EPOCH,
                None,
                VersionCause::Created,
            )
            .expect("created");
        store.delete_project("p1").expect("deleted");
        assert_eq!(store.project_ids().expect("listed"), Vec::<String>::new());
        assert_eq!(store.deleted_projects().expect("listed"), ["p1"]);
        store.restore_project("p1").expect("restored");
        assert_eq!(store.head("p1").expect("loaded").1, project(&["a"]));
    }
}
