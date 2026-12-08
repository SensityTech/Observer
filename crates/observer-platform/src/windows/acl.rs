//! Who may do what in a folder: the rights a service's account gets on the folders it needs, and
//! who could change a file the service runs.

use std::fmt;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::{io, ptr};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ACCESS_MODE, ConvertSidToStringSidW, ConvertStringSidToSidW, DENY_ACCESS, EXPLICIT_ACCESS_W,
    GRANT_ACCESS, GetNamedSecurityInfoW, NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW,
    SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, DeleteAce, GetAce, GetLengthSid,
    GetTokenInformation, INHERIT_ONLY_ACE, INHERITED_ACE, IsValidSid, LookupAccountNameW, LookupAccountSidW,
    NO_INHERITANCE, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SID_NAME_USE,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ALL_ACCESS, FILE_APPEND_DATA, FILE_DELETE_CHILD, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ,
    FILE_GENERIC_WRITE, FILE_WRITE_DATA, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::check;
use super::scm::from_wide_ptr;

/// `ACCESS_ALLOWED_ACE_TYPE` and `ACCESS_DENIED_ACE_TYPE`.
const ALLOWED: u8 = 0;
const DENIED: u8 = 1;
/// `GENERIC_WRITE` and `GENERIC_ALL`, as an entry may hold them before they are mapped.
const GENERIC_WRITE: u32 = 0x4000_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
/// What lets an account replace a file, or put one beside it: write, delete, or change who may.
const CHANGES: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | FILE_DELETE_CHILD
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;

/// A security identifier: an account or a group.
#[derive(Clone, PartialEq, Eq)]
pub struct Sid(Vec<u8>);

impl Sid {
    /// The account or group of that name, such as `NT SERVICE\Observer` or `.\fxserver`.
    pub fn of_account(name: &str) -> io::Result<Self> {
        let name = wide(name);
        let (mut sid_size, mut domain_size, mut kind) = (0u32, 0u32, SID_NAME_USE::default());
        // SAFETY: null buffers with zero sizes only ask for the sizes; the call fails by design.
        unsafe {
            LookupAccountNameW(
                ptr::null(),
                name.as_ptr(),
                ptr::null_mut(),
                &raw mut sid_size,
                ptr::null_mut(),
                &raw mut domain_size,
                &raw mut kind,
            )
        };
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER.cast_signed()) {
            return Err(error);
        }
        let mut sid = vec![0u8; sid_size as usize];
        let mut domain = vec![0u16; domain_size as usize];
        // SAFETY: both buffers have the sizes the first call asked for.
        check(unsafe {
            LookupAccountNameW(
                ptr::null(),
                name.as_ptr(),
                sid.as_mut_ptr().cast(),
                &raw mut sid_size,
                domain.as_mut_ptr(),
                &raw mut domain_size,
                &raw mut kind,
            )
        })?;
        Ok(Self(sid))
    }

    /// A SID written as text, such as `S-1-5-18`.
    pub fn parse(text: &str) -> io::Result<Self> {
        let text = wide(text);
        let mut sid: PSID = ptr::null_mut();
        // SAFETY: the text is NUL-terminated; the SID the call allocates is copied, then freed.
        check(unsafe { ConvertStringSidToSidW(text.as_ptr(), &raw mut sid) })?;
        // SAFETY: the call returned a valid SID.
        let copy = unsafe { Self::copy(sid) };
        // SAFETY: allocated by ConvertStringSidToSidW, freed once.
        unsafe { LocalFree(sid) };
        Ok(copy)
    }

    /// The account this process runs as.
    pub fn current_user() -> io::Result<Self> {
        let mut token: HANDLE = ptr::null_mut();
        // SAFETY: the pseudo handle of this process needs no closing; `token` is an out pointer.
        check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) })?;
        let user = token_user(token);
        // SAFETY: opened above, closed once.
        unsafe { CloseHandle(token) };
        user
    }

    /// `DOMAIN\name`, when the SID still names an account.
    pub fn account_name(&self) -> Option<String> {
        let (mut name_size, mut domain_size, mut kind) = (0u32, 0u32, SID_NAME_USE::default());
        // SAFETY: null buffers with zero sizes only ask for the sizes; the call fails by design.
        unsafe {
            LookupAccountSidW(
                ptr::null(),
                self.as_psid(),
                ptr::null_mut(),
                &raw mut name_size,
                ptr::null_mut(),
                &raw mut domain_size,
                &raw mut kind,
            )
        };
        let mut name = vec![0u16; name_size as usize];
        let mut domain = vec![0u16; domain_size as usize];
        // SAFETY: both buffers have the sizes the first call asked for.
        let found = unsafe {
            LookupAccountSidW(
                ptr::null(),
                self.as_psid(),
                name.as_mut_ptr(),
                &raw mut name_size,
                domain.as_mut_ptr(),
                &raw mut domain_size,
                &raw mut kind,
            )
        };
        if found == 0 {
            return None;
        }
        let name = String::from_utf16_lossy(&name[..name_size as usize]);
        let domain = String::from_utf16_lossy(&domain[..domain_size as usize]);
        Some(if domain.is_empty() {
            name
        } else {
            format!(r"{domain}\{name}")
        })
    }

    pub(crate) fn as_psid(&self) -> PSID {
        self.0.as_ptr().cast_mut().cast()
    }

    /// # Safety
    ///
    /// `sid` points to a valid SID.
    pub(crate) unsafe fn copy(sid: PSID) -> Self {
        // SAFETY: the caller vouches for a valid SID, which is that many bytes long.
        let length = unsafe { GetLengthSid(sid) } as usize;
        // SAFETY: as above.
        Self(unsafe { std::slice::from_raw_parts(sid.cast::<u8>(), length) }.to_vec())
    }
}

impl fmt::Display for Sid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text: *mut u16 = ptr::null_mut();
        // SAFETY: the SID is valid; the string the call allocates is read, then freed.
        if unsafe { ConvertSidToStringSidW(self.as_psid(), &raw mut text) } == 0 {
            return Err(fmt::Error);
        }
        // SAFETY: a NUL-terminated string from the call above.
        let written = unsafe { from_wide_ptr(text) };
        // SAFETY: allocated by ConvertSidToStringSidW, freed once.
        unsafe { LocalFree(text.cast()) };
        formatter.write_str(&written.to_string_lossy())
    }
}

impl fmt::Debug for Sid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

pub(crate) fn token_user(token: HANDLE) -> io::Result<Sid> {
    let mut needed = 0;
    // SAFETY: a null buffer of size 0 only asks for the size, and fails by design.
    unsafe { GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &raw mut needed) };
    let mut buffer = vec![0u64; (needed as usize).div_ceil(size_of::<u64>())];
    // SAFETY: the buffer is `needed` bytes at least and aligned for the structure.
    check(unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &raw mut needed,
        )
    })?;
    // SAFETY: filled by the call above; the SID it points to lives in `buffer`.
    Ok(unsafe { Sid::copy((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid) })
}

/// What an account gets on a folder and everything in it, now and later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRight {
    /// Read, write, run and delete, as `icacls` calls Modify.
    Modify,
    ReadExecute,
    /// Nothing at all, whatever else allows it, but what is granted on a folder inside.
    Deny,
}

impl FolderRight {
    fn entry(self) -> (u32, ACCESS_MODE) {
        match self {
            Self::Modify => (
                FILE_GENERIC_READ | FILE_GENERIC_WRITE | FILE_GENERIC_EXECUTE | DELETE,
                GRANT_ACCESS,
            ),
            Self::ReadExecute => (FILE_GENERIC_READ | FILE_GENERIC_EXECUTE, GRANT_ACCESS),
            Self::Deny => (FILE_ALL_ACCESS, DENY_ACCESS),
        }
    }
}

/// Gives `sid` the right on the folder, inherited by all it holds, or on a file alone. What else it
/// had there stays.
pub fn grant(folder: &Path, sid: &Sid, right: FolderRight) -> io::Result<()> {
    let (access, mode) = right.entry();
    change(folder, sid, access, mode)
}

/// Whether `sid` holds the right on the folder itself, set there rather than inherited.
pub fn holds(folder: &Path, sid: &Sid, right: FolderRight) -> io::Result<bool> {
    let (access, mode) = right.entry();
    let allows = mode == GRANT_ACCESS;
    Ok(entries(folder)?.iter().any(|entry| {
        entry.sid == *sid
            && !entry.inherited
            && !entry.inherit_only
            && entry.allows == allows
            && entry.mask & access == access
    }))
}

/// Takes from `sid` every entry set on the folder itself, a denial too; what it inherits stays.
pub fn revoke(folder: &Path, sid: &Sid) -> io::Result<()> {
    let path = wide_path(folder)?;
    let current = Descriptor::read(&path, DACL_SECURITY_INFORMATION)?;
    // REVOKE_ACCESS takes the allowing entries alone: each entry goes by its index, the last first.
    let own: Vec<u32> = current
        .indexed_entries()
        .into_iter()
        .filter(|(_, entry)| &entry.sid == sid && !entry.inherited)
        .map(|(index, _)| index)
        .collect();
    if own.is_empty() {
        return Ok(());
    }
    for index in own.into_iter().rev() {
        // SAFETY: the list was read with the descriptor, which owns it and outlives the call;
        // `index` is one of its entries, and removing a later one first leaves it in place.
        check(unsafe { DeleteAce(current.dacl, index) })?;
    }
    set_list(&path, current.dacl)
}

/// Puts `list` on the file at `path`. Inherited entries are worked out again from the parent, and
/// the change reaches everything below a folder.
fn set_list(path: &[u16], list: *mut ACL) -> io::Result<()> {
    // SAFETY: the path is NUL-terminated and the caller's list valid.
    let set = unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            list,
            ptr::null(),
        )
    };
    if set != 0 {
        return Err(io::Error::from_raw_os_error(set.cast_signed()));
    }
    Ok(())
}

fn change(folder: &Path, sid: &Sid, access: u32, mode: ACCESS_MODE) -> io::Result<()> {
    let path = wide_path(folder)?;
    let current = Descriptor::read(&path, DACL_SECURITY_INFORMATION)?;
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: access,
        grfAccessMode: mode,
        grfInheritance: if folder.is_dir() {
            SUB_CONTAINERS_AND_OBJECTS_INHERIT
        } else {
            NO_INHERITANCE
        },
        Trustee: TRUSTEE_W {
            pMultipleTrustee: ptr::null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_UNKNOWN,
            ptstrName: sid.as_psid().cast(),
        },
    };
    let mut updated: *mut ACL = ptr::null_mut();
    // SAFETY: one entry whose SID outlives the call; the current list lives in `current`; the new
    // one is allocated by the call and freed below.
    let merged = unsafe { SetEntriesInAclW(1, &raw const entry, current.dacl, &raw mut updated) };
    if merged != 0 {
        return Err(io::Error::from_raw_os_error(merged.cast_signed()));
    }
    let set = set_list(&path, updated);
    // SAFETY: allocated by SetEntriesInAclW, freed once.
    unsafe { LocalFree(updated.cast()) };
    set
}

/// An entry of a file's or folder's list of rights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub sid: Sid,
    pub allows: bool,
    pub mask: u32,
    /// Inherited from a parent rather than set on the file itself.
    pub inherited: bool,
    /// Passed on to what is inside, without applying to the folder itself.
    pub inherit_only: bool,
}

/// The entries that allow or deny, in order.
pub fn entries(path: &Path) -> io::Result<Vec<Entry>> {
    let path = wide_path(path)?;
    let descriptor = Descriptor::read(&path, DACL_SECURITY_INFORMATION)?;
    Ok(descriptor.entries())
}

/// The accounts and groups that could replace `path` or put a file beside it: its owner, and
/// whoever an entry allows to write, delete or change its rights. Denials are not weighed.
pub fn writers(path: &Path) -> io::Result<Vec<Sid>> {
    let path = wide_path(path)?;
    let descriptor = Descriptor::read(&path, DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION)?;
    let mut writers: Vec<Sid> = descriptor.owner.iter().cloned().collect();
    for entry in descriptor.entries() {
        if entry.allows && !entry.inherit_only && entry.mask & CHANGES != 0 && !writers.contains(&entry.sid) {
            writers.push(entry.sid);
        }
    }
    Ok(writers)
}

/// A security descriptor read from a file, which holds the list it points to.
struct Descriptor {
    raw: PSECURITY_DESCRIPTOR,
    dacl: *mut ACL,
    owner: Option<Sid>,
}

impl Descriptor {
    fn read(path: &[u16], what: u32) -> io::Result<Self> {
        let (mut owner, mut dacl, mut raw): (PSID, *mut ACL, PSECURITY_DESCRIPTOR) =
            (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        let wants_owner = what & OWNER_SECURITY_INFORMATION != 0;
        // SAFETY: the path is NUL-terminated; the out pointers point into the descriptor the call
        // allocates, which `Drop` frees.
        let read = unsafe {
            GetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                what,
                if wants_owner {
                    &raw mut owner
                } else {
                    ptr::null_mut()
                },
                ptr::null_mut(),
                &raw mut dacl,
                ptr::null_mut(),
                &raw mut raw,
            )
        };
        if read != 0 {
            return Err(io::Error::from_raw_os_error(read.cast_signed()));
        }
        // SAFETY: when not null, the owner points into the descriptor, alive here.
        let valid = !owner.is_null() && unsafe { IsValidSid(owner) } != 0;
        // SAFETY: just checked to be a valid SID.
        let owner = valid.then(|| unsafe { Sid::copy(owner) });
        Ok(Self { raw, dacl, owner })
    }

    fn entries(&self) -> Vec<Entry> {
        self.indexed_entries()
            .into_iter()
            .map(|(_, entry)| entry)
            .collect()
    }

    /// The entries that allow or deny, each with its index in the list.
    fn indexed_entries(&self) -> Vec<(u32, Entry)> {
        if self.dacl.is_null() {
            return Vec::new();
        }
        // SAFETY: a list read with the descriptor, alive as long as `self`.
        let count = unsafe { (*self.dacl).AceCount };
        let mut entries = Vec::with_capacity(count.into());
        for index in 0..u32::from(count) {
            let mut ace: *mut core::ffi::c_void = ptr::null_mut();
            // SAFETY: `index` is below the list's count.
            if unsafe { GetAce(self.dacl, index, &raw mut ace) } == 0 {
                continue;
            }
            // SAFETY: every entry starts with its header.
            let header = unsafe { *ace.cast::<ACE_HEADER>() };
            if header.AceType != ALLOWED && header.AceType != DENIED {
                continue;
            }
            // An allowing and a denying entry share the layout: header, mask, then the SID.
            let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
            // SAFETY: an entry of either type holds its mask and its SID where the layout says.
            let (mask, sid) = unsafe { ((*ace).Mask, Sid::copy((&raw mut (*ace).SidStart).cast())) };
            let flags = u32::from(header.AceFlags);
            entries.push((
                index,
                Entry {
                    sid,
                    allows: header.AceType == ALLOWED,
                    mask,
                    inherited: flags & INHERITED_ACE != 0,
                    inherit_only: flags & INHERIT_ONLY_ACE != 0,
                },
            ));
        }
        entries
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: allocated by GetNamedSecurityInfoW, freed once; the list and owner live in it.
        unsafe { LocalFree(self.raw) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a path holds a NUL character",
        ));
    }
    wide.push(0);
    Ok(wide)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUILTIN\Users, the same on every Windows in every language.
    const USERS: &str = "S-1-5-32-545";

    fn explicit(path: &Path, sid: &Sid) -> Vec<Entry> {
        entries(path)
            .unwrap()
            .into_iter()
            .filter(|entry| &entry.sid == sid && !entry.inherited)
            .collect()
    }

    #[test]
    fn a_sid_reads_back_as_the_text_it_was_parsed_from() {
        assert_eq!(Sid::parse(USERS).unwrap().to_string(), USERS);
    }

    #[test]
    fn a_virtual_account_is_a_service_sid() {
        let sid = Sid::of_account(r"NT SERVICE\RpcSs").unwrap();

        assert!(sid.to_string().starts_with("S-1-5-80-"), "{sid}");
        let name = sid.account_name();
        assert!(
            name.as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(r"NT SERVICE\RpcSs")),
            "{name:?}"
        );
    }

    #[test]
    fn a_right_granted_on_a_folder_reaches_what_it_holds_and_goes_when_revoked() {
        let folder = tempfile::tempdir().unwrap();
        let users = Sid::parse(USERS).unwrap();

        grant(folder.path(), &users, FolderRight::Modify).unwrap();

        let granted = explicit(folder.path(), &users);
        assert_eq!(granted.len(), 1, "{granted:?}");
        assert!(granted[0].allows);
        assert_eq!(granted[0].mask & FILE_GENERIC_WRITE, FILE_GENERIC_WRITE);
        let file = folder.path().join("later.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(
            entries(&file)
                .unwrap()
                .iter()
                .any(|entry| entry.sid == users && entry.allows && entry.inherited),
            "a file made afterwards inherits the right"
        );

        revoke(folder.path(), &users).unwrap();
        assert_eq!(explicit(folder.path(), &users), Vec::new());
    }

    #[test]
    fn a_right_is_held_once_granted_and_no_longer_once_revoked() {
        let folder = tempfile::tempdir().unwrap();
        let inside = folder.path().join("inside");
        std::fs::create_dir(&inside).unwrap();
        let users = Sid::parse(USERS).unwrap();
        assert!(!holds(folder.path(), &users, FolderRight::Modify).unwrap());

        grant(folder.path(), &users, FolderRight::ReadExecute).unwrap();
        assert!(holds(folder.path(), &users, FolderRight::ReadExecute).unwrap());
        assert!(!holds(folder.path(), &users, FolderRight::Modify).unwrap());
        grant(folder.path(), &users, FolderRight::Modify).unwrap();
        assert!(holds(folder.path(), &users, FolderRight::Modify).unwrap());
        assert!(
            !holds(&inside, &users, FolderRight::Modify).unwrap(),
            "inherited, not set on the folder inside"
        );

        revoke(folder.path(), &users).unwrap();
        assert!(!holds(folder.path(), &users, FolderRight::Modify).unwrap());
    }

    // The denials below reach the test's own account, a member of Users: until they are taken back,
    // the test's folder cannot be removed.
    #[test]
    fn a_denial_is_set_as_its_own_entry_and_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        let users = Sid::parse(USERS).unwrap();

        grant(folder.path(), &users, FolderRight::Deny).unwrap();

        let denied = explicit(folder.path(), &users);
        assert_eq!(denied.len(), 1, "{denied:?}");
        assert!(!denied[0].allows);
        revoke(folder.path(), &users).unwrap();
        assert_eq!(explicit(folder.path(), &users), Vec::new());
        folder.close().unwrap();
    }

    #[test]
    fn a_file_alone_takes_a_denial_with_nothing_to_pass_on() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("observer.toml");
        std::fs::write(&file, b"").unwrap();
        let users = Sid::parse(USERS).unwrap();

        grant(&file, &users, FolderRight::Deny).unwrap();

        let denied = explicit(&file, &users);
        assert_eq!(denied.len(), 1, "{denied:?}");
        assert!(!denied[0].allows);
        assert_eq!(explicit(folder.path(), &users), Vec::new());
        revoke(&file, &users).unwrap();
        assert_eq!(explicit(&file, &users), Vec::new());
        folder.close().unwrap();
    }

    #[test]
    fn the_owner_of_a_folder_is_among_who_can_change_it() {
        let folder = tempfile::tempdir().unwrap();
        let me = Sid::current_user().unwrap();

        assert!(writers(folder.path()).unwrap().contains(&me));

        let users = Sid::parse(USERS).unwrap();
        grant(folder.path(), &users, FolderRight::ReadExecute).unwrap();
        assert!(
            !writers(folder.path()).unwrap().contains(&users),
            "reading and running changes nothing"
        );
        grant(folder.path(), &users, FolderRight::Modify).unwrap();
        assert!(writers(folder.path()).unwrap().contains(&users));
    }
}
