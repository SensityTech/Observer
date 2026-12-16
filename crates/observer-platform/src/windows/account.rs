//! A local account of FXServer's own, apart from Observer's: created with a password nobody types,
//! which only administrators and the system can read back, allowed to log on as a service and in
//! no other way, and left off the sign-in screen. Observer, running as the system, logs on as it
//! to start FXServer.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::{io, ptr};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE, NTSTATUS, WIN32_ERROR};
use windows_sys::Win32::NetworkManagement::NetManagement::{
    NERR_Success, NERR_UserNotFound, NetApiBufferFree, NetUserAdd, NetUserDel, NetUserGetInfo,
    NetUserSetInfo, UF_DONT_EXPIRE_PASSWD, UF_PASSWD_CANT_CHANGE, UF_SCRIPT, USER_INFO_1, USER_INFO_1003,
    USER_PRIV_USER,
};
use windows_sys::Win32::Security::Authentication::Identity::{
    LSA_HANDLE, LSA_OBJECT_ATTRIBUTES, LSA_UNICODE_STRING, LsaAddAccountRights, LsaClose, LsaFreeMemory,
    LsaNtStatusToWinError, LsaOpenPolicy, LsaRemoveAccountRights, LsaRetrievePrivateData,
    LsaStorePrivateData, POLICY_CREATE_ACCOUNT, POLICY_CREATE_SECRET, POLICY_GET_PRIVATE_INFORMATION,
    POLICY_LOOKUP_NAMES,
};
use windows_sys::Win32::Security::{LOGON32_LOGON_SERVICE, LOGON32_PROVIDER_DEFAULT, LogonUserW};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD, REG_OPTION_NON_VOLATILE,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows_sys::Win32::UI::Shell::{DeleteProfileW, LoadUserProfileW, PROFILEINFOW, UnloadUserProfile};

use super::acl::Sid;
use super::check;

/// `PI_NOUI`: a profile that cannot load says nothing on screen.
const PROFILE_NO_UI: u32 = 1;
/// Where Windows lists the accounts its sign-in screen leaves out.
const SIGN_IN_HIDDEN: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList";
/// Long enough that no one guesses it, from characters every password policy counts.
const PASSWORD_CHARS: usize = 32;
const CHARACTER_SETS: [&str; 4] = [
    "ABCDEFGHJKLMNPQRSTUVWXYZ",
    "abcdefghijkmnopqrstuvwxyz",
    "23456789",
    "-_.!#%+=:",
];
/// The way FXServer's account may log on, and the ways it may not.
pub const SERVICE_LOGON: &str = "SeServiceLogonRight";
pub const DENIED_LOGONS: [&str; 3] = [
    "SeDenyInteractiveLogonRight",
    "SeDenyRemoteInteractiveLogonRight",
    "SeDenyNetworkLogonRight",
];

/// A password, wiped from memory as it goes. It has no `Display` and its `Debug` says nothing.
pub struct Secret(Vec<u16>);

impl Secret {
    /// A new password, with one character at least of each kind a password policy may ask for.
    pub fn generate() -> io::Result<Self> {
        let alphabet: Vec<u16> = CHARACTER_SETS.concat().encode_utf16().collect();
        // Bytes past the last whole round of the alphabet would favour its first characters.
        let limit = u8::try_from(256 - 256 % alphabet.len()).unwrap_or(u8::MAX);
        loop {
            let mut chosen = Vec::with_capacity(PASSWORD_CHARS + 1);
            while chosen.len() < PASSWORD_CHARS {
                let mut bytes = [0u8; 64];
                getrandom::fill(&mut bytes).map_err(io::Error::other)?;
                chosen.extend(
                    bytes
                        .iter()
                        .filter(|&&byte| byte < limit)
                        .map(|&byte| alphabet[usize::from(byte) % alphabet.len()])
                        .take(PASSWORD_CHARS - chosen.len()),
                );
            }
            let has_every_kind = CHARACTER_SETS.iter().all(|set| {
                let set: Vec<u16> = set.encode_utf16().collect();
                chosen.iter().any(|unit| set.contains(unit))
            });
            if has_every_kind {
                chosen.push(0);
                return Ok(Self(chosen));
            }
            chosen.fill(0);
        }
    }

    /// The password, NUL-terminated.
    fn wide(&self) -> &[u16] {
        &self.0
    }

    fn as_lsa(&self) -> io::Result<LSA_UNICODE_STRING> {
        let units = self.0.len().saturating_sub(1);
        let bytes = u16::try_from(units * 2).map_err(io::Error::other)?;
        Ok(LSA_UNICODE_STRING {
            Length: bytes,
            MaximumLength: bytes,
            Buffer: self.0.as_ptr().cast_mut(),
        })
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret")
    }
}

/// What a local account says of itself, `None` when there is no such account.
pub fn account_comment(name: &str) -> io::Result<Option<String>> {
    let name = wide(name);
    let mut buffer: *mut u8 = ptr::null_mut();
    // SAFETY: the name is NUL-terminated; the call allocates the structure, freed below.
    let status = unsafe { NetUserGetInfo(ptr::null(), name.as_ptr(), 1, &raw mut buffer) };
    if status == NERR_UserNotFound {
        return Ok(None);
    }
    net(status)?;
    // SAFETY: level 1 fills a USER_INFO_1, whose strings live in the same allocation.
    let info = unsafe { ptr::read_unaligned(buffer.cast::<USER_INFO_1>()) };
    // SAFETY: as above.
    let comment = unsafe { super::scm::from_wide_ptr(info.usri1_comment) };
    // SAFETY: allocated by NetUserGetInfo, freed once.
    unsafe { NetApiBufferFree(buffer.cast()) };
    Ok(Some(comment.to_string_lossy().into_owned()))
}

/// Creates a local account in the Users group, whose password never expires and that cannot
/// change it. Needs an elevated process.
pub fn create_account(name: &str, comment: &str, password: &Secret) -> io::Result<()> {
    let mut name = wide(name);
    let mut comment = wide(comment);
    let info = USER_INFO_1 {
        usri1_name: name.as_mut_ptr(),
        usri1_password: password.wide().as_ptr().cast_mut(),
        usri1_password_age: 0,
        usri1_priv: USER_PRIV_USER,
        usri1_home_dir: ptr::null_mut(),
        usri1_comment: comment.as_mut_ptr(),
        usri1_flags: UF_SCRIPT | UF_DONT_EXPIRE_PASSWD | UF_PASSWD_CANT_CHANGE,
        usri1_script_path: ptr::null_mut(),
    };
    // SAFETY: the structure and its strings outlive the call; a null server is this machine.
    net(unsafe { NetUserAdd(ptr::null(), 1, (&raw const info).cast(), ptr::null_mut()) })
}

/// Gives the account a new password. Needs an elevated process.
pub fn set_password(name: &str, password: &Secret) -> io::Result<()> {
    let name = wide(name);
    let info = USER_INFO_1003 {
        usri1003_password: password.wide().as_ptr().cast_mut(),
    };
    // SAFETY: the name, the structure and the password outlive the call.
    net(unsafe {
        NetUserSetInfo(
            ptr::null(),
            name.as_ptr(),
            1003,
            (&raw const info).cast(),
            ptr::null_mut(),
        )
    })
}

/// Deletes the account. Says whether there was one. Needs an elevated process.
pub fn delete_account(name: &str) -> io::Result<bool> {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated.
    let status = unsafe { NetUserDel(ptr::null(), name.as_ptr()) };
    if status == NERR_UserNotFound {
        return Ok(false);
    }
    net(status).map(|()| true)
}

/// Deletes the account's profile, its folder under `C:\Users` included. Says whether there was
/// one. Needs an elevated process, and the profile not loaded.
pub fn delete_profile(sid: &Sid) -> io::Result<bool> {
    let sid = wide(&sid.to_string());
    // SAFETY: the SID is NUL-terminated; null path and computer mean the profile's own, here.
    if unsafe { DeleteProfileW(sid.as_ptr(), ptr::null(), ptr::null()) } != 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.cast_signed()) {
        return Ok(false);
    }
    Err(error)
}

/// Keeps the password where only administrators and the system read it back, under `key`; `None`
/// deletes it. Needs an elevated process.
pub fn store_secret(key: &str, secret: Option<&Secret>) -> io::Result<()> {
    let policy = Policy::open(POLICY_CREATE_SECRET)?;
    let key = Lsa::new(key)?;
    let value = secret.map(Secret::as_lsa).transpose()?;
    // SAFETY: both strings outlive the call; a null value deletes the secret.
    lsa(unsafe {
        LsaStorePrivateData(
            policy.0,
            &raw const key.string,
            value.as_ref().map_or(ptr::null(), ptr::from_ref),
        )
    })
}

/// The password kept under `key`, `None` when nothing is.
pub fn read_secret(key: &str) -> io::Result<Option<Secret>> {
    let policy = Policy::open(POLICY_GET_PRIVATE_INFORMATION)?;
    let key = Lsa::new(key)?;
    let mut value: *mut LSA_UNICODE_STRING = ptr::null_mut();
    // SAFETY: the key outlives the call; the value it allocates is copied, wiped and freed below.
    let status = unsafe { LsaRetrievePrivateData(policy.0, &raw const key.string, &raw mut value) };
    if status != 0 {
        // SAFETY: a plain conversion of a status code.
        let error = unsafe { LsaNtStatusToWinError(status) };
        if error == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        return Err(io::Error::from_raw_os_error(error.cast_signed()));
    }
    // SAFETY: on success the value is a counted UTF-16 string the call allocated.
    let secret = unsafe {
        let units = usize::from((*value).Length) / 2;
        let buffer = std::slice::from_raw_parts_mut((*value).Buffer, units);
        let mut copy = buffer.to_vec();
        buffer.fill(0);
        copy.push(0);
        LsaFreeMemory(value.cast());
        Secret(copy)
    };
    Ok(Some(secret))
}

/// Gives the account these rights, such as [`SERVICE_LOGON`]. Needs an elevated process.
pub fn add_rights(sid: &Sid, rights: &[&str]) -> io::Result<()> {
    let policy = Policy::open(POLICY_CREATE_ACCOUNT | POLICY_LOOKUP_NAMES)?;
    let rights = rights
        .iter()
        .map(|right| Lsa::new(right))
        .collect::<io::Result<Vec<_>>>()?;
    let strings: Vec<LSA_UNICODE_STRING> = rights.iter().map(|right| right.string).collect();
    // SAFETY: the SID and the strings, whose text `rights` holds, outlive the call.
    lsa(unsafe {
        LsaAddAccountRights(
            policy.0,
            sid.as_psid(),
            strings.as_ptr(),
            u32::try_from(strings.len()).map_err(io::Error::other)?,
        )
    })
}

/// Takes every right the account was given. Needs an elevated process.
pub fn remove_rights(sid: &Sid) -> io::Result<()> {
    let policy = Policy::open(POLICY_CREATE_ACCOUNT | POLICY_LOOKUP_NAMES)?;
    // SAFETY: the SID outlives the call; all rights go, so no list is given.
    let status = unsafe { LsaRemoveAccountRights(policy.0, sid.as_psid(), u8::from(true), ptr::null(), 0) };
    // SAFETY: a plain conversion of a status code.
    if status != 0 && unsafe { LsaNtStatusToWinError(status) } == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    lsa(status)
}

/// Leaves the account off the sign-in screen, or puts it back. Needs an elevated process.
pub fn hide_from_sign_in(name: &str, hidden: bool) -> io::Result<()> {
    let key_name = wide(SIGN_IN_HIDDEN);
    let value = wide(name);
    let mut key: HKEY = ptr::null_mut();
    if hidden {
        // SAFETY: the name is NUL-terminated; the key it opens is closed below.
        registry(unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                key_name.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
                ptr::null(),
                &raw mut key,
                ptr::null_mut(),
            )
        })?;
        let shown = 0u32.to_le_bytes();
        // SAFETY: the key is open; a REG_DWORD of four bytes.
        let set = registry(unsafe { RegSetValueExW(key, value.as_ptr(), 0, REG_DWORD, shown.as_ptr(), 4) });
        // SAFETY: opened above, closed once.
        unsafe { RegCloseKey(key) };
        return set;
    }
    // SAFETY: the name is NUL-terminated; the key it opens is closed below.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            key_name.as_ptr(),
            0,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            &raw mut key,
        )
    };
    if opened == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    registry(opened)?;
    // SAFETY: the key is open and the value name NUL-terminated.
    let deleted = unsafe { RegDeleteValueW(key, value.as_ptr()) };
    // SAFETY: opened above, closed once.
    unsafe { RegCloseKey(key) };
    if deleted == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    registry(deleted)
}

/// What Observer needs, as the system, to start FXServer as its account: to log on as it and load
/// its profile, then to start a process with its token.
pub const START_AS_ANOTHER: [&str; 4] = [
    "SeAssignPrimaryTokenPrivilege",
    "SeIncreaseQuotaPrivilege",
    "SeBackupPrivilege",
    "SeRestorePrivilege",
];

/// Turns on privileges this process holds: a privilege may be held and still off. One it does not
/// hold is an error that names it.
pub fn enable_privileges(names: &[&str]) -> io::Result<()> {
    use windows_sys::Win32::Foundation::{ERROR_NOT_ALL_ASSIGNED, GetLastError, LUID};
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle of this process needs no closing; `token` is an out pointer.
    check(unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &raw mut token,
        )
    })?;
    // SAFETY: opened above and ours.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    for name in names {
        let wide_name = wide(name);
        let mut luid = LUID::default();
        // SAFETY: the name is NUL-terminated; a null system is this one.
        check(unsafe { LookupPrivilegeValueW(ptr::null(), wide_name.as_ptr(), &raw mut luid) })?;
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: the token is open for adjusting; the structure holds the one privilege it counts.
        check(unsafe {
            AdjustTokenPrivileges(
                token.as_raw_handle(),
                0,
                &raw const privileges,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        })?;
        // The call succeeds for a privilege the token does not hold, and says so only here.
        // SAFETY: reads this thread's last error, just set by the call above.
        if unsafe { GetLastError() } == ERROR_NOT_ALL_ASSIGNED {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("this process does not hold {name}"),
            ));
        }
    }
    Ok(())
}

/// A logon of the account, with its profile loaded: what FXServer starts as. Unloads the profile
/// and closes the logon as it goes.
pub struct Logon {
    token: OwnedHandle,
    profile: Option<usize>,
}

impl Logon {
    /// Logs on as a service, which the account must be allowed to; needs an elevated process to
    /// load its profile.
    pub fn service(name: &str, password: &Secret) -> io::Result<Self> {
        enable_privileges(&START_AS_ANOTHER)?;
        let user = wide(name);
        let domain = wide(".");
        let mut token: HANDLE = ptr::null_mut();
        // SAFETY: every string is NUL-terminated and outlives the call; `token` is an out pointer.
        check(unsafe {
            LogonUserW(
                user.as_ptr(),
                domain.as_ptr(),
                password.wide().as_ptr(),
                LOGON32_LOGON_SERVICE,
                LOGON32_PROVIDER_DEFAULT,
                &raw mut token,
            )
        })?;
        // SAFETY: LogonUserW succeeded, so the token is open and ours.
        let token = unsafe { OwnedHandle::from_raw_handle(token) };
        let mut user = user;
        let mut profile = PROFILEINFOW {
            dwSize: super::size_u32::<PROFILEINFOW>(),
            dwFlags: PROFILE_NO_UI,
            lpUserName: user.as_mut_ptr(),
            ..PROFILEINFOW::default()
        };
        // SAFETY: the token is open, and the structure and the name it points to outlive the call.
        check(unsafe { LoadUserProfileW(token.as_raw_handle(), &raw mut profile) })?;
        Ok(Self {
            token,
            profile: Some(profile.hProfile as usize),
        })
    }

    /// A logon of this process's own account, with no profile loaded: for the tests, which may
    /// start a process the way FXServer starts as another account without being an administrator.
    #[cfg(test)]
    pub(crate) fn own_restricted() -> io::Result<Self> {
        use windows_sys::Win32::Security::{
            CreateRestrictedToken, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY,
            TOKEN_DUPLICATE, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        let mut own: HANDLE = ptr::null_mut();
        let access = TOKEN_DUPLICATE
            | TOKEN_QUERY
            | TOKEN_ASSIGN_PRIMARY
            | TOKEN_ADJUST_DEFAULT
            | TOKEN_ADJUST_SESSIONID;
        // SAFETY: the pseudo handle of this process needs no closing; `own` is an out pointer.
        check(unsafe { OpenProcessToken(GetCurrentProcess(), access, &raw mut own) })?;
        // SAFETY: opened above and ours.
        let own = unsafe { OwnedHandle::from_raw_handle(own) };
        let mut restricted: HANDLE = ptr::null_mut();
        // SAFETY: a copy of this process's token with nothing taken away: a child token, which
        // this process may start a process with.
        check(unsafe {
            CreateRestrictedToken(
                own.as_raw_handle(),
                0,
                0,
                ptr::null(),
                0,
                ptr::null(),
                0,
                ptr::null(),
                &raw mut restricted,
            )
        })?;
        Ok(Self {
            // SAFETY: CreateRestrictedToken succeeded, so the token is open and ours.
            token: unsafe { OwnedHandle::from_raw_handle(restricted) },
            profile: None,
        })
    }

    pub(crate) fn token(&self) -> HANDLE {
        self.token.as_raw_handle()
    }
}

impl Drop for Logon {
    fn drop(&mut self) {
        if let Some(profile) = self.profile {
            // SAFETY: the profile was loaded with this token, which is still open.
            unsafe { UnloadUserProfile(self.token.as_raw_handle(), profile as HANDLE) };
        }
    }
}

impl std::fmt::Debug for Logon {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Logon")
    }
}

/// An open handle on this machine's security policy.
struct Policy(LSA_HANDLE);

impl Policy {
    fn open(access: i32) -> io::Result<Self> {
        let attributes = LSA_OBJECT_ATTRIBUTES::default();
        let mut handle: LSA_HANDLE = 0;
        // SAFETY: zeroed attributes are what the call expects; a null name is this machine.
        lsa(unsafe {
            LsaOpenPolicy(
                ptr::null(),
                &raw const attributes,
                access.cast_unsigned(),
                &raw mut handle,
            )
        })?;
        Ok(Self(handle))
    }
}

impl Drop for Policy {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, closed once.
        unsafe { LsaClose(self.0) };
    }
}

/// A counted string for the LSA, with the text it points to.
struct Lsa {
    _text: Vec<u16>,
    string: LSA_UNICODE_STRING,
}

impl Lsa {
    fn new(text: &str) -> io::Result<Self> {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        let bytes = u16::try_from(units.len() * 2).map_err(io::Error::other)?;
        let string = LSA_UNICODE_STRING {
            Length: bytes,
            MaximumLength: bytes,
            Buffer: units.as_mut_ptr(),
        };
        Ok(Self { _text: units, string })
    }
}

fn lsa(status: NTSTATUS) -> io::Result<()> {
    if status == 0 {
        return Ok(());
    }
    // SAFETY: a plain conversion of a status code.
    let error = unsafe { LsaNtStatusToWinError(status) };
    Err(io::Error::from_raw_os_error(error.cast_signed()))
}

fn net(status: u32) -> io::Result<()> {
    if status == NERR_Success {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.cast_signed()))
    }
}

fn registry(status: WIN32_ERROR) -> io::Result<()> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.cast_signed()))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(secret: &Secret) -> String {
        String::from_utf16(&secret.0[..secret.0.len() - 1]).unwrap()
    }

    #[test]
    fn a_password_is_long_and_has_every_kind_of_character() {
        let first = Secret::generate().unwrap();
        let second = Secret::generate().unwrap();

        let password = text(&first);
        assert_eq!(password.chars().count(), PASSWORD_CHARS);
        for set in CHARACTER_SETS {
            assert!(password.chars().any(|character| set.contains(character)), "{set}");
        }
        assert_eq!(first.0.last(), Some(&0), "a NUL ends it for Windows");
        assert_ne!(password, text(&second));
    }

    #[test]
    fn a_password_never_shows_in_a_log() {
        let secret = Secret::generate().unwrap();

        assert_eq!(format!("{secret:?}"), "Secret");
    }

    #[test]
    fn a_privilege_held_is_turned_on_and_one_not_held_is_named() {
        enable_privileges(&["SeChangeNotifyPrivilege"]).unwrap();

        let error = enable_privileges(&["SeTcbPrivilege"]).unwrap_err();
        assert!(error.to_string().contains("SeTcbPrivilege"), "{error}");
    }

    #[test]
    fn an_account_nobody_created_has_no_comment() {
        assert_eq!(account_comment("observer-no-such-account").unwrap(), None);
    }

    #[test]
    fn the_counted_string_of_a_password_leaves_its_nul_out() {
        let secret = Secret::generate().unwrap();
        let counted = secret.as_lsa().unwrap();

        assert_eq!(usize::from(counted.Length), PASSWORD_CHARS * 2);
    }
}
