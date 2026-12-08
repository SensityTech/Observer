//! Observer's build archive: the archives of builds as Cfx.re served them, kept so that a build
//! stays installable once Cfx.re stops offering it. Each build has a folder of its own,
//! `<root>/<program>-<platform>/<build>/`, which holds the archive under its usual name, or a copy
//! of a build folder the owner had, next to `archive.json`, which says what it holds. The folders
//! are the record: an archive moved in by hand with its `archive.json` is found.
//!
//! A kept archive passed what an install checks, its extraction and its signature included, before
//! it took its place; it is hashed again before a build is installed from it.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use observer_domain::edition::ServerProgram;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::download::{self, RETRY_DELAYS};
use crate::error::{Error, ImportRefusal, io};
use crate::http::{ARCHIVE_LIMIT, Http, too_large};
use crate::install::{Installed, Progress, Target, blocking, measured, remove_tree, stop_if, suffix, sweep};
use crate::layout::Origin;
use crate::{ArchiveKind, Branch, CommitSha, Installer, Platform, disk};

const RECORD: &str = "archive.json";
const RECORD_FORMAT: u32 = 1;
const STAGING: &str = ".staging";
const TRASH: &str = ".trash";
const STALE_STAGING: Duration = Duration::from_hours(24);
const HEAD_TIMEOUT: Duration = Duration::from_secs(30);
/// The trial extraction and the archive itself, checked before anything is fetched.
const TRIAL_SPACE: u64 = 400 * crate::http::MIB;
/// The name of the copy of a build folder inside its build's folder.
const COPY: &str = "build";

/// What the archive keeps of one build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub format: u32,
    pub build: u32,
    pub program: ServerProgram,
    pub platform: Platform,
    pub content: Content,
    /// The archive's bytes, or the copy's.
    pub bytes: u64,
    pub kept_at: Timestamp,
    pub from: KeptFrom,
    /// The owner asked that it stays whatever the budget.
    #[serde(default)]
    pub pinned: bool,
    /// Cfx.re offered it at the archive's last look at its catalog.
    #[serde(default)]
    pub offered: bool,
    /// The support policy's last dates for it, kept once Cfx.re no longer names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_of_support: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_of_life: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Content {
    /// An archive, `server.zip`, `server.7z` or `fx.tar.xz`, with its SHA-256 in hexadecimal.
    Archive { archive: ArchiveKind, sha256: String },
    /// A copy of a build folder, under `build/`.
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum KeptFrom {
    /// Downloaded from Cfx.re.
    Download {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<CommitSha>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<Branch>,
    },
    /// An archive or a folder the owner had; where it was is the owner's to know, not the record's.
    Import,
    /// A copy of a build installed here, which Cfx.re no longer offered when it was kept.
    Installed,
}

impl Kept {
    pub fn sha256(&self) -> Option<&str> {
        match &self.content {
            Content::Archive { sha256, .. } => Some(sha256),
            Content::Folder => None,
        }
    }

    /// The SHA-256 a later download of the build from Cfx.re must match: that of the archive an
    /// install takes, a `server.7z` being another file.
    pub fn fingerprint(&self) -> Option<&str> {
        match &self.content {
            Content::Archive { archive, sha256 } if *archive == self.platform.archive() => Some(sha256),
            _ => None,
        }
    }
}

/// A build to keep, as the catalog or an installed build's manifest describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepRequest {
    pub build: u32,
    pub program: ServerProgram,
    pub platform: Platform,
    pub url: Url,
    pub kind: ArchiveKind,
    /// The SHA-256 Cfx.re publishes for the archive.
    pub sha256: Option<String>,
    /// The SHA-256 of this build's archive the first time it was installed or kept, when the
    /// archive is the one an install takes.
    pub fingerprint: Option<String>,
    pub commit: Option<CommitSha>,
    pub branch: Option<Branch>,
    pub end_of_support: Option<Timestamp>,
    pub end_of_life: Option<Timestamp>,
    /// Bytes a second the download is held to.
    pub pace: Option<u64>,
}

/// The archive's folder.
#[derive(Debug, Clone)]
pub struct Keeper {
    http: Http,
    root: PathBuf,
}

impl Keeper {
    pub fn new(http: Http, root: PathBuf) -> Self {
        Self { http, root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of one build.
    pub fn place(&self, program: ServerProgram, platform: Platform, build: u32) -> PathBuf {
        self.root.join(slot(program, platform)).join(build.to_string())
    }

    /// What the kept build holds: its archive, or its folder's copy.
    pub fn content(&self, kept: &Kept) -> PathBuf {
        let place = self.place(kept.program, kept.platform, kept.build);
        match &kept.content {
            Content::Archive { archive, .. } => place.join(archive.file_name()),
            Content::Folder => place.join(COPY),
        }
    }

    /// Every kept build whose record reads and whose content is there, newest first by program. A
    /// folder without a readable record is left alone, and named in the log.
    pub async fn scan(&self) -> Result<Vec<Kept>, Error> {
        let root = self.root.clone();
        blocking(move || scan(&root)).await
    }

    /// Removes what earlier jobs and removals left behind.
    pub async fn sweep(&self) {
        let root = self.root.clone();
        let swept = blocking(move || {
            sweep(&root.join(TRASH), Duration::ZERO);
            sweep(&root.join(STAGING), STALE_STAGING);
            Ok(())
        })
        .await;
        if let Err(error) = swept {
            tracing::warn!(%error, "cannot sweep the build archive");
        }
    }

    /// Writes a kept build's record again, once its pin or what Cfx.re says of it changed.
    pub async fn record(&self, kept: &Kept) -> Result<(), Error> {
        let (place, kept) = (self.place(kept.program, kept.platform, kept.build), kept.clone());
        blocking(move || write_record(&place, &kept)).await
    }

    /// Removes a kept build and returns its bytes.
    pub async fn remove(&self, kept: &Kept) -> Result<u64, Error> {
        let (root, place, bytes) = (
            self.root.clone(),
            self.place(kept.program, kept.platform, kept.build),
            kept.bytes,
        );
        blocking(move || {
            let trash = holding(&root, TRASH)?;
            let held = trash.join(format!("{}-{}", place.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()), suffix()?));
            match disk::retry(|| fs::rename(&place, &held)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
                Err(error) if disk::busy(&error) => return Err(Error::Busy(place)),
                Err(error) => return Err(io(&place)(error)),
            }
            if let Err(error) = remove_tree(&held) {
                tracing::warn!(path = %held.display(), %error, "a removed kept build is left in the trash for now");
            }
            Ok(bytes)
        })
        .await
    }

    /// Downloads a build's archive from Cfx.re and keeps it once it passed what an install
    /// checks, its trial extraction and signature included.
    pub async fn keep<F>(
        &self,
        request: &KeepRequest,
        cancel: &CancellationToken,
        mut progress: F,
    ) -> Result<Kept, Error>
    where
        F: FnMut(Progress) + Send,
    {
        progress(Progress::Checking);
        measured(request.program, request.platform)?;
        if request.platform != Platform::host() {
            return Err(Error::WrongPlatform(request.platform));
        }
        let place = self.place(request.program, request.platform, request.build);
        if tokio::fs::symlink_metadata(&place).await.is_ok() {
            return Err(Error::AlreadyKept(request.build));
        }
        let staging = self.staging().await?;
        let head = tokio::select! {
            head = self.head(&request.url) => head?,
            () = cancel.cancelled() => return Err(Error::Cancelled),
        };
        let length = match head.length {
            None => {
                return Err(Error::LengthMissing {
                    url: request.url.to_string(),
                });
            }
            Some(length) if length > ARCHIVE_LIMIT => return Err(too_large(&request.url, ARCHIVE_LIMIT)),
            Some(length) => length,
        };
        let root = self.root.clone();
        blocking(move || disk::require_space(&root, TRIAL_SPACE + length)).await?;

        let name = format!("{}-{}", request.build, suffix()?);
        let archive = staging.join(format!("{name}.part"));
        let downloaded = download::download_paced(
            &self.http,
            &request.url,
            length,
            &archive,
            &RETRY_DELAYS,
            request.pace,
            cancel,
            &mut |received, total| progress(Progress::Downloading { received, total }),
        )
        .await;
        let kept = match downloaded {
            Ok(downloaded) => {
                let sha256 = crate::install::hex(&downloaded.sha256);
                let checked = check_sums(request, &sha256);
                let kept = Kept {
                    format: RECORD_FORMAT,
                    build: request.build,
                    program: request.program,
                    platform: request.platform,
                    content: Content::Archive {
                        archive: request.kind,
                        sha256,
                    },
                    bytes: downloaded.bytes,
                    kept_at: Timestamp::now(),
                    from: KeptFrom::Download {
                        url: request.url.to_string(),
                        commit: request.commit,
                        branch: request.branch.clone(),
                    },
                    pinned: false,
                    offered: true,
                    end_of_support: request.end_of_support,
                    end_of_life: request.end_of_life,
                };
                match checked {
                    Ok(()) => {
                        self.settle(kept, &archive, &staging, &name, cancel, &mut progress)
                            .await
                    }
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        };
        if let Err(error) = blocking({
            let archive = archive.clone();
            move || disk::remove_file(&archive).map_err(io(&archive))
        })
        .await
        {
            tracing::warn!(%error, "a downloaded archive is left in the build archive's staging folder");
        }
        kept
    }

    /// Keeps an archive the owner already has, `server.zip`, `server.7z` or `fx.tar.xz`, once it
    /// passed the same checks as a download. `fingerprint` is the build's first SHA-256, when one is
    /// known; the source is only read.
    pub async fn import_archive<F>(
        &self,
        source: &Path,
        build: u32,
        program: ServerProgram,
        fingerprint: Option<String>,
        cancel: &CancellationToken,
        mut progress: F,
    ) -> Result<Kept, Error>
    where
        F: FnMut(Progress) + Send,
    {
        progress(Progress::Checking);
        let platform = Platform::host();
        measured(program, platform)?;
        let refuse = |refusal| Error::Import {
            path: source.to_path_buf(),
            refusal,
        };
        if !source.is_absolute() {
            return Err(refuse(ImportRefusal::NotAbsolute));
        }
        let kind = archive_kind(source, platform).ok_or_else(|| refuse(ImportRefusal::NotAnArchive))?;
        let place = self.place(program, platform, build);
        if tokio::fs::symlink_metadata(&place).await.is_ok() {
            return Err(Error::AlreadyKept(build));
        }
        let staging = self.staging().await?;
        let name = format!("{build}-{}", suffix()?);
        let archive = staging.join(format!("{name}.part"));
        let (from, to, root) = (source.to_path_buf(), archive.clone(), self.root.clone());
        let copied = blocking(move || copy_hashed(&from, &to, &root)).await;
        let kept = match copied {
            Ok((bytes, sha256)) => {
                let request = KeepRequest {
                    build,
                    program,
                    platform,
                    url: Url::parse("https://observer.invalid/").expect("a constant URL parses"),
                    kind,
                    sha256: None,
                    fingerprint: (kind == platform.archive()).then_some(fingerprint).flatten(),
                    commit: None,
                    branch: None,
                    end_of_support: None,
                    end_of_life: None,
                    pace: None,
                };
                match check_sums(&request, &sha256) {
                    Ok(()) => {
                        let kept = Kept {
                            format: RECORD_FORMAT,
                            build,
                            program,
                            platform,
                            content: Content::Archive {
                                archive: kind,
                                sha256,
                            },
                            bytes,
                            kept_at: Timestamp::now(),
                            from: KeptFrom::Import,
                            pinned: false,
                            offered: false,
                            end_of_support: None,
                            end_of_life: None,
                        };
                        self.settle(kept, &archive, &staging, &name, cancel, &mut progress)
                            .await
                    }
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        };
        let _ = blocking(move || disk::remove_file(&archive).map_err(io(&archive))).await;
        kept
    }

    /// Keeps a copy of a build folder, the owner's or one installed here, made and checked as an
    /// import into the artifacts folder is.
    pub async fn import_folder<F>(
        &self,
        source: &Path,
        build: u32,
        program: ServerProgram,
        from: KeptFrom,
        cancel: &CancellationToken,
        progress: F,
    ) -> Result<Kept, Error>
    where
        F: FnMut(Progress) + Send,
    {
        let platform = Platform::host();
        let place = self.place(program, platform, build);
        if tokio::fs::symlink_metadata(&place).await.is_ok() {
            return Err(Error::AlreadyKept(build));
        }
        let staging = self.staging().await?;
        let name = format!("{build}-{}", suffix()?);
        let holder = staging.join(&name);
        tokio::fs::create_dir(&holder).await.map_err(io(&holder))?;
        let into_holder = Installer::new(self.http.clone(), holder.clone(), program);
        let copied = into_holder.import(source, build, None, cancel, progress).await;
        let result = match copied {
            Ok(installed) => {
                let copy = holder.join(COPY);
                let settled = blocking({
                    let (path, copy) = (installed.path.clone(), copy.clone());
                    move || disk::retry(|| fs::rename(&path, &copy)).map_err(io(&path))
                })
                .await;
                match settled {
                    Ok(()) => {
                        let kept = Kept {
                            format: RECORD_FORMAT,
                            build,
                            program,
                            platform,
                            content: Content::Folder,
                            bytes: installed.manifest.bytes,
                            kept_at: Timestamp::now(),
                            from,
                            pinned: false,
                            offered: false,
                            end_of_support: None,
                            end_of_life: None,
                        };
                        self.commit(kept, &holder).await
                    }
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        };
        if result.is_err()
            && let Err(error) = blocking(move || remove_tree(&holder).map_err(io(&holder))).await
        {
            tracing::warn!(%error, "a copy is left in the build archive's staging folder");
        }
        result
    }

    /// Proves a staged archive with a trial extraction and validation, then moves it into its
    /// build's folder with its record.
    async fn settle(
        &self,
        kept: Kept,
        archive: &Path,
        staging: &Path,
        name: &str,
        cancel: &CancellationToken,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<Kept, Error> {
        let Content::Archive { archive: kind, .. } = kept.content else {
            return Err(Error::Damaged("a folder is not an archive".to_owned()));
        };
        progress(Progress::Verifying);
        let trial = staging.join(format!("{name}-trial"));
        let target = Target {
            build: kept.build,
            program: kept.program,
            platform: kept.platform,
        };
        let proved = crate::install::trial(kind, &self.root, archive, &trial, target, cancel, progress).await;
        if let Err(error) = blocking({
            let trial = trial.clone();
            move || remove_tree(&trial).map_err(io(&trial))
        })
        .await
        {
            tracing::warn!(%error, "a trial extraction is left in the build archive's staging folder");
        }
        proved?;
        stop_if(cancel)?;
        progress(Progress::Committing);
        let holder = staging.join(name);
        let (from, to, file) = (archive.to_path_buf(), holder.clone(), kind.file_name());
        blocking(move || {
            fs::create_dir(&to).map_err(io(&to))?;
            disk::retry(|| fs::rename(&from, to.join(file))).map_err(io(&from))
        })
        .await?;
        let committed = self.commit(kept, &holder).await;
        if committed.is_err() {
            let _ = blocking(move || remove_tree(&holder).map_err(io(&holder))).await;
        }
        committed
    }

    /// Writes the record into a staged build's folder and renames it into place.
    async fn commit(&self, kept: Kept, holder: &Path) -> Result<Kept, Error> {
        let place = self.place(kept.program, kept.platform, kept.build);
        let holder = holder.to_path_buf();
        blocking(move || {
            write_record(&holder, &kept)?;
            let parent = place.parent().expect("a kept build's folder has a parent");
            fs::create_dir_all(parent).map_err(io(parent))?;
            if fs::symlink_metadata(&place).is_ok() {
                return Err(Error::AlreadyKept(kept.build));
            }
            disk::retry(|| fs::rename(&holder, &place)).map_err(io(&holder))?;
            Ok(kept)
        })
        .await
    }

    async fn staging(&self) -> Result<PathBuf, Error> {
        let root = self.root.clone();
        let staging = blocking(move || holding(&root, STAGING)).await?;
        let swept = staging.clone();
        blocking(move || {
            sweep(&swept, STALE_STAGING);
            Ok(())
        })
        .await?;
        Ok(staging)
    }

    async fn head(&self, url: &Url) -> Result<crate::http::Head, Error> {
        let mut delays = RETRY_DELAYS.iter();
        loop {
            match self.http.head(url, HEAD_TIMEOUT).await {
                Err(error) if error.is_transient() => {
                    let Some(delay) = delays.next() else {
                        return Err(error);
                    };
                    tokio::time::sleep(*delay).await;
                }
                result => return result,
            }
        }
    }
}

impl Installer {
    /// Installs a build from the archive: the kept archive is hashed again and must still be the
    /// one it was kept as, then it is extracted and checked as a download is; a kept folder is
    /// copied as an import is. `fingerprint` is the build's first SHA-256, `published` the one
    /// Cfx.re publishes, when known.
    #[expect(
        clippy::too_many_arguments,
        reason = "an install's, with the sums the kept archive is held to"
    )]
    pub async fn install_kept<F>(
        &self,
        kept: &Kept,
        content: &Path,
        fingerprint: Option<String>,
        published: Option<String>,
        installed_by: Option<String>,
        cancel: &CancellationToken,
        mut progress: F,
    ) -> Result<Installed, Error>
    where
        F: FnMut(Progress) + Send,
    {
        let Content::Archive {
            archive: kind,
            sha256,
        } = &kept.content
        else {
            return self
                .import(content, kept.build, installed_by, cancel, progress)
                .await;
        };
        progress(Progress::Checking);
        if kept.platform != Platform::host() {
            return Err(Error::WrongPlatform(kept.platform));
        }
        if kept.program != self.program {
            return Err(Error::WrongProgram(kept.program));
        }
        measured(self.program, kept.platform)?;
        let target = self.root.join(kept.build.to_string());
        if tokio::fs::symlink_metadata(&target).await.is_ok() {
            return Err(Error::AlreadyInstalled(kept.build));
        }
        let staging = self.staging().await?;
        progress(Progress::Verifying);
        let path = content.to_path_buf();
        let (bytes, now) = blocking(move || hash_file(&path)).await?;
        if now != *sha256 {
            return Err(Error::KeptChanged {
                build: kept.build,
                kept: sha256.clone(),
                now,
            });
        }
        let request = KeepRequest {
            build: kept.build,
            program: kept.program,
            platform: kept.platform,
            url: Url::parse("https://observer.invalid/").expect("a constant URL parses"),
            kind: *kind,
            sha256: published.filter(|_| *kind == kept.platform.archive()),
            fingerprint: fingerprint.filter(|_| *kind == kept.platform.archive()),
            commit: None,
            branch: None,
            end_of_support: None,
            end_of_life: None,
            pace: None,
        };
        check_sums(&request, &now)?;
        stop_if(cancel)?;
        let tree = staging.join(format!("{}-{}", kept.build, suffix()?));
        let (commit, branch, source_url) = match &kept.from {
            KeptFrom::Download { url, commit, branch } => (*commit, branch.clone(), url.clone()),
            KeptFrom::Import | KeptFrom::Installed => (None, None, content.display().to_string()),
        };
        let origin = Origin::Download {
            commit,
            branch,
            source_url,
            archive_bytes: bytes,
            archive_sha256: now,
        };
        let staged = crate::install::unpack_and_validate(
            *kind,
            &self.root,
            content,
            &tree,
            Target {
                build: kept.build,
                program: kept.program,
                platform: kept.platform,
            },
            installed_by,
            origin,
            cancel,
            &mut progress,
        )
        .await;
        crate::install::finish(staged, tree, target, kept.build, cancel, &mut progress).await
    }
}

/// The folder a program's builds of a platform are kept in.
fn slot(program: ServerProgram, platform: Platform) -> String {
    let program = match program {
        ServerProgram::FxServer => "fxserver",
        ServerProgram::CfxServer => "cfx-server",
    };
    format!("{program}-{platform}")
}

/// The published sum, then the first fingerprint.
fn check_sums(request: &KeepRequest, now: &str) -> Result<(), Error> {
    if let Some(published) = &request.sha256
        && published != now
    {
        return Err(Error::PublishedChecksum {
            build: request.build,
            published: published.clone(),
            now: now.to_owned(),
        });
    }
    match &request.fingerprint {
        Some(first) if first != now => Err(Error::ArchiveChanged {
            build: request.build,
            first: first.clone(),
            now: now.to_owned(),
        }),
        _ => Ok(()),
    }
}

/// The kind of archive a file's name says it is, among those of `platform`'s builds.
fn archive_kind(path: &Path, platform: Platform) -> Option<ArchiveKind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    match platform {
        Platform::Windows => match Path::new(&name).extension()?.to_str()? {
            "zip" => Some(ArchiveKind::Zip),
            "7z" => Some(ArchiveKind::SevenZip),
            _ => None,
        },
        Platform::Linux => name.strip_suffix(".tar.xz").map(|_| ArchiveKind::TarXz),
    }
}

/// A holding folder of the archive, made if need be; one that is a link is refused.
fn holding(root: &Path, name: &str) -> Result<PathBuf, Error> {
    let path = root.join(name);
    fs::create_dir_all(&path).map_err(io(&path))?;
    if !fs::symlink_metadata(&path).map_err(io(&path))?.is_dir() {
        return Err(Error::StagingLink(path));
    }
    Ok(path)
}

/// Copies the owner's archive, a plain file of at most the archive limit, while hashing it.
fn copy_hashed(source: &Path, to: &Path, root: &Path) -> Result<(u64, String), Error> {
    let refuse = |refusal| Error::Import {
        path: source.to_path_buf(),
        refusal,
    };
    let metadata = fs::symlink_metadata(source).map_err(|_| refuse(ImportRefusal::NotAnArchive))?;
    if !metadata.is_file() {
        return Err(refuse(ImportRefusal::NotAnArchive));
    }
    if metadata.len() > ARCHIVE_LIMIT {
        return Err(refuse(ImportRefusal::TooLarge));
    }
    disk::require_space(root, TRIAL_SPACE + metadata.len())?;
    let mut from = File::open(source).map_err(io(source))?;
    let mut into = File::create_new(to).map_err(io(to))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    let mut bytes = 0u64;
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(io(source)(error)),
        };
        bytes += read as u64;
        if bytes > ARCHIVE_LIMIT {
            return Err(refuse(ImportRefusal::TooLarge));
        }
        hasher.update(&buffer[..read]);
        into.write_all(&buffer[..read]).map_err(io(to))?;
    }
    into.sync_all().map_err(io(to))?;
    Ok((bytes, crate::install::hex(&hasher.finalize())))
}

fn hash_file(path: &Path) -> Result<(u64, String), Error> {
    let mut file = File::open(path).map_err(io(path))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    let mut bytes = 0u64;
    loop {
        let read = match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(io(path)(error)),
        };
        bytes += read as u64;
        hasher.update(&buffer[..read]);
    }
    Ok((bytes, crate::install::hex(&hasher.finalize())))
}

fn write_record(place: &Path, kept: &Kept) -> Result<(), Error> {
    let path = place.join(RECORD);
    let temporary = place.join(format!(".{RECORD}.{}", suffix()?));
    let text = serde_json::to_vec_pretty(kept).map_err(|error| Error::Manifest {
        path: path.clone(),
        reason: error.to_string(),
    })?;
    let mut file = File::create_new(&temporary).map_err(io(&temporary))?;
    file.write_all(&text).map_err(io(&temporary))?;
    file.sync_all().map_err(io(&temporary))?;
    drop(file);
    disk::retry(|| fs::rename(&temporary, &path)).map_err(io(&path))
}

fn read_record(place: &Path) -> Result<Kept, Error> {
    let path = place.join(RECORD);
    let text = fs::read_to_string(&path).map_err(io(&path))?;
    let kept: Kept = serde_json::from_str(&text).map_err(|error| Error::Manifest {
        path: path.clone(),
        reason: error.to_string(),
    })?;
    if kept.format != RECORD_FORMAT {
        return Err(Error::Manifest {
            path,
            reason: format!("format {} is not one this Observer reads", kept.format),
        });
    }
    Ok(kept)
}

fn scan(root: &Path) -> Result<Vec<Kept>, Error> {
    let slots = match fs::read_dir(root) {
        Ok(slots) => slots,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(io(root)(error)),
    };
    let mut kept = Vec::new();
    for slot_entry in slots.flatten() {
        let name = slot_entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') || !slot_entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(builds) = fs::read_dir(slot_entry.path()) else {
            continue;
        };
        for entry in builds.flatten() {
            let Some(build) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let place = entry.path();
            match read_record(&place) {
                Ok(record) if record.build == build && slot(record.program, record.platform) == name => {
                    let content = match &record.content {
                        Content::Archive { archive, .. } => place.join(archive.file_name()),
                        Content::Folder => place.join(COPY),
                    };
                    if fs::symlink_metadata(&content).is_ok() {
                        kept.push(record);
                    } else {
                        tracing::warn!(path = %place.display(), "a kept build's content is missing");
                    }
                }
                Ok(_) => tracing::warn!(path = %place.display(), "a kept build's record names another build"),
                Err(error) => tracing::warn!(%error, "a folder of the build archive is not a kept build"),
            }
        }
    }
    kept.sort_by_key(|kept| (kept.program.as_str(), std::cmp::Reverse(kept.build)));
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::samples::{host_build, windows_build_7z};
    use crate::test_server::{Reply, TestServer};

    struct Lab {
        dir: tempfile::TempDir,
        keeper: Keeper,
        server: TestServer,
    }

    impl Lab {
        async fn new(archive: Vec<u8>) -> Self {
            let server = TestServer::start(move |request, _| {
                if request.path == "/missing" {
                    return Reply::status(404);
                }
                Reply::ok(archive.clone())
            })
            .await;
            let dir = tempfile::tempdir().unwrap();
            let keeper = Keeper::new(Http::local(server.port), dir.path().join("build-archive"));
            Self { dir, keeper, server }
        }

        fn request(&self, path: &str) -> KeepRequest {
            KeepRequest {
                build: 37872,
                program: ServerProgram::FxServer,
                platform: Platform::host(),
                url: self.server.url(path),
                kind: Platform::host().archive(),
                sha256: None,
                fingerprint: None,
                commit: None,
                branch: Some(Branch::master()),
                end_of_support: Some("2026-12-18T09:55:00Z".parse().unwrap()),
                end_of_life: None,
                pace: None,
            }
        }

        fn staging_is_empty(&self) -> bool {
            fs::read_dir(self.keeper.root().join(STAGING))
                .map_or(true, |mut entries| entries.next().is_none())
        }
    }

    fn sha256(bytes: &[u8]) -> String {
        crate::install::hex(&Sha256::digest(bytes))
    }

    /// A kept build written as the archive writes one, without the checks a keep runs.
    fn place_kept(keeper: &Keeper, build: u32, kind: ArchiveKind, bytes: &[u8]) -> Kept {
        let kept = Kept {
            format: RECORD_FORMAT,
            build,
            program: ServerProgram::FxServer,
            platform: Platform::host(),
            content: Content::Archive {
                archive: kind,
                sha256: sha256(bytes),
            },
            bytes: bytes.len() as u64,
            kept_at: "2026-12-07T19:00:00Z".parse().unwrap(),
            from: KeptFrom::Download {
                url:
                    "https://cfx-downloads.akamaized.net/prod/01a23106-605f-79a2-9698-d124285a9e03/server.7z"
                        .to_owned(),
                commit: None,
                branch: None,
            },
            pinned: false,
            offered: false,
            end_of_support: None,
            end_of_life: None,
        };
        let place = keeper.place(kept.program, kept.platform, build);
        fs::create_dir_all(&place).unwrap();
        fs::write(place.join(kind.file_name()), bytes).unwrap();
        write_record(&place, &kept).unwrap();
        kept
    }

    #[tokio::test]
    async fn a_downloaded_archive_is_kept_once_it_passes_an_install_s_checks() {
        let lab = Lab::new(host_build()).await;
        let steps = Mutex::new(Vec::new());

        let result = lab
            .keeper
            .keep(&lab.request("/archive"), &CancellationToken::new(), |progress| {
                steps.lock().unwrap().push(format!("{progress:?}"));
            })
            .await;

        assert!(lab.staging_is_empty());
        if cfg!(windows) {
            // The sample's FXServer.exe carries no signature: the trial refuses it, and nothing is kept.
            assert!(matches!(result, Err(Error::Signature { .. })), "{result:?}");
            assert_eq!(lab.keeper.scan().await.unwrap(), []);
        } else {
            let kept = result.unwrap();
            assert_eq!(kept.sha256(), Some(sha256(&host_build()).as_str()));
            assert_eq!(kept.fingerprint(), kept.sha256());
            assert!(kept.offered);
            assert_eq!(lab.keeper.scan().await.unwrap(), std::slice::from_ref(&kept));
            assert!(lab.keeper.content(&kept).is_file());
        }
        let steps = steps.into_inner().unwrap();
        assert!(
            steps.iter().any(|step| step.starts_with("Downloading")),
            "{steps:?}"
        );
        assert!(
            steps.iter().any(|step| step.starts_with("Validating")),
            "{steps:?}"
        );
    }

    #[tokio::test]
    async fn an_archive_that_is_not_the_one_published_or_first_seen_is_not_kept() {
        let lab = Lab::new(host_build()).await;
        let published = KeepRequest {
            sha256: Some("0".repeat(64)),
            ..lab.request("/archive")
        };
        let first = KeepRequest {
            fingerprint: Some("1".repeat(64)),
            ..lab.request("/archive")
        };

        let published = lab
            .keeper
            .keep(&published, &CancellationToken::new(), |_| {})
            .await;
        let first = lab.keeper.keep(&first, &CancellationToken::new(), |_| {}).await;

        assert!(
            matches!(published, Err(Error::PublishedChecksum { .. })),
            "{published:?}"
        );
        assert!(matches!(first, Err(Error::ArchiveChanged { .. })), "{first:?}");
        assert!(lab.staging_is_empty());
        assert_eq!(lab.keeper.scan().await.unwrap(), []);
    }

    #[tokio::test]
    async fn a_build_kept_already_or_gone_from_cfx_re_is_not_downloaded() {
        let lab = Lab::new(host_build()).await;
        place_kept(&lab.keeper, 37872, Platform::host().archive(), b"kept");

        let again = lab
            .keeper
            .keep(&lab.request("/archive"), &CancellationToken::new(), |_| {})
            .await;
        let gone = lab
            .keeper
            .keep(
                &KeepRequest {
                    build: 38000,
                    ..lab.request("/missing")
                },
                &CancellationToken::new(),
                |_| {},
            )
            .await;

        assert!(matches!(again, Err(Error::AlreadyKept(37872))), "{again:?}");
        assert!(matches!(gone, Err(Error::Status { status: 404, .. })), "{gone:?}");
        assert!(
            lab.server
                .requests()
                .iter()
                .all(|request| request.method == "HEAD")
        );
    }

    #[tokio::test]
    async fn the_records_are_found_again_and_a_folder_without_one_is_left_alone() {
        let lab = Lab::new(Vec::new()).await;
        let mut kept = place_kept(&lab.keeper, 38781, ArchiveKind::SevenZip, b"7z bytes");
        let older = place_kept(&lab.keeper, 35245, ArchiveKind::Zip, b"zip bytes");
        let stray = lab.keeper.place(ServerProgram::FxServer, Platform::host(), 4752);
        fs::create_dir_all(&stray).unwrap();
        fs::write(stray.join("server.zip"), b"no record").unwrap();
        let emptied = place_kept(&lab.keeper, 30000, ArchiveKind::Zip, b"gone");
        fs::remove_file(lab.keeper.content(&emptied)).unwrap();

        kept.pinned = true;
        kept.offered = true;
        lab.keeper.record(&kept).await.unwrap();

        assert_eq!(lab.keeper.scan().await.unwrap(), [kept.clone(), older]);
        assert_eq!(
            kept.fingerprint(),
            None,
            "a 7z is not the archive an install downloads"
        );
        assert!(stray.join("server.zip").is_file());
    }

    #[tokio::test]
    async fn a_removed_build_leaves_nothing_behind() {
        let lab = Lab::new(Vec::new()).await;
        let kept = place_kept(&lab.keeper, 38781, ArchiveKind::SevenZip, b"7z bytes");

        let bytes = lab.keeper.remove(&kept).await.unwrap();

        assert_eq!(bytes, 8);
        assert_eq!(lab.keeper.scan().await.unwrap(), []);
        assert!(!lab.keeper.place(kept.program, kept.platform, 38781).exists());
        assert!(
            fs::read_dir(lab.keeper.root().join(TRASH))
                .unwrap()
                .next()
                .is_none()
        );
    }

    #[tokio::test]
    async fn an_install_from_an_archive_changed_since_it_was_kept_is_refused_before_extraction() {
        let lab = Lab::new(Vec::new()).await;
        let kept = place_kept(&lab.keeper, 37872, Platform::host().archive(), &host_build());
        fs::write(lab.keeper.content(&kept), b"tampered").unwrap();
        let installer = Installer::new(
            Http::local(lab.server.port),
            lab.dir.path().join("artifacts"),
            ServerProgram::FxServer,
        );

        let error = installer
            .install_kept(
                &kept,
                &lab.keeper.content(&kept),
                None,
                None,
                None,
                &CancellationToken::new(),
                |_| {},
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error, Error::KeptChanged { build: 37872, .. }),
            "{error}"
        );
        assert!(!lab.dir.path().join("artifacts/37872").exists());
    }

    #[tokio::test]
    async fn a_build_is_installed_from_its_kept_archive_as_from_a_download() {
        let lab = Lab::new(Vec::new()).await;
        let (kind, archive) = if cfg!(windows) {
            (ArchiveKind::SevenZip, windows_build_7z())
        } else {
            (ArchiveKind::TarXz, host_build())
        };
        let kept = place_kept(&lab.keeper, 37872, kind, &archive);
        let installer = Installer::new(
            Http::local(lab.server.port),
            lab.dir.path().join("artifacts"),
            ServerProgram::FxServer,
        );
        let mut steps = Vec::new();

        let result = installer
            .install_kept(
                &kept,
                &lab.keeper.content(&kept),
                Some("f".repeat(64)),
                None,
                Some("ada".to_owned()),
                &CancellationToken::new(),
                |progress| steps.push(format!("{progress:?}")),
            )
            .await;

        let extracted = steps.iter().any(|step| step.starts_with("Extracting"));
        if cfg!(windows) {
            // Extracted from the 7z, then refused for the sample's unsigned FXServer.exe; the 7z's
            // checksum is not held to the first zip's.
            assert!(extracted, "{steps:?}");
            assert!(matches!(result, Err(Error::Signature { .. })), "{result:?}");
        } else {
            // A tar.xz is the archive an install downloads: held to the first fingerprint, before
            // anything is extracted.
            assert!(!extracted, "{steps:?}");
            assert!(matches!(result, Err(Error::ArchiveChanged { .. })), "{result:?}");
        }
        assert!(!lab.dir.path().join("artifacts/37872").exists());
    }

    #[test]
    fn an_owner_s_file_is_taken_for_the_archive_its_name_says() {
        let windows = |name: &str| archive_kind(Path::new(name), Platform::Windows);
        let linux = |name: &str| archive_kind(Path::new(name), Platform::Linux);

        assert_eq!(windows("C:/old/Server.ZIP"), Some(ArchiveKind::Zip));
        assert_eq!(windows("C:/old/server.7z"), Some(ArchiveKind::SevenZip));
        assert_eq!(windows("C:/old/fx.tar.xz"), None);
        assert_eq!(linux("/srv/fx.tar.xz"), Some(ArchiveKind::TarXz));
        assert_eq!(linux("/srv/server.zip"), None);
    }
}
