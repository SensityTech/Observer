//! The store kept to what the projects still need: the versions past a count, the trash and the
//! deleted projects past an age, the uploads nothing reached during the grace period, then every
//! file no version, trash, deleted project or upload names any more. A file younger than the grace
//! period is never removed, so a change written while the sweep runs keeps its files.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use jiff::Timestamp;
use observer_domain::clothing::{PruneReport, TrashEntry};

use super::{Result, Store, StoredVersion, io_error, is_digest, read_json, sharded, write_json};

/// What a sweep keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// The latest versions of a project kept besides its head, its deployed version and the ones
    /// Undo and Redo reach; every one when none.
    pub versions: Option<u32>,
    /// Trash entries and deleted projects older than this go.
    pub trash_before: Option<Timestamp>,
    /// Files changed after this stay, whatever names them.
    pub files_before: SystemTime,
}

/// Every digest a JSON value holds, at any depth.
fn digests(value: &serde_json::Value, found: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::String(text) if is_digest(text) => {
            found.insert(text.clone());
        }
        serde_json::Value::Array(values) => values.iter().for_each(|value| digests(value, found)),
        serde_json::Value::Object(entries) => entries.values().for_each(|value| digests(value, found)),
        _ => {}
    }
}

fn json_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if crate::work::is_folder(&entry) {
            json_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "json") {
            found.push(path);
        }
    }
}

fn older(path: &Path, before: SystemTime) -> bool {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified < before)
}

impl Store {
    /// Keeps the store to what `retention` and the projects still need.
    pub fn prune(&self, retention: &Retention) -> Result<PruneReport> {
        let mut report = PruneReport::default();
        for id in self.project_ids()? {
            if let Some(keep) = retention.versions {
                report.versions += self.prune_versions(&id, keep)?;
            }
            if let Some(before) = retention.trash_before {
                let trash = self.trash(&id)?;
                let total = trash.len();
                let kept: Vec<TrashEntry> = trash.into_iter().filter(|entry| entry.at >= before).collect();
                if kept.len() != total {
                    report.trash += u32::try_from(total - kept.len()).unwrap_or(u32::MAX);
                    write_json(&self.trash_path(&id)?, &kept)?;
                }
            }
        }
        if let Some(before) = retention.trash_before {
            for id in self.deleted_projects()? {
                let folder = self.root.join("trash").join(&id);
                let deleted_at = fs::read_to_string(folder.join("deleted-at"))
                    .ok()
                    .and_then(|text| text.trim().parse::<Timestamp>().ok());
                let old = deleted_at.map_or_else(
                    || SystemTime::try_from(before).is_ok_and(|before| older(&folder, before)),
                    |at| at < before,
                );
                if old {
                    fs::remove_dir_all(&folder).map_err(io_error(&folder))?;
                    report.projects += 1;
                }
            }
        }
        self.sweep_uploads(retention.files_before)?;
        self.sweep_files(retention.files_before, &mut report)?;
        Ok(report)
    }

    /// Uploads that took no file, part or import since `before`: sent and never imported, they
    /// would keep their files for good.
    fn sweep_uploads(&self, before: SystemTime) -> Result<()> {
        let Ok(uploads) = fs::read_dir(self.root.join("uploads")) else {
            return Ok(());
        };
        for upload in uploads.flatten() {
            let folder = upload.path();
            let stale = folder.is_dir()
                && ["upload.json", "archive.zip"].iter().all(|name| {
                    let path = folder.join(name);
                    !path.exists() || older(&path, before)
                });
            if stale {
                fs::remove_dir_all(&folder).map_err(io_error(&folder))?;
            }
        }
        Ok(())
    }

    /// Keeps a project's head, its deployed version, what Redo reaches and its latest `keep`
    /// versions; Undo stops at the oldest one kept.
    fn prune_versions(&self, id: &str, keep: u32) -> Result<u32> {
        let mut record = self.record(id)?;
        let mut kept: BTreeSet<u32> = record.redo.iter().copied().collect();
        kept.insert(record.head);
        kept.extend(record.deployed);
        kept.extend(record.latest.saturating_sub(keep.saturating_sub(1)).max(1)..=record.latest);
        let undo = record.undo.len();
        record.undo.retain(|number| kept.contains(number));
        if record.undo.len() != undo {
            self.save_record(&record)?;
        }
        let mut removed = 0;
        for number in 1..=record.latest {
            if kept.contains(&number) {
                continue;
            }
            let path = self.version_path(id, number)?;
            if path.is_file() {
                fs::remove_file(&path).map_err(io_error(&path))?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// The digests the projects, their trash, the deleted projects and the uploads name, and the
    /// items those name in turn.
    fn named(&self) -> BTreeSet<String> {
        let mut files = Vec::new();
        for folder in ["projects", "trash", "uploads"] {
            json_files(&self.root.join(folder), &mut files);
        }
        let mut named = BTreeSet::new();
        for path in files {
            let Ok(value) = read_json::<serde_json::Value>(&path) else {
                continue;
            };
            if let Ok(version) = serde_json::from_value::<StoredVersion>(value.clone()) {
                named.extend(version.items);
            }
            digests(&value, &mut named);
        }
        let items: Vec<String> = named
            .iter()
            .filter(|digest| sharded(&self.root.join("items"), digest, ".json").is_file())
            .cloned()
            .collect();
        for item in items {
            if let Ok(value) =
                read_json::<serde_json::Value>(&sharded(&self.root.join("items"), &item, ".json"))
            {
                digests(&value, &mut named);
            }
        }
        let converted: Vec<String> = named.iter().filter_map(|digest| self.converted(digest)).collect();
        named.extend(converted);
        named
    }

    fn sweep_files(&self, before: SystemTime, report: &mut PruneReport) -> Result<()> {
        let named = self.named();
        for (folder, extension) in [("blobs", ""), ("items", ".json")] {
            let root = self.root.join(folder);
            let Ok(shards) = fs::read_dir(&root) else {
                continue;
            };
            for shard in shards.flatten().filter(|shard| shard.path().is_dir()) {
                let Ok(files) = fs::read_dir(shard.path()) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    let name = file.file_name().to_string_lossy().into_owned();
                    let Some(digest) = name.strip_suffix(extension).filter(|digest| is_digest(digest)) else {
                        continue;
                    };
                    if named.contains(digest) || !older(&path, before) {
                        continue;
                    }
                    let size = fs::metadata(&path).map_or(0, |metadata| metadata.len());
                    fs::remove_file(&path).map_err(io_error(&path))?;
                    report.files += 1;
                    report.bytes += size;
                    if folder == "blobs" {
                        for (cache, suffix) in
                            [("facts", ".json"), ("converted", ".txt"), ("thumbnails", ".png")]
                        {
                            let _ = fs::remove_file(sharded(&self.root.join(cache), digest, suffix));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
