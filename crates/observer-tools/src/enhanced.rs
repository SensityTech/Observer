//! The report on moving a server to FiveM for GTAV Enhanced: what in its resources, its cfg and its
//! folder will not pass as is on cfx-server. It only reads. Each rule follows Cfx.re's page « What's
//! Changed in FiveM for GTAV Enhanced » or what a real cfx-server logged on 2026-12-04, and says
//! which in [`observer_domain::readiness::ReadinessRule`].
//!
//! Of a resource, the report reads the manifest, lists the folder (`stream/`, `stream_enhanced/`,
//! hidden folders and `node_modules` aside), and reads the Lua and JavaScript scripts the manifest
//! names and the pages and scripts its UI ships. Resources are read on a few threads at once.

pub mod cfg;
pub mod scripts;
pub mod ui;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use jiff::Timestamp;
use observer_domain::edition::Edition;
use observer_domain::launch::OneSync;
use observer_domain::readiness::{
    MAX_FINDINGS, MAX_NOTES, ReadinessCounts, ReadinessFinding, ReadinessNote, ReadinessNoteKind,
    ReadinessReport, ReadinessResource, ReadinessRule, ReadinessSeverity,
};
use observer_domain::server_data::CfgFileState;
use observer_fxserver::cfg::Scan;
use observer_fxserver::command;

use crate::glob::{self, Folders};
use crate::manifest::{Entry, Manifest, NoteKind};
use crate::resources::{self, Error, ManifestState, Resource, ServerIndex, Starts, Status};
use scripts::{Language, Token};

/// The most files listed in one resource's folder, assets aside.
const MAX_FILES: usize = 50_000;
/// The largest script or UI file read: bundled scripts reach a few megabytes.
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// The threads that read resources at once.
const MAX_THREADS: usize = 4;
/// Audio data file types whose files cfx-server reported missing on 2026-12-04 (`references data
/// file '…' of type 'AUDIO_GAMEDATA' that does not exist`), where FXServer loads them: the manifest
/// names `a_game.dat`, the folder holds the Gen8 `a_game.dat151.rel`.
const AUDIO_MEASURED: [&str; 2] = ["AUDIO_GAMEDATA", "AUDIO_DYNAMIXDATA"];
/// The builders FXServer ships as system resources, which cfx-server's `system_resources` lacks.
const BUILDERS: [&str; 2] = ["yarn", "webpack"];

/// What the report reads besides the folder.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    pub folder: &'a Path,
    pub edition: Edition,
    /// The scan of the server's cfg, none when it could not be read.
    pub cfg: Option<&'a Scan>,
    /// The selected build's `system_resources` folder, which the cfg may start from.
    pub system_resources: Option<&'a Path>,
    /// Observer's own OneSync setting, which it passes to FXServer at every launch.
    pub onesync: Option<OneSync>,
    /// Observer's extra launch arguments, each `+set <name> <value>`.
    pub extra_arguments: &'a [(String, String)],
}

/// Reads the server and reports what will not pass as is on Enhanced.
pub fn report(input: &Input<'_>, cancel: &AtomicBool) -> Result<ReadinessReport, Error> {
    let began = Instant::now();
    let starts = match input.cfg {
        Some(scan) => Starts::from_scan(scan, input.system_resources),
        None => Starts::AllResources,
    };
    let index = ServerIndex::resources_only(input.folder, input.edition, &starts, cancel)?;
    let mut book = Book::default();
    if input.cfg.is_none() {
        book.note(ReadinessNoteKind::CfgUnread, None, None);
    }
    let read: Vec<&Resource> = index
        .resources()
        .iter()
        .filter(|resource| {
            matches!(
                resource.status,
                Status::Started | Status::Stopped | Status::Refused
            )
        })
        .collect();
    let scanned = scan_all(input.folder, &read, cancel)?;
    let mut files_read = 0;
    let mut nui: HashMap<String, bool> = HashMap::new();
    let mut calls = Vec::new();
    for found in &scanned {
        files_read += found.files_read;
        if found.callbacks {
            nui.insert(found.name.to_ascii_lowercase(), found.strict);
        }
        calls.extend(found.calls.iter().cloned());
    }
    for found in scanned {
        for finding in found.findings {
            book.add(finding);
        }
        for (kind, path) in found.notes {
            book.note(kind, Some(found.name.clone()), path);
        }
    }
    for call in calls {
        if call.target == call.resource.to_ascii_lowercase() || nui.get(&call.target) != Some(&true) {
            continue;
        }
        book.add(ReadinessFinding {
            rule: ReadinessRule::NuiOtherResource,
            severity: ReadinessSeverity::Blocking,
            resource: Some(call.resource),
            file: Some(call.file),
            line: Some(call.line),
            subject: Some(call.target),
            count: 1,
        });
    }
    if let Some(scan) = input.cfg {
        read_cfg(input.folder, scan, &mut book);
    }
    read_launch(input, &mut book);
    read_database(input.folder, &mut book);
    let started: HashSet<usize> = index.started().iter().copied().collect();
    let resources = index
        .resources()
        .iter()
        .enumerate()
        .filter(|(_, resource)| {
            matches!(
                resource.status,
                Status::Started | Status::Stopped | Status::Refused
            )
        })
        .map(|(at, resource)| ReadinessResource {
            name: resource.name.clone(),
            path: resource.path.clone(),
            started: started.contains(&at) || resource.status == Status::Started,
        })
        .collect();
    Ok(book.finish(
        input.edition,
        resources,
        files_read,
        u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
    ))
}

/// Findings and notes as they come, sorted and counted at the end.
#[derive(Default)]
struct Book {
    findings: Vec<ReadinessFinding>,
    notes: Vec<ReadinessNote>,
    notes_total: u32,
}

impl Book {
    fn add(&mut self, finding: ReadinessFinding) {
        self.findings.push(finding);
    }

    fn note(&mut self, kind: ReadinessNoteKind, resource: Option<String>, path: Option<String>) {
        self.notes_total = self.notes_total.saturating_add(1);
        if self.notes.len() < MAX_NOTES {
            self.notes.push(ReadinessNote { kind, resource, path });
        }
    }

    fn finish(
        mut self,
        edition: Edition,
        resources: Vec<ReadinessResource>,
        files_read: u32,
        elapsed_ms: u64,
    ) -> ReadinessReport {
        self.findings.sort_by(|a, b| {
            (a.severity, &a.resource, &a.file, a.line, a.rule).cmp(&(
                b.severity,
                &b.resource,
                &b.file,
                b.line,
                b.rule,
            ))
        });
        let mut counts = ReadinessCounts::default();
        let mut with_findings = HashSet::new();
        for finding in &self.findings {
            let count = match finding.severity {
                ReadinessSeverity::Blocking => &mut counts.blocking,
                ReadinessSeverity::Convert => &mut counts.convert,
                ReadinessSeverity::Check => &mut counts.check,
            };
            *count += 1;
            if let Some(resource) = &finding.resource {
                with_findings.insert(resource.as_str());
            }
        }
        counts.resources = u32::try_from(with_findings.len()).unwrap_or(u32::MAX);
        let total = u32::try_from(self.findings.len()).unwrap_or(u32::MAX);
        self.findings.truncate(MAX_FINDINGS);
        ReadinessReport {
            edition,
            generated_at: Timestamp::now(),
            elapsed_ms,
            resources,
            files_read,
            counts,
            findings: self.findings,
            total,
            notes: self.notes,
            notes_total: self.notes_total,
        }
    }
}

/// A UI's call to a resource's NUI callback, kept until every resource is read.
#[derive(Debug, Clone)]
struct Call {
    resource: String,
    file: String,
    line: u32,
    /// The resource called, lower-cased.
    target: String,
}

/// What one resource gave.
#[derive(Debug, Default)]
struct Scanned {
    name: String,
    findings: Vec<ReadinessFinding>,
    notes: Vec<(ReadinessNoteKind, Option<String>)>,
    files_read: u32,
    /// It registers NUI callbacks.
    callbacks: bool,
    /// Strict mode stays on for its callbacks: no `nui_callback_strict_mode 'false'`.
    strict: bool,
    calls: Vec<Call>,
}

/// Reads the resources on a few threads, and gives their results in their order.
fn scan_all(folder: &Path, read: &[&Resource], cancel: &AtomicBool) -> Result<Vec<Scanned>, Error> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Scanned>>> = Mutex::new((0..read.len()).map(|_| None).collect());
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, MAX_THREADS);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= read.len() || cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let scanned = scan_resource(folder, read[at]);
                    if let Ok(mut results) = results.lock() {
                        results[at] = Some(scanned);
                    }
                }
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let results = results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(results.into_iter().flatten().collect())
}

fn finding(resource: &Resource, rule: ReadinessRule, severity: ReadinessSeverity) -> ReadinessFinding {
    ReadinessFinding {
        rule,
        severity,
        resource: Some(resource.name.clone()),
        file: None,
        line: None,
        subject: None,
        count: 1,
    }
}

fn scan_resource(folder: &Path, resource: &Resource) -> Scanned {
    let dir = folder.join(&resource.path);
    let manifest_file = match &resource.manifest {
        ManifestState::Read { file, .. } => format!("{}/{file}", resource.path),
        ManifestState::Missing | ManifestState::Unreadable(_) => resource.path.clone(),
    };
    let mut scanned = Scanned {
        name: resource.name.clone(),
        ..Scanned::default()
    };
    if !resource.stream.is_empty() && !dir.join("stream_enhanced").is_dir() {
        scanned.findings.push(ReadinessFinding {
            file: Some(format!("{}/stream", resource.path)),
            count: u32::try_from(resource.stream.len()).unwrap_or(u32::MAX),
            ..finding(resource, ReadinessRule::StreamFolder, ReadinessSeverity::Convert)
        });
    }
    if resource.escrowed {
        scanned.findings.push(ReadinessFinding {
            file: Some(resource.path.clone()),
            ..finding(resource, ReadinessRule::Escrowed, ReadinessSeverity::Blocking)
        });
    }
    let Some(manifest) = resource.manifest.manifest() else {
        if let ManifestState::Unreadable(_) = resource.manifest {
            scanned
                .notes
                .push((ReadinessNoteKind::ManifestUnreadable, Some(resource.path.clone())));
        }
        return scanned;
    };
    if manifest.notes.iter().any(|note| {
        matches!(
            note.kind,
            NoteKind::NotFollowed | NoteKind::Encrypted | NoteKind::TooLarge
        )
    }) {
        scanned.notes.push((
            ReadinessNoteKind::ManifestNotFollowed,
            Some(manifest_file.clone()),
        ));
    }
    manifest_findings(resource, &dir, manifest, &manifest_file, &mut scanned.findings);
    scanned.strict = !manifest
        .nui_callback_strict_mode
        .as_ref()
        .is_some_and(|entry| entry.value.trim().eq_ignore_ascii_case("false"));
    let (files, truncated) = list_files(&dir);
    if truncated {
        scanned
            .notes
            .push((ReadinessNoteKind::FolderTooLarge, Some(resource.path.clone())));
    }
    read_scripts(resource, &dir, manifest, &files, &mut scanned);
    read_ui(resource, &dir, manifest, &files, &mut scanned);
    scanned
}

/// What the manifest alone tells: C# scripts, builders, Gen8 audio data files.
fn manifest_findings(
    resource: &Resource,
    dir: &Path,
    manifest: &Manifest,
    manifest_file: &str,
    findings: &mut Vec<ReadinessFinding>,
) {
    let at_manifest = |rule, severity, line: u32, subject: &str| ReadinessFinding {
        file: Some(manifest_file.to_owned()),
        line: Some(line),
        subject: Some(subject.to_owned()),
        ..finding(resource, rule, severity)
    };
    for entry in manifest
        .client_scripts
        .iter()
        .chain(&manifest.server_scripts)
        .chain(&manifest.shared_scripts)
        .filter(|entry| resources::ends_with_ignoring_case(&entry.value, ".net.dll"))
    {
        findings.push(at_manifest(
            ReadinessRule::CsharpScript,
            ReadinessSeverity::Blocking,
            entry.line,
            &entry.value,
        ));
    }
    for entry in &manifest.dependencies {
        if let Some(builder) = BUILDERS
            .into_iter()
            .find(|name| entry.value.eq_ignore_ascii_case(name))
        {
            findings.push(at_manifest(
                ReadinessRule::NeedsBuilder,
                ReadinessSeverity::Blocking,
                entry.line,
                builder,
            ));
        }
    }
    if let Some(entry) = manifest.webpack_configs.first() {
        findings.push(at_manifest(
            ReadinessRule::NeedsBuilder,
            ReadinessSeverity::Check,
            entry.line,
            "webpack_config",
        ));
    }
    for data_file in &manifest.data_files {
        let kind = data_file.kind.to_ascii_uppercase();
        if !kind.starts_with("AUDIO_") || glob::is_glob(&data_file.path) {
            continue;
        }
        let Some(path) = glob::normalize(&data_file.path) else {
            continue;
        };
        if dir.join(&path).exists() || !compiled_beside(&dir.join(&path)) {
            continue;
        }
        let severity = if AUDIO_MEASURED.contains(&kind.as_str()) {
            ReadinessSeverity::Blocking
        } else {
            ReadinessSeverity::Check
        };
        findings.push(at_manifest(
            ReadinessRule::AudioDataFile,
            severity,
            data_file.line,
            &kind,
        ));
    }
}

/// The script files the manifest names, each with whether it runs on the server.
fn scripts(manifest: &Manifest, files: &[String]) -> BTreeMap<String, bool> {
    let mut found: BTreeMap<String, bool> = BTreeMap::new();
    let mut add = |entries: &[Entry], server: bool| {
        for entry in entries {
            for path in glob::expand_with(&entry.value, files, Folders::SERVER) {
                if path.starts_with('@') || Language::of(&path).is_none() {
                    continue;
                }
                let side = found.entry(path).or_insert(false);
                *side |= server;
            }
        }
    };
    add(&manifest.client_scripts, false);
    add(&manifest.server_scripts, true);
    add(&manifest.shared_scripts, true);
    found
}

fn read_scripts(
    resource: &Resource,
    dir: &Path,
    manifest: &Manifest,
    files: &[String],
    scanned: &mut Scanned,
) {
    for (path, server) in scripts(manifest, files) {
        let Some(language) = Language::of(&path) else {
            continue;
        };
        let relative = format!("{}/{path}", resource.path);
        let Some(text) = read_text(&dir.join(&path), &relative, scanned) else {
            continue;
        };
        for (token, hit) in scripts::scan(&text, language) {
            let (rule, severity) = match token {
                Token::Kvp if server => (ReadinessRule::KvpScript, ReadinessSeverity::Check),
                Token::Kvp => continue,
                Token::Mumble => (ReadinessRule::MumbleNative, ReadinessSeverity::Check),
                Token::NuiCallback => {
                    scanned.callbacks = true;
                    if !scanned.strict {
                        continue;
                    }
                    (ReadinessRule::NuiCallbacks, ReadinessSeverity::Check)
                }
                Token::Builder => (ReadinessRule::Builder, ReadinessSeverity::Blocking),
                Token::Deprecated => (ReadinessRule::DeprecatedNative, ReadinessSeverity::Check),
            };
            scanned.findings.push(ReadinessFinding {
                file: Some(relative.clone()),
                line: Some(hit.line),
                subject: Some(hit.name),
                count: hit.count,
                ..finding(resource, rule, severity)
            });
        }
    }
}

/// The pages and scripts the UI ships, `ui_page` and the `file` entries.
fn read_ui(resource: &Resource, dir: &Path, manifest: &Manifest, files: &[String], scanned: &mut Scanned) {
    let mut paths = HashSet::new();
    for entry in manifest.files.iter().chain(&manifest.ui_page) {
        for path in glob::expand_with(&entry.value, files, Folders::SERVER) {
            let lower = path.to_ascii_lowercase();
            if [".html", ".htm", ".js"].iter().any(|ext| lower.ends_with(ext)) {
                paths.insert(path);
            }
        }
    }
    let mut paths: Vec<String> = paths.into_iter().collect();
    paths.sort();
    for path in paths {
        let relative = format!("{}/{path}", resource.path);
        let Some(text) = read_text(&dir.join(&path), &relative, scanned) else {
            continue;
        };
        let mut seen = HashSet::new();
        for (target, line) in ui::hosts(&text) {
            if seen.insert(target.clone()) {
                scanned.calls.push(Call {
                    resource: resource.name.clone(),
                    file: relative.clone(),
                    line,
                    target,
                });
            }
        }
    }
}

/// Whether the folder of `path` holds the file FXServer loads for it, compiled for Gen8:
/// `<name><version>.rel`, as `audio/a_game.dat` loads `audio/a_game.dat151.rel`.
fn compiled_beside(path: &Path) -> bool {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let name = name.to_string_lossy().to_ascii_lowercase();
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let file = entry.file_name().to_string_lossy().to_ascii_lowercase();
        file.strip_prefix(&name)
            .and_then(|rest| rest.strip_suffix(".rel"))
            .is_some_and(|version| !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

fn read_text(path: &Path, relative: &str, scanned: &mut Scanned) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_FILE_BYTES {
        scanned
            .notes
            .push((ReadinessNoteKind::FileTooLarge, Some(relative.to_owned())));
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    scanned.files_read += 1;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The files of a resource's folder, relative with `/`: `stream/` and `stream_enhanced/` at its
/// root, hidden folders and `node_modules` left out. Whether the listing stopped at [`MAX_FILES`].
fn list_files(dir: &Path) -> (Vec<String>, bool) {
    let mut files = Vec::new();
    let mut queue = vec![(dir.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = queue.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            let is_dir = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
            if is_dir {
                let skipped = name.starts_with('.')
                    || name.eq_ignore_ascii_case("node_modules")
                    || (prefix.is_empty()
                        && (name.eq_ignore_ascii_case("stream")
                            || name.eq_ignore_ascii_case("stream_enhanced")));
                if !skipped {
                    queue.push((entry.path(), format!("{prefix}{name}/")));
                }
                continue;
            }
            if files.len() >= MAX_FILES {
                return (files, true);
            }
            files.push(format!("{prefix}{name}"));
        }
    }
    files.sort();
    (files, false)
}

/// The commands of every cfg file the scan read, in the order it lists them.
fn read_cfg(folder: &Path, scan: &Scan, book: &mut Book) {
    let mut commands = cfg::Commands::default();
    for file in &scan.files {
        match file.state {
            CfgFileState::Read => {}
            CfgFileState::Repeated => continue,
            _ => {
                book.note(ReadinessNoteKind::CfgIncomplete, None, Some(file.path.clone()));
                continue;
            }
        }
        let Ok(text) = observer_fxserver::cfg::read(&folder.join(&file.path)) else {
            book.note(ReadinessNoteKind::CfgIncomplete, None, Some(file.path.clone()));
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
            for written in command::split(line) {
                let Some(hit) = commands.command(&command::words(written)) else {
                    continue;
                };
                book.add(ReadinessFinding {
                    rule: hit.rule,
                    severity: hit.severity,
                    resource: None,
                    file: Some(file.path.clone()),
                    line: Some(number),
                    subject: Some(hit.subject),
                    count: 1,
                });
            }
        }
    }
}

/// Observer's own launch settings: its OneSync mode and its extra `+set` arguments.
fn read_launch(input: &Input<'_>, book: &mut Book) {
    let launch = |rule, severity, subject: String| ReadinessFinding {
        rule,
        severity,
        resource: None,
        file: None,
        line: None,
        subject: Some(subject),
        count: 1,
    };
    if let Some(mode) = input.onesync.filter(|mode| *mode != OneSync::On) {
        book.add(launch(
            ReadinessRule::OnesyncMode,
            ReadinessSeverity::Blocking,
            mode.as_str().to_owned(),
        ));
    }
    for (name, value) in input.extra_arguments {
        if let Some(hit) = cfg::convar_hit(name, Some(value)) {
            book.add(launch(hit.rule, hit.severity, hit.subject));
        }
    }
}

/// FXServer's key-value database, `db/<sv_kvsName>` beside `resources/` (the `kvdb-migrator`
/// README); cfx-server keeps its own in `local-database/`, as the real one did on 2026-12-04.
fn read_database(folder: &Path, book: &mut Book) {
    let Ok(entries) = fs::read_dir(folder.join("db")) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    if names.is_empty() {
        return;
    }
    names.sort();
    let migrated = folder.join("local-database").exists();
    book.add(ReadinessFinding {
        rule: ReadinessRule::KvpDatabase,
        severity: if migrated {
            ReadinessSeverity::Check
        } else {
            ReadinessSeverity::Convert
        },
        resource: None,
        file: Some("db".to_owned()),
        line: None,
        subject: Some(names.join(", ")),
        count: u32::try_from(names.len()).unwrap_or(u32::MAX),
    });
}

#[cfg(test)]
mod tests;
