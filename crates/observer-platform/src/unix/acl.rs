//! Linux: an account's rights on a folder and all it holds, as POSIX access lists, the way
//! `setfacl -R -m u:<account>:rwX` and its default list set them. Observer walks the tree by
//! descriptors and never follows a link, so a link the account plants there cannot turn a change of
//! rights onto another file.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

use rustix::fs::{Dir, FileType, Mode, OFlags, XattrFlags};
use rustix::io::Errno;

const ACCESS: &str = "system.posix_acl_access";
const DEFAULT: &str = "system.posix_acl_default";
const VERSION: u32 = 2;
const USER_OBJ: u16 = 0x01;
const USER: u16 = 0x02;
const GROUP_OBJ: u16 = 0x04;
const GROUP: u16 = 0x08;
const MASK: u16 = 0x10;
const OTHER: u16 = 0x20;
const UNDEFINED: u32 = u32::MAX;
const READ: u16 = 4;
const WRITE: u16 = 2;
const EXECUTE: u16 = 1;
/// Far past what a list Observer reads holds: 8 bytes an entry.
const LIST_BYTES: usize = 8 * 1024;

/// A local account, by its user id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uid(pub u32);

/// What an account gets on a folder and everything in it, now and later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRight {
    /// Read, write, and run what is runnable, as `rwX`.
    Modify,
    ReadExecute,
    /// Nothing at all, whatever the other bits let others do, but what is granted inside.
    Deny,
    /// The folder itself may be passed through to what is inside, and nothing else: no list, no
    /// change. Never passed on.
    Traverse,
}

impl FolderRight {
    fn bits(self, folder: bool, runnable: bool) -> u16 {
        let execute = if folder || runnable { EXECUTE } else { 0 };
        match self {
            Self::Modify => READ | WRITE | execute,
            Self::ReadExecute => READ | execute,
            Self::Deny => 0,
            Self::Traverse => EXECUTE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    tag: u16,
    perm: u16,
    id: u32,
}

/// One list, its entries in the order the kernel wants them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct List(Vec<Entry>);

impl List {
    /// The list a file without one has, from its mode.
    fn of_mode(mode: u32) -> Self {
        let bits = |shift: u32| u16::try_from((mode >> shift) & 7).unwrap_or(0);
        Self(vec![
            Entry {
                tag: USER_OBJ,
                perm: bits(6),
                id: UNDEFINED,
            },
            Entry {
                tag: GROUP_OBJ,
                perm: bits(3),
                id: UNDEFINED,
            },
            Entry {
                tag: OTHER,
                perm: bits(0),
                id: UNDEFINED,
            },
        ])
    }

    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "an access list Observer cannot read");
        let (header, rest) = bytes.split_at_checked(4).ok_or_else(invalid)?;
        if u32::from_le_bytes(header.try_into().map_err(|_| invalid())?) != VERSION || rest.len() % 8 != 0 {
            return Err(invalid());
        }
        Ok(Self(
            rest.as_chunks::<8>()
                .0
                .iter()
                .map(|chunk| Entry {
                    tag: u16::from_le_bytes([chunk[0], chunk[1]]),
                    perm: u16::from_le_bytes([chunk[2], chunk[3]]),
                    id: u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                })
                .collect(),
        ))
    }

    fn bytes(&self) -> Vec<u8> {
        let mut bytes = VERSION.to_le_bytes().to_vec();
        for entry in &self.0 {
            bytes.extend(entry.tag.to_le_bytes());
            bytes.extend(entry.perm.to_le_bytes());
            bytes.extend(entry.id.to_le_bytes());
        }
        bytes
    }

    fn user(&self, uid: Uid) -> Option<u16> {
        self.0
            .iter()
            .find(|entry| entry.tag == USER && entry.id == uid.0)
            .map(|entry| entry.perm)
    }

    /// Its owner's, group's and others' entries alone.
    fn base(&self) -> Self {
        Self(
            self.0
                .iter()
                .copied()
                .filter(|entry| matches!(entry.tag, USER_OBJ | GROUP_OBJ | OTHER))
                .collect(),
        )
    }

    /// Whether it says more than a mode could.
    fn extended(&self) -> bool {
        self.0
            .iter()
            .any(|entry| matches!(entry.tag, USER | GROUP | MASK))
    }

    /// `uid`'s entry set to `perm`, or taken away with `None`; the mask worked out again as the
    /// union of the group class, as `setfacl` does.
    fn with_user(&self, uid: Uid, perm: Option<u16>) -> Self {
        let mut entries: Vec<Entry> = self
            .0
            .iter()
            .copied()
            .filter(|entry| entry.tag != MASK && !(entry.tag == USER && entry.id == uid.0))
            .collect();
        if let Some(perm) = perm {
            entries.push(Entry {
                tag: USER,
                perm,
                id: uid.0,
            });
        }
        if entries.iter().any(|entry| matches!(entry.tag, USER | GROUP)) {
            let mask = entries
                .iter()
                .filter(|entry| matches!(entry.tag, USER | GROUP_OBJ | GROUP))
                .fold(0, |mask, entry| mask | entry.perm);
            entries.push(Entry {
                tag: MASK,
                perm: mask,
                id: UNDEFINED,
            });
        }
        entries.sort_by_key(|entry| (entry.tag, entry.id));
        Self(entries)
    }
}

fn read(handle: impl AsFd, name: &str) -> io::Result<Option<List>> {
    let mut buffer = [0_u8; LIST_BYTES];
    match rustix::fs::fgetxattr(handle, name, &mut buffer[..]) {
        Ok(length) => List::parse(&buffer[..length]).map(Some),
        Err(Errno::NODATA) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write(handle: impl AsFd, name: &str, list: &List) -> io::Result<()> {
    rustix::fs::fsetxattr(handle, name, &list.bytes(), XattrFlags::empty()).map_err(Into::into)
}

/// What a change does to one file or folder.
#[derive(Debug, Clone, Copy)]
enum Change {
    Set(FolderRight),
    Take,
}

fn change_one(handle: &OwnedFd, uid: Uid, change: Change, folder: bool, passed_on: bool) -> io::Result<()> {
    let stat = rustix::fs::fstat(handle)?;
    let mode = stat.st_mode;
    let runnable = mode & 0o111 != 0;
    let perm = |right: FolderRight| right.bits(folder, runnable);
    let access = read(handle, ACCESS)?.unwrap_or_else(|| List::of_mode(mode));
    let wanted = match change {
        Change::Set(right) => access.with_user(uid, Some(perm(right))),
        Change::Take => access.with_user(uid, None),
    };
    if wanted != access {
        write(handle, ACCESS, &wanted)?;
    }
    if !folder || !passed_on {
        return Ok(());
    }
    let default = read(handle, DEFAULT)?;
    match (change, default) {
        (Change::Set(right), default) => {
            // A folder closed to the account passes on a list closed to all but its owner, as the
            // unit's umask would have it; another starts from the folder's own base entries.
            let base = default.unwrap_or_else(|| {
                if right == FolderRight::Deny {
                    List::of_mode(mode & 0o700)
                } else {
                    access.base()
                }
            });
            let inside = right.bits(true, false);
            write(handle, DEFAULT, &base.with_user(uid, Some(inside)))
        }
        (Change::Take, Some(default)) => {
            let left = default.with_user(uid, None);
            if left.extended() {
                write(handle, DEFAULT, &left)
            } else {
                rustix::fs::fremovexattr(handle, DEFAULT).map_err(Into::into)
            }
        }
        (Change::Take, None) => Ok(()),
    }
}

fn open_folder(at: impl AsFd, name: &str) -> io::Result<OwnedFd> {
    rustix::fs::openat(
        at,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(Into::into)
}

fn open_file(at: impl AsFd, name: &str) -> io::Result<Option<OwnedFd>> {
    let handle = rustix::fs::openat(
        at,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    // Swapped for something else since it was listed: left alone.
    let is_file = FileType::from_raw_mode(rustix::fs::fstat(&handle)?.st_mode) == FileType::RegularFile;
    Ok(is_file.then_some(handle))
}

fn walk(folder: &OwnedFd, uid: Uid, change: Change) -> io::Result<()> {
    change_one(folder, uid, change, true, true)?;
    let mut names = Vec::new();
    for item in Dir::read_from(folder)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        if name == "." || name == ".." {
            continue;
        }
        names.push((name, item.file_type()));
    }
    for (name, kind) in names {
        let kind = if kind == FileType::Unknown {
            let stat = rustix::fs::statat(folder, name.as_str(), rustix::fs::AtFlags::SYMLINK_NOFOLLOW)?;
            FileType::from_raw_mode(stat.st_mode)
        } else {
            kind
        };
        let done = match kind {
            FileType::Directory => open_folder(folder, &name).and_then(|inner| walk(&inner, uid, change)),
            FileType::RegularFile => match open_file(folder, &name) {
                Ok(Some(file)) => change_one(&file, uid, change, false, false),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            },
            // Links, sockets and devices keep what they have.
            _ => Ok(()),
        };
        match done {
            // Gone, or swapped for a link, while the walk went: passed over.
            Err(error) if matches!(error.raw_os_error(), Some(code) if code == Errno::NOENT.raw_os_error() || code == Errno::LOOP.raw_os_error() || code == Errno::NOTDIR.raw_os_error()) =>
                {}
            other => other?,
        }
    }
    Ok(())
}

fn open_root(folder: &Path) -> io::Result<OwnedFd> {
    rustix::fs::open(
        folder,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(Into::into)
}

/// Gives `uid` the right on the folder and all it holds, and on what is made there later; on a
/// file alone, the right on that file. What else the lists say stays. [`FolderRight::Traverse`]
/// is set on the folder alone.
pub fn grant(folder: &Path, uid: Uid, right: FolderRight) -> io::Result<()> {
    let root = open_root(folder)?;
    let kind = FileType::from_raw_mode(rustix::fs::fstat(&root)?.st_mode);
    match (kind, right) {
        (FileType::Directory, FolderRight::Traverse) => {
            change_one(&root, uid, Change::Set(right), true, false)
        }
        (FileType::Directory, _) => walk(&root, uid, Change::Set(right)),
        (FileType::RegularFile, _) => change_one(&root, uid, Change::Set(right), false, false),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "neither a folder nor a file",
        )),
    }
}

/// Takes `uid`'s entries away from the folder, all it holds and what it passes on.
pub fn revoke(folder: &Path, uid: Uid) -> io::Result<()> {
    let root = open_root(folder)?;
    let kind = FileType::from_raw_mode(rustix::fs::fstat(&root)?.st_mode);
    match kind {
        FileType::Directory => walk(&root, uid, Change::Take),
        FileType::RegularFile => change_one(&root, uid, Change::Take, false, false),
        _ => Ok(()),
    }
}

/// Whether `uid` holds the right on the folder itself, its entry set there.
pub fn holds(folder: &Path, uid: Uid, right: FolderRight) -> io::Result<bool> {
    let root = open_root(folder)?;
    let stat = rustix::fs::fstat(&root)?;
    let is_folder = FileType::from_raw_mode(stat.st_mode) == FileType::Directory;
    let wanted = right.bits(is_folder, stat.st_mode & 0o111 != 0);
    Ok(read(&root, ACCESS)?
        .and_then(|list| list.user(uid))
        .is_some_and(|perm| perm == wanted))
}

/// Whether `uid` may pass through the folder to what it holds: as its owner, by its own entry, or
/// as anyone else. Its groups are not weighed, so a folder it reaches through one reads as closed.
pub fn passes(folder: &Path, uid: Uid) -> io::Result<bool> {
    let root = open_root(folder)?;
    let stat = rustix::fs::fstat(&root)?;
    if stat.st_uid == uid.0 {
        return Ok(stat.st_mode & 0o100 != 0);
    }
    let list = read(&root, ACCESS)?;
    if let Some(list) = list.as_ref()
        && let Some(perm) = list.user(uid)
    {
        let mask = list
            .0
            .iter()
            .find(|entry| entry.tag == MASK)
            .map_or(7, |entry| entry.perm);
        return Ok(perm & mask & EXECUTE != 0);
    }
    Ok(stat.st_mode & 0o001 != 0)
}

/// The local account `name`, from `/etc/passwd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: std::path::PathBuf,
}

impl Account {
    /// The account as `/etc/passwd` lists it, or none: an account from a directory service is not
    /// one Observer runs FXServer as.
    pub fn local(name: &str) -> io::Result<Option<Self>> {
        Ok(Self::from_passwd(&std::fs::read_to_string("/etc/passwd")?, name))
    }

    fn from_passwd(passwd: &str, name: &str) -> Option<Self> {
        passwd.lines().find_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() < 7 || fields[0] != name {
                return None;
            }
            Some(Self {
                name: name.to_owned(),
                uid: fields[2].parse().ok()?,
                gid: fields[3].parse().ok()?,
                home: fields[5].into(),
            })
        })
    }

    pub fn uid(&self) -> Uid {
        Uid(self.uid)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const SOMEONE: Uid = Uid(4242);

    #[test]
    fn an_entry_set_adds_the_mask_of_the_group_class_and_goes_with_it() {
        let base = List::of_mode(0o750);
        let granted = base.with_user(SOMEONE, Some(READ | WRITE | EXECUTE));

        assert_eq!(granted.user(SOMEONE), Some(7));
        assert!(granted.0.contains(&Entry {
            tag: MASK,
            perm: 7,
            id: UNDEFINED
        }));
        assert_eq!(
            granted.0.iter().map(|entry| entry.tag).collect::<Vec<_>>(),
            [USER_OBJ, USER, GROUP_OBJ, MASK, OTHER]
        );
        assert_eq!(List::parse(&granted.bytes()).unwrap(), granted);
        assert_eq!(granted.with_user(SOMEONE, None), base);
    }

    #[test]
    fn the_base_of_a_list_leaves_out_the_named_entries_and_the_mask() {
        let base = List::of_mode(0o750);
        assert_eq!(base.with_user(SOMEONE, Some(7)).base(), base);
    }

    #[test]
    fn a_denial_is_an_entry_with_nothing_in_it() {
        let denied = List::of_mode(0o755).with_user(SOMEONE, Some(FolderRight::Deny.bits(true, false)));
        assert_eq!(denied.user(SOMEONE), Some(0));
        assert!(denied.extended());
        assert_eq!(FolderRight::Modify.bits(false, false), READ | WRITE);
        assert_eq!(FolderRight::Modify.bits(false, true), READ | WRITE | EXECUTE);
        assert_eq!(FolderRight::Traverse.bits(true, false), EXECUTE);
    }

    #[test]
    fn a_local_account_is_read_from_its_passwd_line() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nobserver-fxserver:x:998:997::/var/lib/observer-fxserver:/usr/sbin/nologin\n";

        let account = Account::from_passwd(passwd, "observer-fxserver").unwrap();
        assert_eq!((account.uid, account.gid), (998, 997));
        assert_eq!(account.home, Path::new("/var/lib/observer-fxserver"));
        assert_eq!(Account::from_passwd(passwd, "observer"), None);
    }

    /// Only where the file system keeps access lists, as ext4, XFS and btrfs do.
    fn lists_kept(folder: &Path) -> bool {
        match grant(folder, SOMEONE, FolderRight::ReadExecute) {
            Ok(()) => {
                revoke(folder, SOMEONE).unwrap();
                true
            }
            Err(error) if error.raw_os_error() == Some(Errno::OPNOTSUPP.raw_os_error()) => false,
            Err(error) => panic!("{error}"),
        }
    }

    #[test]
    fn a_right_reaches_what_the_folder_holds_and_what_is_made_there_and_goes_when_taken() {
        let folder = tempfile::tempdir().unwrap();
        if !lists_kept(folder.path()) {
            return;
        }
        let inner = folder.path().join("resources");
        fs::create_dir(&inner).unwrap();
        fs::write(inner.join("fxmanifest.lua"), "").unwrap();
        let mode_before = fs::metadata(inner.join("fxmanifest.lua"))
            .unwrap()
            .permissions()
            .mode();
        std::os::unix::fs::symlink("/etc/passwd", folder.path().join("planted")).unwrap();

        grant(folder.path(), SOMEONE, FolderRight::Modify).unwrap();

        assert!(holds(folder.path(), SOMEONE, FolderRight::Modify).unwrap());
        assert!(holds(&inner, SOMEONE, FolderRight::Modify).unwrap());
        assert!(holds(&inner.join("fxmanifest.lua"), SOMEONE, FolderRight::Modify).unwrap());
        fs::write(inner.join("later.lua"), "").unwrap();
        let later = read(open_root(&inner.join("later.lua")).unwrap(), ACCESS)
            .unwrap()
            .unwrap();
        // A list passed on keeps the entry whole; the new file's mode masks it.
        let mask = later
            .0
            .iter()
            .find(|entry| entry.tag == MASK)
            .map_or(7, |entry| entry.perm);
        assert_eq!(
            later.user(SOMEONE).map(|perm| perm & mask),
            Some(READ | WRITE),
            "passed on to a file made afterwards"
        );
        assert_eq!(
            read(open_root(Path::new("/etc/passwd")).unwrap(), ACCESS)
                .unwrap()
                .and_then(|list| list.user(SOMEONE)),
            None,
            "a link is never followed"
        );

        revoke(folder.path(), SOMEONE).unwrap();
        assert!(!holds(folder.path(), SOMEONE, FolderRight::Modify).unwrap());
        assert!(!holds(&inner.join("later.lua"), SOMEONE, FolderRight::Modify).unwrap());
        let mode = fs::metadata(inner.join("fxmanifest.lua"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            mode_before & 0o777,
            "the mode is the file's own again"
        );
    }
}
