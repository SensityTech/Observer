//! Files sent from the panel before an import: one at a time, or a zip sent in parts. Each file
//! goes into the project store by its digest as soon as it arrives; an upload only remembers the
//! path it was sent under, which is all the name resolution reads.
//!
//! The bytes come from a browser, so nothing is trusted: a file is at most [`MAX_FILE`], an upload
//! holds at most [`MAX_FILES`] files and [`MAX_UPLOAD`] bytes, and a zip is read entry by entry with
//! its sizes counted as they inflate, never taken from its headers. An entry whose name climbs out
//! of the archive, is absolute or names a drive is refused, and so is one that inflates more than
//! [`MAX_RATIO`] times its packed size, and a zip whose entries share bytes.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use observer_clothing::facts::{self, FileKind};
use observer_clothing::store::Store;
use observer_domain::clothing::UploadView;
use observer_domain::error::{ApiError, ErrorCode};
use serde::{Deserialize, Serialize};

/// The largest file sent alone or found in a zip: four times the most the game streams in one.
pub const MAX_FILE: u64 = 64 * 1024 * 1024;
/// The largest part of a zip one request carries.
pub const MAX_PART: u64 = 32 * 1024 * 1024;
pub const MAX_FILES: usize = 60_000;
/// Everything one upload brings, sent or inflated.
pub const MAX_UPLOAD: u64 = 32 * 1024 * 1024 * 1024;
pub const MAX_RATIO: u64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadRefusal {
    TooLarge,
    TooManyFiles,
    BadPath,
    Ratio,
    NotAZip,
    NoUpload,
    /// A file sent as a garment's Gen9 one is laid out for Legacy.
    NotEnhanced,
    /// Files sent as a garment's textures that are not all texture dictionaries, or more than one
    /// to replace a single texture.
    NotTextures,
    /// A file sent as a Vestium `.vestfile` or a DurtyClothTool `.dctpackage` that is not one, or
    /// is broken.
    NotAPackage,
    /// Files sent as a freemode ped's that hold no `.yft`, more than one, or one with no skeleton.
    NotAPed,
    /// Files sent as the clips the ped plays that hold no `.ycd` that reads.
    NotClips,
    /// A file sent as a garment's first-person model or physics that is not one `.ydd` laid out
    /// for Legacy, or one `.yld`.
    NotLinked,
}

impl UploadRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "tooLarge",
            Self::TooManyFiles => "tooManyFiles",
            Self::BadPath => "badPath",
            Self::Ratio => "ratio",
            Self::NotAZip => "notAZip",
            Self::NoUpload => "noUpload",
            Self::NotEnhanced => "notEnhanced",
            Self::NotTextures => "notTextures",
            Self::NotAPackage => "notAPackage",
            Self::NotAPed => "notAPed",
            Self::NotClips => "notClips",
            Self::NotLinked => "notLinked",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("refused: {0:?}")]
    Refused(UploadRefusal),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// What an upload holds: each path it was sent under, and the file's digest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Upload {
    pub files: BTreeMap<String, String>,
    pub bytes: u64,
    /// The parts of a zip received so far.
    pub archive: u64,
}

/// A path as sent: `/`-separated parts, none empty, none `.` or `..`, no drive, no control
/// character. The result never leaves the upload.
pub fn clean_path(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.len() > 512 {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let fine = !parts.is_empty()
        && parts.iter().all(|part| {
            *part != "." && *part != ".." && !part.contains(':') && !part.chars().any(char::is_control)
        });
    fine.then(|| parts.join("/"))
}

pub struct Uploads<'a> {
    pub store: &'a Store,
    pub folder: PathBuf,
}

/// A refusal as the API says it, a failure as Observer's.
pub fn to_error(error: UploadError) -> crate::Error {
    match error {
        UploadError::Refused(refusal) => ApiError::new(ErrorCode::ClothingUploadRefused)
            .with("reason", refusal.as_str())
            .into(),
        UploadError::Io(error) => crate::Error::Io(error),
    }
}

pub fn view(id: &str, upload: &Upload) -> UploadView {
    UploadView {
        id: id.to_owned(),
        files: u32::try_from(upload.files.len()).unwrap_or(u32::MAX),
        bytes: upload.bytes,
        archive: upload.archive,
    }
}

impl<'a> Uploads<'a> {
    pub fn of(store: &'a Store) -> Self {
        Self {
            store,
            folder: store.root().join("uploads"),
        }
    }

    fn upload_dir(&self, id: &str) -> Result<PathBuf, UploadError> {
        let fine = id.len() == 24 && id.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !fine {
            return Err(UploadError::Refused(UploadRefusal::NoUpload));
        }
        Ok(self.folder.join(id))
    }

    pub fn create(&self, id: &str) -> Result<(), UploadError> {
        let folder = self.upload_dir(id)?;
        fs::create_dir_all(&folder)?;
        self.save(id, &Upload::default())
    }

    pub fn load(&self, id: &str) -> Result<Upload, UploadError> {
        let path = self.upload_dir(id)?.join("upload.json");
        let bytes = fs::read(path).map_err(|_| UploadError::Refused(UploadRefusal::NoUpload))?;
        serde_json::from_slice(&bytes).map_err(|_| UploadError::Refused(UploadRefusal::NoUpload))
    }

    fn save(&self, id: &str, upload: &Upload) -> Result<(), UploadError> {
        let path = self.upload_dir(id)?.join("upload.json");
        fs::write(path, serde_json::to_vec(upload).unwrap_or_default())?;
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<(), UploadError> {
        let folder = self.upload_dir(id)?;
        if folder.is_dir() {
            fs::remove_dir_all(folder)?;
        }
        Ok(())
    }

    fn keep(&self, upload: &mut Upload, path: String, bytes: &[u8]) -> Result<(), UploadError> {
        if upload.files.len() >= MAX_FILES && !upload.files.contains_key(&path) {
            return Err(UploadError::Refused(UploadRefusal::TooManyFiles));
        }
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if upload.bytes.saturating_add(size) > MAX_UPLOAD {
            return Err(UploadError::Refused(UploadRefusal::TooLarge));
        }
        let digest = self
            .store
            .add_bytes(bytes)
            .map_err(|error| io::Error::other(error.to_string()))?;
        if self.store.facts(&digest).is_none() {
            let _ = self
                .store
                .put_facts(&digest, &facts::read(FileKind::of_name(&path), bytes));
        }
        upload.bytes += size;
        upload.files.insert(path, digest);
        Ok(())
    }

    /// One file, under the path the panel names.
    pub fn add_file(&self, id: &str, path: &str, bytes: &[u8]) -> Result<Upload, UploadError> {
        let path = clean_path(path).ok_or(UploadError::Refused(UploadRefusal::BadPath))?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_FILE {
            return Err(UploadError::Refused(UploadRefusal::TooLarge));
        }
        let mut upload = self.load(id)?;
        self.keep(&mut upload, path, bytes)?;
        self.save(id, &upload)?;
        Ok(upload)
    }

    /// A part of a zip, appended at `offset`, which must be where the parts so far end.
    pub fn add_part(&self, id: &str, offset: u64, bytes: &[u8]) -> Result<Upload, UploadError> {
        let mut upload = self.load(id)?;
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size > MAX_PART || offset != upload.archive || upload.archive.saturating_add(size) > MAX_UPLOAD {
            return Err(UploadError::Refused(UploadRefusal::TooLarge));
        }
        let path = self.upload_dir(id)?.join("archive.zip");
        let mut file = fs::OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(bytes)?;
        upload.archive += size;
        self.save(id, &upload)?;
        Ok(upload)
    }

    /// Reads the zip sent in parts: every file in it joins the upload under its path there.
    pub fn open_archive(&self, id: &str) -> Result<Upload, UploadError> {
        let mut upload = self.load(id)?;
        let path = self.upload_dir(id)?.join("archive.zip");
        let file = fs::File::open(&path).map_err(|_| UploadError::Refused(UploadRefusal::NotAZip))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|_| UploadError::Refused(UploadRefusal::NotAZip))?;
        if archive.len() > MAX_FILES {
            return Err(UploadError::Refused(UploadRefusal::TooManyFiles));
        }
        // Entries sharing their packed bytes would each pass the ratio while the whole inflates
        // without bound.
        if archive.has_overlapping_entries().unwrap_or(true) {
            return Err(UploadError::Refused(UploadRefusal::Ratio));
        }
        for index in 0..archive.len() {
            let entry = archive
                .by_index(index)
                .map_err(|_| UploadError::Refused(UploadRefusal::NotAZip))?;
            if entry.is_dir() {
                continue;
            }
            let name = entry
                .name()
                .map_err(|_| UploadError::Refused(UploadRefusal::BadPath))?
                .into_owned();
            let name = clean_path(&name).ok_or(UploadError::Refused(UploadRefusal::BadPath))?;
            let packed = entry.compressed_size().max(1);
            let bytes = inflate(entry, packed)?;
            self.keep(&mut upload, name, &bytes)?;
        }
        fs::remove_file(&path)?;
        upload.archive = 0;
        self.save(id, &upload)?;
        Ok(upload)
    }
}

/// An entry read in full, its size counted as it inflates.
fn inflate(entry: impl Read, packed: u64) -> Result<Vec<u8>, UploadError> {
    let most = MAX_FILE.min(packed.saturating_mul(MAX_RATIO));
    let mut bytes = Vec::new();
    let read = entry.take(most + 1).read_to_end(&mut bytes)?;
    let read = u64::try_from(read).unwrap_or(u64::MAX);
    if read > most {
        let refusal = if read > MAX_FILE {
            UploadRefusal::TooLarge
        } else {
            UploadRefusal::Ratio
        };
        return Err(UploadError::Refused(refusal));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_never_leaves_the_upload() {
        assert_eq!(
            clean_path("male\\jbib_000_u.ydd").as_deref(),
            Some("male/jbib_000_u.ydd")
        );
        assert_eq!(clean_path("../server.cfg"), None);
        assert_eq!(clean_path("/etc/passwd"), None);
        assert_eq!(clean_path("C:/Windows/x.ydd"), None);
        assert_eq!(clean_path("a/./b.ydd"), None);
    }

    #[test]
    fn a_zip_whose_entries_share_their_packed_bytes_is_refused() {
        const ID: &str = "0123456789abcdef01234567";
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        let uploads = Uploads::of(&store);
        let mut seed = 7_u32;
        let noise: Vec<u8> = (0..4096)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                seed.to_be_bytes()[0]
            })
            .collect();
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        zip.start_file("male/jbib_000_u.ydd", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&noise).unwrap();
        for copy in 1..50 {
            zip.shallow_copy_file("male/jbib_000_u.ydd", &format!("male/jbib_{copy:03}_u.ydd"))
                .unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        uploads.create(ID).unwrap();
        uploads.add_part(ID, 0, &bytes).unwrap();

        assert!(matches!(
            uploads.open_archive(ID),
            Err(UploadError::Refused(UploadRefusal::Ratio))
        ));
    }

    #[test]
    fn an_entry_that_inflates_past_the_ratio_is_refused() {
        let zeros = vec![0_u8; 1024 * 1024];
        let refused = inflate(&zeros[..], 1024);
        assert!(matches!(refused, Err(UploadError::Refused(UploadRefusal::Ratio))));
        assert_eq!(
            inflate(&zeros[..4096], 1024).map(|bytes| bytes.len()).ok(),
            Some(4096)
        );
    }
}
