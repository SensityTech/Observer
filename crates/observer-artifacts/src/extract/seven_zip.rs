//! `server.7z`, the only archive Cfx.re publishes for most of FXServer's Windows builds since the
//! end of 2026. Its header lists every entry up front, so the whole archive is checked before
//! anything is written, as a zip is; its data is solid, so the files are then written in the order
//! they are stored.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use sevenz_rust2::{Archive, ArchiveEntry, ArchiveReader, EncoderMethod, Password};

use super::zip::windows_name;
use super::{Budget, Refusal, Track, components, refuse, write_entry};
use crate::error::{Error, io};

/// LZMA2 behind the x86 branch filter is what Cfx.re's archives were measured to use (2026-12-07,
/// build 38781); 7-Zip stores or falls back to LZMA for what does not compress.
const METHODS: [&[u8]; 4] = [
    EncoderMethod::ID_COPY,
    EncoderMethod::ID_LZMA,
    EncoderMethod::ID_LZMA2,
    EncoderMethod::ID_BCJ_X86,
];
/// What the header and a decoder's dictionary may take: Cfx.re's dictionary is 32 MiB.
const MEMORY_LIMIT_KIB: usize = 256 * 1024;
const REPARSE_POINT: u32 = 0x400;
/// p7zip keeps the Unix mode in the upper half of the attributes, flagged by this bit.
const UNIX_EXTENSION: u32 = 0x8000;
const UNIX_TYPE: u32 = 0o170_000;
const UNIX_LINK: u32 = 0o120_000;

/// A `server.7z` whose every entry passed the checks, and what it will take on disk.
#[derive(Debug)]
pub(crate) struct Plan {
    entries: Vec<Planned>,
    pub unpacked: u64,
}

impl Plan {
    pub fn entries(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Debug)]
struct Planned {
    name: String,
    /// The path in lower case, as Windows compares it.
    key: String,
    path: PathBuf,
    /// `None` for a folder.
    size: Option<u64>,
}

pub(crate) fn plan(archive: &Path) -> Result<Plan, Error> {
    let header = open(archive)?;
    let name = archive
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    for block in &header.blocks {
        for coder in &block.coders {
            let method = coder.encoder_method_id();
            if !METHODS.contains(&method) {
                return Err(refuse(&name, Refusal::Method(format!("7z method {method:02x?}"))));
            }
        }
    }
    let mut budget = Budget::default();
    let mut entries = Vec::new();
    // Windows paths ignore case, so `Citizen/x` and `citizen/x` are the same file there.
    let mut taken = HashSet::new();
    let mut files = HashSet::new();
    for entry in &header.files {
        let name = entry.name().replace('\\', "/");
        let refuse = |refusal| refuse(&name, refusal);
        if entry.is_anti_item {
            return Err(refuse(Refusal::EntryType("7z anti-item".to_owned())));
        }
        if link(entry) {
            return Err(refuse(Refusal::ZipLink));
        }
        budget.take(entry.size()).map_err(refuse)?;
        let parts = components(entry.name()).map_err(refuse)?;
        for part in &parts {
            windows_name(part).map_err(refuse)?;
        }
        let folder = entry.is_directory();
        if parts.is_empty() {
            if folder {
                continue;
            }
            return Err(refuse(Refusal::Empty));
        }
        let key = parts.join("/").to_lowercase();
        if !taken.insert(key.clone()) {
            return Err(refuse(Refusal::Duplicate));
        }
        if !folder {
            files.insert(key.clone());
        }
        entries.push(Planned {
            key,
            path: parts.iter().collect(),
            size: (!folder).then(|| entry.size()),
            name: entry.name().to_owned(),
        });
    }
    for planned in &entries {
        let key = &planned.key;
        let mut ancestors = key.match_indices('/').map(|(at, _)| &key[..at]);
        if ancestors.any(|ancestor| files.contains(ancestor)) {
            return Err(refuse(&planned.name, Refusal::InsideFile));
        }
    }
    Ok(Plan {
        entries,
        unpacked: budget.bytes(),
    })
}

/// Writes a planned archive into `into`, which must not exist yet. Folders come first, then the
/// files as the solid stream gives them; the decoder checks each file's CRC as it ends.
pub(crate) fn extract(archive: &Path, plan: &Plan, into: &Path, track: &Track) -> Result<(), Error> {
    fs::create_dir(into).map_err(io(into))?;
    let mut planned: HashMap<&str, &Planned> = HashMap::with_capacity(plan.entries.len());
    for entry in &plan.entries {
        match entry.size {
            None => {
                track.entry()?;
                let path = into.join(&entry.path);
                fs::create_dir_all(&path).map_err(io(&path))?;
            }
            Some(_) => {
                planned.insert(entry.name.as_str(), entry);
            }
        }
    }
    let file = File::open(archive).map_err(io(archive))?;
    let mut reader =
        ArchiveReader::new_with_memory_limit(BufReader::new(file), Password::empty(), MEMORY_LIMIT_KIB)
            .map_err(|error| damaged(&error))?;
    reader.set_thread_count(1);
    let failure = RefCell::new(None);
    let mut written = 0;
    let decoded = reader.for_each_entries(|entry, data| {
        if entry.is_directory() {
            return Ok(true);
        }
        let Some(planned) = planned.get(entry.name()) else {
            *failure.borrow_mut() = Some(Error::Damaged(format!(
                "{} is not in the archive's index",
                entry.name()
            )));
            return Err(sevenz_rust2::Error::Other("stopped".into()));
        };
        match write_planned(planned, data, into, track) {
            Ok(()) => {
                written += 1;
                Ok(true)
            }
            Err(error) => {
                *failure.borrow_mut() = Some(error);
                Err(sevenz_rust2::Error::Other("stopped".into()))
            }
        }
    });
    if let Some(error) = failure.into_inner() {
        return Err(error);
    }
    decoded.map_err(|error| damaged(&error))?;
    if written != planned.len() {
        return Err(Error::Damaged(format!(
            "the archive gave {written} of the {} files its index lists",
            planned.len()
        )));
    }
    Ok(())
}

fn write_planned(
    planned: &Planned,
    data: &mut dyn std::io::Read,
    into: &Path,
    track: &Track,
) -> Result<(), Error> {
    track.entry()?;
    let path = into.join(&planned.path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io(parent))?;
    }
    let file = write_entry(&planned.name, data, &path, planned.size.unwrap_or_default())?;
    file.sync_all().map_err(io(&path))
}

/// A reparse point on Windows, or a symbolic link in the Unix mode p7zip records.
fn link(entry: &ArchiveEntry) -> bool {
    if !entry.has_windows_attributes {
        return false;
    }
    let attributes = entry.windows_attributes;
    attributes & REPARSE_POINT != 0
        || (attributes & UNIX_EXTENSION != 0 && (attributes >> 16) & UNIX_TYPE == UNIX_LINK)
}

fn open(archive: &Path) -> Result<Archive, Error> {
    let mut file = BufReader::new(File::open(archive).map_err(io(archive))?);
    Archive::read_with_memory_limit(&mut file, &Password::empty(), MEMORY_LIMIT_KIB)
        .map_err(|error| damaged(&error))
}

fn damaged(error: &sevenz_rust2::Error) -> Error {
    Error::Damaged(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{SevenZipEntry, seven_zip_archive};

    fn planned(entries: &[SevenZipEntry]) -> Result<Plan, Error> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server.7z");
        fs::write(&path, seven_zip_archive(entries)).unwrap();
        plan(&path)
    }

    fn refusal(result: Result<Plan, Error>) -> (String, Refusal) {
        match result {
            Err(Error::Unsafe { entry, refusal }) => (entry, refusal),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_windows_build_in_a_7z_is_extracted_with_its_folders_and_empty_files() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("server.7z");
        fs::write(
            &archive,
            seven_zip_archive(&[
                SevenZipEntry::Folder("citizen"),
                SevenZipEntry::File("citizen/scripting/lua/scheduler.lua", b"-- scheduler"),
                SevenZipEntry::File("FXServer.exe", b"MZ fake"),
                SevenZipEntry::File("citizen/empty.txt", b""),
            ]),
        )
        .unwrap();
        let into = dir.path().join("tree");

        let plan = plan(&archive).unwrap();
        extract(&archive, &plan, &into, &Track::default()).unwrap();

        assert_eq!(plan.unpacked, 19);
        assert_eq!(fs::read(into.join("FXServer.exe")).unwrap(), b"MZ fake");
        assert_eq!(
            fs::read(into.join("citizen/scripting/lua/scheduler.lua")).unwrap(),
            b"-- scheduler"
        );
        assert_eq!(fs::read(into.join("citizen/empty.txt")).unwrap(), b"");
    }

    #[test]
    fn entries_escaping_the_build_or_unsafe_on_windows_are_refused() {
        for (name, expected) in [
            ("../evil.dll", Refusal::Parent),
            ("/evil.dll", Refusal::Absolute),
            ("C:/evil.dll", Refusal::Colon),
            ("FXServer.exe:hidden", Refusal::Colon),
            ("evil\u{1}.dll", Refusal::Control),
            ("citizen/NUL.txt", Refusal::Device),
            ("citizen/a.lua.", Refusal::TrailingDot),
        ] {
            let (entry, refusal) = refusal(planned(&[SevenZipEntry::File(name, b"x")]));
            assert_eq!((entry.as_str(), refusal), (name, expected));
        }
    }

    #[test]
    fn entries_that_differ_only_in_case_are_duplicates() {
        let result = planned(&[
            SevenZipEntry::File("citizen/a.lua", b"1"),
            SevenZipEntry::File("Citizen/A.lua", b"2"),
        ]);

        assert_eq!(refusal(result), ("Citizen/A.lua".to_owned(), Refusal::Duplicate));
    }

    #[test]
    fn a_file_under_another_file_is_refused() {
        let result = planned(&[
            SevenZipEntry::File("citizen", b"a file"),
            SevenZipEntry::File("citizen/a.lua", b"1"),
        ]);

        assert_eq!(refusal(result), ("citizen/a.lua".to_owned(), Refusal::InsideFile));
    }

    #[test]
    fn something_that_is_not_a_7z_is_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server.7z");
        fs::write(&path, b"<html>maintenance</html>").unwrap();

        assert!(matches!(plan(&path), Err(Error::Damaged(_))));
    }

    #[test]
    fn an_archive_cut_short_fails_its_extraction_without_a_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("server.7z");
        let mut bytes = seven_zip_archive(&[SevenZipEntry::File("FXServer.exe", &[7; 4096])]);
        let header_at = bytes.len() / 2;
        bytes[header_at..].fill(0);
        fs::write(&archive, bytes).unwrap();

        let result = plan(&archive)
            .and_then(|plan| extract(&archive, &plan, &dir.path().join("tree"), &Track::default()));

        assert!(result.is_err());
    }
}
