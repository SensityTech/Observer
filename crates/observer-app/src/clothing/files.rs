//! Where a project's builds and deployments lie, in Observer's data folder and in the server's,
//! and the resources of the server folder that stream clothing.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use observer_clothing::build::Manifest;
use observer_clothing::deploy::{self, FromBuild, Places};
use observer_clothing::resource::ReparsePoints;
use observer_clothing::store::{Record as StoredRecord, Store};
use observer_domain::clothing::{Deployment, Project, ResourceCandidate};
use observer_platform::{ConfinedTree, EntryKind, RelativePath};

use super::hook::PreparedBuild;
use super::store_error;
use crate::{Error, OwnPaths};

pub use observer_clothing::rules::clean_category;

pub fn joined(category: &str, resource: &str) -> String {
    if category.is_empty() {
        resource.to_owned()
    } else {
        format!("{category}/{resource}")
    }
}

/// `[clothes]/sensity_vestium` as its category and its resource, both checked.
pub fn split_resource_path(path: &str) -> Option<(String, String)> {
    let path = path.replace('\\', "/");
    let (category, resource) = match path.trim_matches('/').rsplit_once('/') {
        Some((category, resource)) => (category.to_owned(), resource.to_owned()),
        None => (String::new(), path.trim_matches('/').to_owned()),
    };
    let category = clean_category(&category)?;
    observer_clothing::rules::valid_name(&resource).then_some((category, resource))
}

pub fn resource_folder(server: &Path, category: &str, resource: &str) -> PathBuf {
    let mut folder = server.join("resources");
    for part in category.split('/').filter(|part| !part.is_empty()) {
        folder.push(part);
    }
    folder.join(resource)
}

pub fn places(server: &Path, project: &Project) -> Places {
    Places::new(server, &project.category, &project.resource, &project.id)
}

/// Whether a deployment may move what lies at the project's place: nothing, or the resource it put
/// there or took over there. A project from before places were kept owns the one it deployed to or
/// took over.
pub fn may_replace(store: &Store, record: &StoredRecord, project: &Project, places: &Places) -> bool {
    if !deploy::occupied(places) {
        return true;
    }
    match &record.placed {
        Some(at) => *at == joined(&project.category, &project.resource),
        None => deployed_manifest(store, &record.id).is_some(),
    }
}

/// Whether a deployment would write one of Observer's own folders: the resource, or the work
/// folder beside it, inside one of them or holding one.
pub fn touches_own(places: &Places, own: &OwnPaths) -> bool {
    let work = places
        .prepared
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    own.paths().iter().any(|path| {
        [&places.resource, &work]
            .iter()
            .any(|target| target.starts_with(path) || path.starts_with(target))
    })
}

pub fn build_folder(store: &Store, id: &str, version: u32) -> Result<PathBuf, Error> {
    let folder = store.project_folder(id).map_err(store_error)?.join("builds");
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join(format!("{version:06}")))
}

fn deployed_manifest_path(store: &Store, id: &str) -> Option<PathBuf> {
    store
        .project_folder(id)
        .ok()
        .map(|folder| folder.join("deployed.manifest.json"))
}

/// The collections a kept build of the project or its deployed resource holds, by their YMT's
/// name, `mp_m_freemode_01_mp_m_<collection>.ymt`, in lower case.
pub fn built_collections(store: &Store, id: &str) -> std::collections::HashSet<String> {
    let mut manifests: Vec<Manifest> = deployed_manifest(store, id).into_iter().collect();
    if let Some(builds) = store.project_folder(id).ok().map(|folder| folder.join("builds"))
        && let Ok(entries) = std::fs::read_dir(builds)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.to_string_lossy().ends_with(".manifest.json")
                && let Some(manifest) = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            {
                manifests.push(manifest);
            }
        }
    }
    manifests
        .iter()
        .flat_map(|manifest| manifest.files.keys())
        .filter_map(|path| {
            let name = path.rsplit('/').next()?.to_ascii_lowercase();
            let rest = name
                .strip_prefix("mp_m_freemode_01_mp_m_")
                .or_else(|| name.strip_prefix("mp_f_freemode_01_mp_f_"))?;
            Some(rest.strip_suffix(".ymt")?.to_owned())
        })
        .collect()
}

/// What the server's resource holds, as the latest deployment or the take-over left it.
pub fn deployed_manifest(store: &Store, id: &str) -> Option<Manifest> {
    let path = deployed_manifest_path(store, id)?;
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn save_deployed_manifest(store: &Store, id: &str, manifest: &Manifest) -> Result<(), Error> {
    let Some(path) = deployed_manifest_path(store, id) else {
        return Ok(());
    };
    observer_clothing::store::write_atomic(&path, &serde_json::to_vec(manifest).unwrap_or_default())
        .map_err(store_error)
}

/// A taken-over resource's files, by their path in it with their digest and size, as the first
/// deployment compares with.
pub fn remember_deployed(
    store: &Store,
    id: &str,
    files: &HashMap<String, (String, u64)>,
) -> Result<(), Error> {
    let manifest = Manifest {
        files: files
            .iter()
            .map(|(path, kept)| (path.clone(), kept.clone()))
            .collect(),
    };
    save_deployed_manifest(store, id, &manifest)
}

fn deployments_path(store: &Store, id: &str) -> Option<PathBuf> {
    store
        .project_folder(id)
        .ok()
        .map(|folder| folder.join("deployments.json"))
}

/// Every deployment, the latest first.
pub fn deployments(store: &Store, id: &str) -> Vec<Deployment> {
    deployments_path(store, id)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_deployments(store: &Store, id: &str, deployments: &[Deployment]) -> Result<(), Error> {
    let Some(path) = deployments_path(store, id) else {
        return Ok(());
    };
    observer_clothing::store::write_atomic(&path, &serde_json::to_vec_pretty(deployments).unwrap_or_default())
        .map_err(store_error)
}

/// The build a new build of `version` starts from, and changes only what changed in: `version`'s
/// own, as a build before left it, or else the latest before it with its manifest, when it is not
/// the deployed one.
pub fn earlier_build(store: &Store, id: &str, version: u32, deployed: Option<u32>) -> Option<PathBuf> {
    let folder = store.project_folder(id).ok()?.join("builds");
    let own = folder.join(format!("{version:06}"));
    if observer_clothing::build::read_manifest(&own).is_some() {
        return Some(own);
    }
    std::fs::read_dir(&folder)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        .filter(|number| *number < version && Some(*number) != deployed)
        .max()
        .map(|number| folder.join(format!("{number:06}")))
        .filter(|path| observer_clothing::build::read_manifest(path).is_some())
}

/// Keeps the latest build and the deployed one, and drops the others.
pub fn sweep_builds(store: &Store, id: &str, latest: u32, deployed: Option<u32>) {
    let Ok(folder) = store.project_folder(id).map(|folder| folder.join("builds")) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let number = name.split('.').next().and_then(|stem| stem.parse::<u32>().ok());
        if number.is_some_and(|number| number == latest || Some(number) == deployed) {
            continue;
        }
        let path = entry.path();
        let _ = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
    }
}

/// Prepares the build beside the server's resource, for the next start.
pub fn prepare(
    store: &Store,
    server: &Path,
    project: &Project,
    version: u32,
    build: &Path,
    manifest: &Manifest,
    from_build: FromBuild,
) -> Result<(), Error> {
    let places = places(server, project);
    let (record, _) = store.head(&project.id).map_err(store_error)?;
    let deployed =
        deployed_manifest(store, &project.id).filter(|_| may_replace(store, &record, project, &places));
    let cancel = AtomicBool::new(false);
    let deploy_error = |error: deploy::DeployError| Error::Io(std::io::Error::other(error.to_string()));
    // What the prepared folder holds is trusted only while its record stands: the record goes
    // before the folder changes.
    let held = deploy::read_record(&places)
        .and_then(|bytes| serde_json::from_slice::<PreparedBuild>(&bytes).ok())
        .map(|earlier| earlier.manifest);
    deploy::remove_record(&places).map_err(deploy_error)?;
    deploy::prepare(
        &places,
        build,
        manifest,
        deployed.as_ref(),
        held.as_ref(),
        from_build,
        &cancel,
    )
    .map_err(deploy_error)?;
    let prepared = PreparedBuild {
        version,
        manifest: manifest.clone(),
    };
    deploy::write_record(&places, &serde_json::to_vec(&prepared).unwrap_or_default()).map_err(deploy_error)
}

/// The most folders a search of `resources/` opens: a server holds a few hundred resources.
const MOST_FOLDERS: usize = 20_000;

/// The resources under the server folder's `resources/` whose `stream/` holds clothing of the
/// freemode peds, by their path below it. A link or a junction is neither followed nor listed.
pub fn candidates(server: &Path, managed: &BTreeSet<String>) -> Vec<ResourceCandidate> {
    let (Ok(tree), Ok(resources)) = (ConfinedTree::open(server), RelativePath::new(["resources"])) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut queue = vec![(resources, String::new())];
    let mut opened = 0;
    while let Some((folder, relative)) = queue.pop() {
        opened += 1;
        if opened > MOST_FOLDERS {
            break;
        }
        // A listing keeps a file other hard links share, as a deployed resource's share its build's.
        let Ok(entries) = tree.open_folder(&folder).and_then(|open| tree.list(&open)) else {
            continue;
        };
        let holds = |name: &str, kind: EntryKind| {
            entries
                .iter()
                .any(|entry| entry.kind == kind && same_name(&entry.name, name))
        };
        if holds("fxmanifest.lua", EntryKind::File) || holds("__resource.lua", EntryKind::File) {
            if holds("stream", EntryKind::Folder)
                && let Some(candidate) = candidate(&tree, &folder, &relative, managed)
            {
                found.push(candidate);
            }
            continue;
        }
        for entry in entries
            .into_iter()
            .filter(|entry| entry.kind == EntryKind::Folder)
        {
            let Ok(inner) = folder.join(&entry.name) else {
                continue;
            };
            let path = if relative.is_empty() {
                entry.name
            } else {
                format!("{relative}/{}", entry.name)
            };
            queue.push((inner, path));
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Whether two names are one to the server's file system: case aside on Windows.
fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn candidate(
    tree: &ConfinedTree,
    folder: &RelativePath,
    relative: &str,
    managed: &BTreeSet<String>,
) -> Option<ResourceCandidate> {
    let stream = folder.join("stream").ok()?;
    let (mut models, mut textures, mut ymts) = (0_u32, 0_u32, 0_u32);
    for path in observer_clothing::resource::files_below(tree, &stream, ReparsePoints::Skip).ok()? {
        let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
        let freemode = name.starts_with("mp_m_freemode_01") || name.starts_with("mp_f_freemode_01");
        if !freemode {
            continue;
        }
        match Path::new(&name).extension().and_then(|ext| ext.to_str()) {
            Some("ydd") => models += 1,
            Some("ytd") => textures += 1,
            Some("ymt") => ymts += 1,
            _ => {}
        }
    }
    (models > 0 || ymts > 0).then(|| ResourceCandidate {
        path: relative.to_owned(),
        models,
        textures,
        ymts,
        managed: managed.contains(relative),
    })
}

fn thumbnail_path(store: &Store, digest: &str) -> Option<PathBuf> {
    observer_clothing::store::is_digest(digest).then(|| {
        store
            .root()
            .join("thumbnails")
            .join(&digest[..2])
            .join(format!("{digest}.png"))
    })
}

/// A texture's thumbnail, made once and kept.
pub fn thumbnail(store: &Store, digest: &str) -> Option<Vec<u8>> {
    std::fs::read(thumbnail_path(store, digest)?).ok()
}

pub fn keep_thumbnail(store: &Store, digest: &str, png: &[u8]) {
    let Some(path) = thumbnail_path(store, digest) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, png);
}

/// The thumbnail of each garment's first texture, made at the build when it is missing.
pub fn make_thumbnails(store: &Store, project: &Project) {
    let mut missing: Vec<&str> = project
        .items
        .iter()
        .filter(|item| !item.is_dummy())
        .filter_map(|item| item.textures.iter().find_map(|texture| texture.asset.as_deref()))
        .filter(|digest| thumbnail_path(store, digest).is_some_and(|path| !path.is_file()))
        .collect();
    missing.sort_unstable();
    missing.dedup();
    observer_clothing::work::each(&missing, |digest| {
        let Ok(bytes) = store.read_blob(digest) else {
            return;
        };
        if let Ok(png) =
            observer_clothing::preview::texture_png(&bytes, observer_clothing::preview::THUMBNAIL)
        {
            keep_thumbnail(store, digest, &png);
        }
    });
}

/// A build's folder as a zip under `exports/`, its files under the resource's name: the models and
/// textures stored as they are, the text deflated. The project's older exports go.
pub fn export_zip(
    store: &Store,
    id: &str,
    resource: &str,
    folder: &Path,
    version: u32,
) -> Result<PathBuf, Error> {
    use std::io::Write as _;
    use zip::write::SimpleFileOptions;
    let exports = store.root().join("exports");
    std::fs::create_dir_all(&exports)?;
    let prefix = format!("{id}-");
    for entry in std::fs::read_dir(&exports)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let target = exports.join(format!("{id}-{version:06}.zip"));
    let partial = target.with_extension("partial");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&partial)?);
    let mut files = Vec::new();
    walk(folder, folder, &mut files)?;
    files.sort();
    for relative in files {
        let packed = [".ydd", ".ytd", ".yld", ".ymt", ".rpf"]
            .iter()
            .any(|extension| relative.to_ascii_lowercase().ends_with(extension));
        let options = SimpleFileOptions::default()
            .compression_method(if packed {
                zip::CompressionMethod::Stored
            } else {
                zip::CompressionMethod::Deflated
            })
            .large_file(true);
        writer
            .start_file(format!("{resource}/{relative}"), options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        writer.write_all(&std::fs::read(folder.join(&relative))?)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&partial, &target)?;
    Ok(target)
}

fn walk(root: &Path, folder: &Path, found: &mut Vec<String>) -> Result<(), Error> {
    for entry in std::fs::read_dir(folder)?.flatten() {
        let path = entry.path();
        if observer_clothing::work::is_folder(&entry) {
            walk(root, &path, found)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}
