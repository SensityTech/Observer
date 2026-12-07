//! A project's build written into a folder: the resource FiveM loads, from the plan, the project's
//! files and the data files the output templates render. A build goes to a temporary folder and is
//! renamed into place once whole; its manifest, beside it, lists every file with its digest, which
//! is what a deployment compares to change only what changed.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use or_io::decl::File as _;
use or_io::gta5::{GtaDrawable, PgDictionary};
use serde::{Deserialize, Serialize};

use observer_domain::clothing::{AssetFacts, BuildWarning, ClothingTarget, Item, Project};
use or_io::gta5::shaders::shader_defs::ParamRemap;

use crate::output::{self, Options};
use crate::plan::{self, BuildPlan};
use crate::store::{self, Store, StoreError};
use crate::ymt::YmtError;

/// The files of a built resource, by their path in it, with their digest and size.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub files: BTreeMap<String, (String, u64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Built {
    pub version: u32,
    pub files: u32,
    pub bytes: u64,
    pub warnings: Vec<BuildWarning>,
    /// The files written or linked anew; the others were left as the build before had them.
    #[serde(default)]
    pub written: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Ymt(#[from] YmtError),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("the build was cancelled")]
    Cancelled,
    #[error("{asset} cannot be laid out for Enhanced: {source}")]
    Convert { asset: String, source: or_io::Error },
    #[error("format {name}: {error}")]
    Format {
        name: String,
        error: crate::formats::FormatError,
    },
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> BuildError + '_ {
    move |source| BuildError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// The empty drawable dictionary streamed at a place Rockstar keeps, so that the game does not
/// number the drawables after it down. Observer's own bytes, written by `or-io`.
pub fn stub_ydd() -> Result<Vec<u8>, or_io::Error> {
    PgDictionary::<GtaDrawable>::default().to_bytes()
}

/// What a build adds beside the plan's files: the data files rendered from the output templates
/// and the scripts that expose them.
pub struct Extras {
    pub files: Vec<(String, Vec<u8>)>,
    pub manifest_lines: Vec<String>,
}

struct Writer<'a> {
    root: PathBuf,
    manifest: Manifest,
    cancel: &'a AtomicBool,
    /// Files written, out of about how many the build writes.
    progress: &'a (dyn Fn(u32, u32) + Sync),
    total: u32,
    /// The project's files to link, by their path in the build and their digest.
    pending: Vec<(String, String)>,
    /// What the folder already holds, from the build it was before: a file left with the same
    /// digest is not written again.
    held: Manifest,
    written: u32,
}

impl Writer<'_> {
    fn wrote(&self) {
        let done = u32::try_from(self.manifest.files.len()).unwrap_or(u32::MAX);
        (self.progress)(done.min(self.total.saturating_sub(1)), self.total);
    }

    fn put(&mut self, relative: &str, bytes: &[u8]) -> Result<(), BuildError> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(BuildError::Cancelled);
        }
        let digest = store::digest_of(bytes);
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if self
            .held
            .files
            .get(relative)
            .is_none_or(|(held, _)| *held != digest)
        {
            let path = self.root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(io_error(parent))?;
            }
            unlink(&path)?;
            fs::write(&path, bytes).map_err(io_error(&path))?;
            self.written += 1;
        }
        self.manifest.files.insert(relative.to_owned(), (digest, size));
        self.wrote();
        Ok(())
    }

    /// A file of the project, linked once the plan is laid out, with the others at once; one the
    /// folder holds already, the same, is left.
    fn link(&mut self, relative: &str, digest: &str) {
        if let Some((held, size)) = self.held.files.get(relative)
            && held == digest
        {
            self.manifest
                .files
                .insert(relative.to_owned(), (digest.to_owned(), *size));
            return;
        }
        self.pending.push((relative.to_owned(), digest.to_owned()));
    }

    /// Takes away the files the folder held that the build no longer writes.
    fn drop_stale(&self) -> Result<(), BuildError> {
        for relative in self.held.files.keys() {
            if !self.manifest.files.contains_key(relative) {
                unlink(&self.root.join(relative))?;
            }
        }
        Ok(())
    }

    /// Every file of the project the plan streams, hard-linked when the store is on the same volume
    /// and copied when it is not, on several threads.
    fn link_pending(&mut self, store: &Store) -> Result<(), BuildError> {
        let pending = std::mem::take(&mut self.pending);
        self.written += u32::try_from(pending.len()).unwrap_or(u32::MAX);
        let mut folders: Vec<PathBuf> = pending
            .iter()
            .filter_map(|(relative, _)| self.root.join(relative).parent().map(Path::to_path_buf))
            .collect();
        folders.sort();
        folders.dedup();
        for folder in &folders {
            fs::create_dir_all(folder).map_err(io_error(folder))?;
        }
        let done =
            std::sync::atomic::AtomicU32::new(u32::try_from(self.manifest.files.len()).unwrap_or(u32::MAX));
        let (root, cancel, progress, total) = (&self.root, self.cancel, self.progress, self.total);
        let sizes = crate::work::each(&pending, |(relative, digest)| {
            if cancel.load(Ordering::Relaxed) {
                return Err(BuildError::Cancelled);
            }
            let from = store.blob_path(digest)?;
            let path = root.join(relative);
            unlink(&path)?;
            if fs::hard_link(&from, &path).is_err() {
                fs::copy(&from, &path).map_err(io_error(&path))?;
            }
            let size = fs::metadata(&path).map_err(io_error(&path))?.len();
            let now = done.fetch_add(1, Ordering::Relaxed) + 1;
            if now % 256 == 0 {
                progress(now.min(total.saturating_sub(1)), total);
            }
            Ok(size)
        });
        for ((relative, digest), size) in pending.into_iter().zip(sizes) {
            self.manifest.files.insert(relative, (digest, size?));
        }
        self.wrote();
        Ok(())
    }
}

/// A file taken away, whether or not it was there; never written through, since a build's files
/// are hard links to the store's.
fn unlink(path: &Path) -> Result<(), BuildError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(io_error(path)(error)),
        _ => Ok(()),
    }
}

/// Writes the build of `project` at `version` into `target`, through a temporary folder beside it.
/// `earlier`, an earlier build whose folder is no longer wanted or `target` itself as a build before
/// left it, becomes that folder: only the files whose digest changed are written, and the ones the
/// build no longer holds go.
#[expect(clippy::too_many_arguments, reason = "the build's inputs, each its own")]
pub fn write(
    project: &Project,
    version: u32,
    store: &Store,
    extras: &Extras,
    target: &Path,
    earlier: Option<&Path>,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u32, u32) + Sync),
) -> Result<(Built, Manifest), BuildError> {
    let plan = plan::plan(project);
    let temporary = target.with_extension("building");
    if temporary.exists() {
        fs::remove_dir_all(&temporary).map_err(io_error(&temporary))?;
    }
    let mut held = Manifest::default();
    if let Some(earlier) = earlier.filter(|earlier| earlier.is_dir())
        && let Some(manifest) = read_manifest(earlier)
    {
        // The manifest goes first: a folder left half changed is never taken for that build.
        let path = manifest_of(earlier);
        fs::remove_file(&path).map_err(io_error(&path))?;
        if fs::rename(earlier, &temporary).is_ok() {
            held = manifest;
        } else {
            // Windows refuses to move a folder while another program holds one of its files, as a
            // scanner does right after a build: this one is written whole, the earlier one stays.
            let bytes = serde_json::to_vec(&manifest).unwrap_or_default();
            fs::write(&path, bytes).map_err(io_error(&path))?;
        }
    }
    let streamed: usize = plan
        .genders
        .iter()
        .map(|gender| gender.stubs.len() + gender.stream.len())
        .sum();
    let targets = if project.target == ClothingTarget::Both {
        2
    } else {
        1
    };
    let mut writer = Writer {
        root: temporary.clone(),
        manifest: Manifest::default(),
        cancel,
        progress,
        total: u32::try_from(streamed * targets + 16).unwrap_or(u32::MAX),
        pending: Vec::new(),
        held,
        written: 0,
    };
    write_plan(&plan, project, store, extras, &mut writer)?;
    writer.link_pending(store)?;
    writer.drop_stale()?;
    let manifest_path = manifest_of(target);
    let bytes = serde_json::to_vec(&writer.manifest).unwrap_or_default();
    fs::write(&manifest_path, bytes).map_err(io_error(&manifest_path))?;
    if target.exists() {
        fs::remove_dir_all(target).map_err(io_error(target))?;
    }
    fs::rename(&temporary, target).map_err(io_error(target))?;
    let built = Built {
        version,
        files: u32::try_from(writer.manifest.files.len()).unwrap_or(u32::MAX),
        bytes: writer.manifest.files.values().map(|(_, size)| size).sum(),
        warnings: plan.warnings,
        written: writer.written,
    };
    Ok((built, writer.manifest))
}

fn write_plan(
    plan: &BuildPlan,
    project: &Project,
    store: &Store,
    extras: &Extras,
    writer: &mut Writer<'_>,
) -> Result<(), BuildError> {
    let options = Options {
        skip_alternate_variations: project.options.skip_alternate_variations,
    };
    let lines: Vec<&str> = extras.manifest_lines.iter().map(String::as_str).collect();
    // The formats render the dump and the hidden places, as Vestium's or as the owner changed them.
    let formatted = [crate::formats::DUMP, crate::formats::HIDDEN_INDEXES];
    for (name, content) in output::text_files(plan, options, &lines) {
        if !formatted.contains(&name.as_str()) {
            writer.put(&name, content.as_bytes())?;
        }
    }
    let context = crate::formats::context(plan);
    for format in crate::formats::of(project.formats.as_ref())
        .iter()
        .filter(|format| format.enabled)
    {
        let output = crate::formats::render(format, &context).map_err(|error| BuildError::Format {
            name: format.name.clone(),
            error,
        })?;
        writer.put(&format.file, output.as_bytes())?;
    }
    for (name, bytes) in &extras.files {
        writer.put(name, bytes)?;
    }
    let ymts = output::ymt_files(plan)?;
    if project.target != ClothingTarget::Enhanced {
        let stub = stub_ydd().map_err(YmtError::Write)?;
        for (name, bytes) in &ymts {
            writer.put(&format!("stream/{name}"), bytes)?;
        }
        for gender in &plan.genders {
            for stub_path in &gender.stubs {
                writer.put(&format!("stream/{stub_path}"), &stub)?;
            }
            for copy in &gender.stream {
                writer.link(&format!("stream/{}", copy.target), &copy.asset);
            }
        }
    }
    if project.target != ClothingTarget::Legacy {
        write_enhanced(plan, project, store, &ymts, writer)?;
    }
    Ok(())
}

/// The Gen9 file the garment carries for one of its Legacy files.
fn carried(item: &Item, asset: &str) -> Option<String> {
    let files = item.enhanced.as_ref()?;
    if item.asset.as_deref() == Some(asset) {
        return files.asset.clone();
    }
    if item.first_person.as_deref() == Some(asset) {
        return files.first_person.clone();
    }
    if let Some(index) = item.alternates.iter().position(|alternate| alternate == asset) {
        return files.alternates.get(index).cloned();
    }
    let index = item
        .textures
        .iter()
        .position(|texture| texture.asset.as_deref() == Some(asset))?;
    files.textures.get(index).cloned().flatten()
}

/// A Legacy `.ytd` as Enhanced lays it out, made once and kept by the digest of its source.
fn converted_texture(store: &Store, digest: &str) -> Result<String, BuildError> {
    if let Some(known) = store.converted(digest) {
        return Ok(known);
    }
    let bytes = store.read_blob(digest)?;
    let retargeted = or_io::gta5::retarget::retarget_file("texture.ytd", &bytes, &ParamRemap::default())
        .map_err(|source| BuildError::Convert {
            asset: digest.to_owned(),
            source,
        })?;
    let converted = store.add_bytes(&retargeted.bytes)?;
    store.remember_converted(digest, &converted)?;
    Ok(converted)
}

/// `stream_enhanced/`, which FiveM for GTAV Enhanced streams in place of `stream/`: each garment's
/// Gen9 files, its own or carried beside, its Legacy textures converted, and the same YMTs.
fn write_enhanced(
    plan: &BuildPlan,
    project: &Project,
    store: &Store,
    ymts: &[(String, Vec<u8>)],
    writer: &mut Writer<'_>,
) -> Result<(), BuildError> {
    for (name, bytes) in ymts {
        writer.put(&format!("stream_enhanced/{name}"), bytes)?;
    }
    let stub = stub_ydd_gen9().map_err(YmtError::Write)?;
    let items: std::collections::HashMap<&str, &Item> = project
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    for gender in &plan.genders {
        for stub_path in &gender.stubs {
            writer.put(&format!("stream_enhanced/{stub_path}"), &stub)?;
        }
        for copy in &gender.stream {
            let item = items.get(copy.item_id.as_str()).copied();
            let gen9 = matches!(
                store.facts(&copy.asset),
                Some(AssetFacts::Model { enhanced: true, .. } | AssetFacts::Textures { enhanced: true, .. })
            );
            let source = match item.and_then(|item| carried(item, &copy.asset)) {
                Some(carried) => carried,
                None if gen9 => copy.asset.clone(),
                None if copy.target.to_ascii_lowercase().ends_with(".ytd") => {
                    converted_texture(store, &copy.asset)?
                }
                None => copy.asset.clone(),
            };
            writer.link(&format!("stream_enhanced/{}", copy.target), &source);
        }
    }
    Ok(())
}

/// The empty drawable dictionary at a place Rockstar keeps, as Enhanced lays it out.
pub fn stub_ydd_gen9() -> Result<Vec<u8>, or_io::Error> {
    PgDictionary::<GtaDrawable<or_io::decl::Gen9>>::default().to_bytes()
}

/// The manifest of a build lies beside its folder, never in the resource the server loads.
pub fn manifest_of(folder: &Path) -> PathBuf {
    folder.with_extension("manifest.json")
}

pub fn read_manifest(folder: &Path) -> Option<Manifest> {
    serde_json::from_slice(&fs::read(manifest_of(folder)).ok()?).ok()
}

/// An empty texture dictionary, as Legacy lays it out: what tests stream where a texture goes.
pub fn empty_texture_dictionary() -> Result<Vec<u8>, or_io::Error> {
    PgDictionary::<or_io::gta5::gen8::GrcTexture>::default().to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_drawable_dictionary_reads_back_empty() {
        let bytes = stub_ydd().expect("written");
        let read = or_io::from_bytes_as(&bytes, "ydd").expect("it reads");
        let or_io::Asset::DrawableDict(dict) = read else {
            panic!("a drawable dictionary")
        };
        assert_eq!(dict.entries.len(), 0);
    }
}
