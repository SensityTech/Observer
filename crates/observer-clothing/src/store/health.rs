//! The store checked against what the projects name: every file read again and its digest
//! compared with its name, and every file a garment names looked for. A file missing or damaged
//! comes back from a build that holds it, or from the server's resource, when one does: those
//! copies are named by the same digest in their manifests. The server's resource is read through a
//! confined tree of the server folder, which follows no link nor junction.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use observer_domain::clothing::{Item, MissingFile, StoreHealth};
use sha2::{Digest, Sha256};

use super::{Result, Store, StoredVersion, digest_of, hex, is_digest, read_json, sharded, write_atomic};
use crate::build::{self, Manifest};
use crate::resource::ResourceFiles;

/// Every file a garment names: its models, its textures and its Gen9 files.
pub fn item_files(item: &Item) -> Vec<&str> {
    let mut files: Vec<&str> = item
        .asset
        .iter()
        .chain(item.first_person.iter())
        .chain(item.physics.iter())
        .chain(item.alternates.iter())
        .chain(item.textures.iter().filter_map(|texture| texture.asset.as_ref()))
        .map(String::as_str)
        .collect();
    if let Some(enhanced) = &item.enhanced {
        files.extend(
            enhanced
                .asset
                .iter()
                .chain(enhanced.first_person.iter())
                .chain(enhanced.alternates.iter())
                .chain(enhanced.textures.iter().flatten())
                .map(String::as_str),
        );
    }
    files
}

/// Where the files a manifest names lie: a build in the store, or a resource of the server.
enum Copies<'a> {
    Build(&'a Path),
    Resource(&'a ResourceFiles),
}

impl Copies<'_> {
    fn read(&self, relative: &str) -> Option<Vec<u8>> {
        match self {
            Self::Build(folder) => fs::read(folder.join(relative)).ok(),
            Self::Resource(files) => files.read(relative).ok(),
        }
    }
}

fn digest_of_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Some(hex(&hasher.finalize()))
}

impl Store {
    /// The files the garments of every version and every trash name, with the projects naming
    /// each; the deleted projects' too.
    fn named_by_garments(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut named: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut items: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for folder in ["projects", "trash"] {
            let Ok(projects) = fs::read_dir(self.root.join(folder)) else {
                continue;
            };
            for project in projects.flatten() {
                let id = project.file_name().to_string_lossy().into_owned();
                if let Ok(versions) = fs::read_dir(project.path().join("versions")) {
                    for version in versions.flatten() {
                        if let Ok(stored) = read_json::<StoredVersion>(&version.path()) {
                            for item in stored.items {
                                items.entry(item).or_default().insert(id.clone());
                            }
                        }
                    }
                }
                if let Ok(trash) = read_json::<Vec<observer_domain::clothing::TrashEntry>>(
                    &project.path().join("trash.json"),
                ) {
                    for entry in trash {
                        for file in item_files(&entry.item) {
                            named.entry(file.to_owned()).or_default().insert(id.clone());
                        }
                    }
                }
            }
        }
        for (digest, projects) in items {
            let Ok(item) = self.get_item(&digest) else {
                continue;
            };
            for file in item_files(&item) {
                named
                    .entry(file.to_owned())
                    .or_default()
                    .extend(projects.iter().cloned());
            }
        }
        named
    }

    /// The builds the store keeps, each folder with its manifest.
    fn kept_builds(&self) -> Vec<(PathBuf, Manifest)> {
        let mut builds = Vec::new();
        let Ok(projects) = fs::read_dir(self.root.join("projects")) else {
            return builds;
        };
        for project in projects.flatten() {
            let Ok(entries) = fs::read_dir(project.path().join("builds")) else {
                continue;
            };
            for entry in entries.flatten() {
                let folder = entry.path();
                if folder.is_dir()
                    && let Some(manifest) = build::read_manifest(&folder)
                {
                    builds.push((folder, manifest));
                }
            }
        }
        builds
    }

    /// Checks the store; with `repair`, a file missing or damaged comes back from a copy named by
    /// the same digest in a build or in `elsewhere`, a resource of the server with its manifest.
    pub fn check_health(&self, repair: bool, elsewhere: &[(ResourceFiles, Manifest)]) -> Result<StoreHealth> {
        let mut health = StoreHealth::default();
        let mut damaged = BTreeSet::new();
        let blobs = self.root.join("blobs");
        if let Ok(shards) = fs::read_dir(&blobs) {
            for shard in shards.flatten().filter(|shard| shard.path().is_dir()) {
                let Ok(files) = fs::read_dir(shard.path()) else {
                    continue;
                };
                for file in files.flatten() {
                    let name = file.file_name().to_string_lossy().into_owned();
                    if !is_digest(&name) {
                        continue;
                    }
                    health.files += 1;
                    health.bytes += file.metadata().map_or(0, |metadata| metadata.len());
                    if digest_of_file(&file.path()).as_deref() != Some(name.as_str()) {
                        damaged.insert(name);
                    }
                }
            }
        }
        let named = self.named_by_garments();
        let mut wanted: BTreeSet<String> = damaged.clone();
        for (digest, projects) in &named {
            if !sharded(&blobs, digest, "").is_file() {
                wanted.insert(digest.clone());
                health.missing.push(MissingFile {
                    digest: digest.clone(),
                    project_ids: projects.iter().cloned().collect(),
                });
            }
        }
        health.damaged = damaged.into_iter().collect();
        if !repair || wanted.is_empty() {
            return Ok(health);
        }
        let kept = self.kept_builds();
        let builds = kept
            .iter()
            .map(|(folder, manifest)| (Copies::Build(folder), manifest));
        let resources = elsewhere
            .iter()
            .map(|(files, manifest)| (Copies::Resource(files), manifest));
        for (copies, manifest) in builds.chain(resources) {
            for (relative, (digest, _)) in &manifest.files {
                if !wanted.contains(digest) {
                    continue;
                }
                let Some(bytes) = copies.read(relative).filter(|bytes| digest_of(bytes) == *digest) else {
                    continue;
                };
                write_atomic(&sharded(&blobs, digest, ""), &bytes)?;
                wanted.remove(digest);
                health.repaired.push(digest.clone());
            }
        }
        health.repaired.sort();
        Ok(health)
    }
}
