//! File access: the rights an access holds, the rules that grant and deny them, how a client's path
//! is normalised, and the decision for one operation on one path. Pure, so that what an access may
//! do is computed the same way by the SFTP server, the panel's rule tester and the tests.

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::delegation::Account;
use crate::error::ErrorCode;
use crate::permissions::Permissions;
use ts_rs::TS;

/// One thing an access may do to an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Right {
    List,
    Read,
    Create,
    Modify,
    Rename,
    Delete,
    MakeFolder,
    RemoveFolder,
}

impl Right {
    pub const ALL: [Right; 8] = [
        Right::List,
        Right::Read,
        Right::Create,
        Right::Modify,
        Right::Rename,
        Right::Delete,
        Right::MakeFolder,
        Right::RemoveFolder,
    ];

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// A set of rights. On the wire and in the database, a list of their names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, TS)]
#[ts(export, as = "Vec<Right>")]
pub struct Rights(u8);

impl Rights {
    pub const NONE: Self = Self(0);
    /// Each of these can be rebuilt from the others (a delete then a create is a modify), so a
    /// deny of one denies the four.
    pub const CHANGES: Self = Self::of(&[Right::Create, Right::Modify, Right::Rename, Right::Delete]);
    pub const VIEW: Self = Self::of(&[Right::List, Right::Read]);
    /// A drop box: writes, but cannot read back.
    pub const UPLOAD: Self = Self::of(&[Right::List, Right::Create, Right::Modify, Right::MakeFolder]);
    pub const EDIT: Self = Self::of(&[
        Right::List,
        Right::Read,
        Right::Create,
        Right::Modify,
        Right::Rename,
        Right::MakeFolder,
    ]);
    pub const FULL: Self = Self(0xff);
    /// What a group may grant and still reach no further than Read.
    const READ_REACH: Self = Self::of(&[Right::List, Right::Read, Right::MakeFolder]);

    pub const fn of(rights: &[Right]) -> Self {
        let mut bits = 0;
        let mut index = 0;
        while index < rights.len() {
            bits |= rights[index].bit();
            index += 1;
        }
        Self(bits)
    }

    pub const fn contains(self, right: Right) -> bool {
        self.0 & right.bit() != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn is_within(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Right> {
        Right::ALL.into_iter().filter(move |right| self.contains(*right))
    }

    /// The rights a deny of these refuses: a deny of any change refuses every change.
    const fn denied(self) -> Self {
        if self.0 & Self::CHANGES.0 == 0 {
            self
        } else {
            self.union(Self::CHANGES)
        }
    }
}

impl Serialize for Rights {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for Rights {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::of(&Vec::<Right>::deserialize(deserializer)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Effect {
    Allow,
    Deny,
}

/// How far below its folder a rule reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Depth {
    /// The folder's own entries.
    Folder,
    /// The folder's entries and everything below them.
    Tree,
}

/// One rule of a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Rule {
    pub effect: Effect,
    /// A folder of the server, `/`-separated; each component a name or a name glob. Empty is the
    /// server folder itself.
    pub folder: String,
    pub depth: Depth,
    /// Name globs. On an allow rule they filter entries; on a deny rule an entry is matched when
    /// its own name, or the name of a folder on the way below the rule's folder, matches. Empty
    /// means every entry.
    #[serde(default)]
    pub names: Vec<String>,
    pub rights: Rights,
    /// The largest file a create or modify may leave, for an allow rule.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub max_file_size: Option<u64>,
}

/// What makes a rule unusable, by field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleField {
    Folder,
    Names,
    Rights,
    MaxFileSize,
}

impl RuleField {
    pub const fn key(self) -> &'static str {
        match self {
            RuleField::Folder => "folder",
            RuleField::Names => "names",
            RuleField::Rights => "rights",
            RuleField::MaxFileSize => "maxFileSize",
        }
    }
}

impl Rule {
    pub fn check(&self) -> Result<(), RuleField> {
        if !self.folder.is_empty() && !self.folder.split('/').all(valid_glob) {
            return Err(RuleField::Folder);
        }
        if !self.names.iter().all(|name| valid_glob(name)) {
            return Err(RuleField::Names);
        }
        if self.rights.is_empty() {
            return Err(RuleField::Rights);
        }
        match (self.effect, self.max_file_size) {
            (Effect::Deny, Some(_)) | (Effect::Allow, Some(0)) => Err(RuleField::MaxFileSize),
            _ => Ok(()),
        }
    }

    fn folder_components(&self) -> impl Iterator<Item = &str> {
        self.folder.split('/').filter(|component| !component.is_empty())
    }

    fn folder_len(&self) -> usize {
        self.folder_components().count()
    }
}

/// A glob is one path component: `*` and `?` are its only wildcards, and `**` is refused, since
/// depth is the rule's own field.
fn valid_glob(glob: &str) -> bool {
    !glob.is_empty()
        && glob != "."
        && glob != ".."
        && !glob.contains("**")
        && !glob.contains(['/', '\\', ':', '\0'])
        && !glob.chars().any(char::is_control)
}

/// Whether `name` matches `glob`: `*` is any run of characters, `?` one character, and every other
/// character, `[` and `]` included, stands for itself, since FiveM names its categories `[maps]`.
pub fn glob_matches(glob: &str, name: &str, ignore_case: bool) -> bool {
    // Byte offsets into both, read a character at a time: it runs for every name of every path a
    // listing walks, so nothing is allocated.
    let at = |text: &str, offset: usize| text[offset..].chars().next();
    let (mut g, mut n) = (0, 0);
    // Where the last `*` was, and the name position it currently stands for the run up to.
    let mut star: Option<(usize, usize)> = None;
    while let Some(c) = at(name, n) {
        match at(glob, g) {
            Some('*') => {
                star = Some((g, n));
                g += 1;
            }
            Some(p) if p == '?' || fold(p, ignore_case) == fold(c, ignore_case) => {
                g += p.len_utf8();
                n += c.len_utf8();
            }
            _ => match star {
                Some((star_g, star_n)) => {
                    let next = star_n + at(name, star_n).map_or(1, char::len_utf8);
                    g = star_g + 1;
                    n = next;
                    star = Some((star_g, next));
                }
                None => return false,
            },
        }
    }
    glob[g..].chars().all(|c| c == '*')
}

/// Each character's simple uppercase, one to one as NTFS compares names: never expanded (ß stays ß).
fn fold(c: char, ignore_case: bool) -> char {
    if !ignore_case {
        return c;
    }
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

/// Names refused anywhere in the tree, to file access and to file changes alike: they hold
/// passwords, keys and the server's own credentials.
pub const NEVER_SHOW: &[&str] = &[
    "txData",
    ".replxx_history",
    "*.kdbx",
    "*.pem",
    "*.key",
    "*.pfx",
    "*.p12",
    "id_rsa*",
    "id_ecdsa*",
    "id_ed25519*",
    ".env",
    ".env.*",
];

/// File access's own refusals by name: a repository's objects hold every version it tracked, its
/// config often a token, and upload files are Observer's own.
pub const REFUSED_NAMES: &[&str] = &[".git", ".observer-upload-*"];

/// The files the server's cfg exec chain runs, from the cfg it is launched with, as paths below its
/// folder: each `exec` target, whether a file is there or not. They hold the server's secrets and
/// run with every right on its console, so they are never reachable (decision 6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Executed {
    paths: Vec<Vec<String>>,
    /// Whether every file the chain may run is among `paths`: otherwise any `.cfg` may be one.
    whole: bool,
}

impl Executed {
    /// Nothing known of the chain: every `.cfg` is taken for one of its files.
    pub fn unknown() -> Self {
        Self::default()
    }

    pub fn new(paths: Vec<Vec<String>>, whole: bool) -> Self {
        Self { paths, whole }
    }

    pub fn paths(&self) -> &[Vec<String>] {
        &self.paths
    }

    pub fn is_whole(&self) -> bool {
        self.whole
    }

    /// Whether the entry at `path` is refused as a file of the chain: one of its paths, compared
    /// without case, whatever its extension; or, while the chain is not known whole, any `.cfg`.
    pub fn refuses(&self, path: &[String]) -> bool {
        let named = self.paths.iter().any(|run| {
            run.len() == path.len()
                && run.iter().zip(path).all(|(a, b)| {
                    a.chars()
                        .map(|c| fold(c, true))
                        .eq(b.chars().map(|c| fold(c, true)))
                })
        });
        let cfg = path.last().is_some_and(|name| {
            name.len() > 4
                && name
                    .get(name.len() - 4..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(".cfg"))
        });
        named || !self.whole && cfg
    }
}

/// Whether the entry at `path` is refused whatever the rules: a name refused anywhere; a file the
/// cfg exec chain runs, or any `.cfg` while that chain is not known whole (see [`Executed`]);
/// FXServer's `cache` folder at the root; and anything under `refused`, the paths of Observer's
/// own folders and files and of the other servers' folders that lie inside the server folder.
pub fn built_in_refusal(path: &[String], refused: &[Vec<String>], executed: &Executed) -> bool {
    let cfg = executed.refuses(path);
    let cache = path
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case("cache"));
    let inside = refused.iter().any(|prefix| {
        !prefix.is_empty()
            && path.len() >= prefix.len()
            && prefix
                .iter()
                .zip(path)
                .all(|(a, b)| glob_matches(a, b, true) && glob_matches(b, a, true))
    });
    refused_by_name(path) || cfg || cache || inside
}

/// The prefix of Observer's temporary upload files.
pub const UPLOAD_PREFIX: &str = ".observer-upload-";

/// Whether a component of `path` is one of the names refused anywhere, compared without case.
pub fn refused_by_name(path: &[String]) -> bool {
    path.iter().any(|component| {
        NEVER_SHOW
            .iter()
            .chain(REFUSED_NAMES)
            .any(|glob| glob_matches(glob, component, true))
    })
}

/// Why a client's path was refused before any rule was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// NUL, a backslash or a control character.
    Character,
    /// A colon, a trailing dot or space, or a reserved device name: Windows would alias them.
    Name,
    TooLong,
}

pub const MAX_COMPONENTS: usize = 64;
pub const MAX_COMPONENT_BYTES: usize = 255;
pub const MAX_PATH_BYTES: usize = 1024;

/// Normalises a client's path into components below the root. `.` and `..` are resolved as text
/// and clamped at the root, as OpenSSH's chroot does; nothing is resolved through the file system.
pub fn normalise(raw: &str) -> Result<Vec<String>, PathError> {
    if raw.len() > MAX_PATH_BYTES {
        return Err(PathError::TooLong);
    }
    if raw.chars().any(|c| c == '\0' || c == '\\' || c.is_control()) {
        return Err(PathError::Character);
    }
    let mut components: Vec<String> = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                components.pop();
            }
            name => {
                if name.len() > MAX_COMPONENT_BYTES {
                    return Err(PathError::TooLong);
                }
                if !portable_name(name) {
                    return Err(PathError::Name);
                }
                components.push(name.to_owned());
            }
        }
    }
    if components.len() > MAX_COMPONENTS {
        return Err(PathError::TooLong);
    }
    Ok(components)
}

/// A name both systems keep as it is: no alternate data stream, no trailing dot or space that
/// Windows strips, no device name Windows opens instead of a file.
fn portable_name(name: &str) -> bool {
    if name.contains(':') || name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper: String = stem.chars().map(|c| fold(c, true)).collect();
    let device = match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        _ => ["COM", "LPT"].iter().any(|prefix| {
            upper.strip_prefix(prefix).is_some_and(|rest| {
                matches!(
                    rest,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        }),
    };
    !device
}

/// Whether a new entry may take this name: one shaped like a Windows short alias (`SERVER~1.CFG`)
/// could stand for another file, so it is never created.
pub fn creatable(name: &str) -> bool {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (name, None),
    };
    let Some((base, number)) = stem.rsplit_once('~') else {
        return true;
    };
    let alias = !base.is_empty()
        && base.chars().count() <= 6
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
        && extension.is_none_or(|extension| extension.chars().count() <= 3);
    !alias
}

/// How names are compared: on Windows without case everywhere; on Linux allow rules compare with
/// case, while deny rules and the built-in names never do, so `Server.CFG` is refused like
/// `server.cfg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaseRules {
    pub allows_ignore_case: bool,
}

impl CaseRules {
    pub const WINDOWS: Self = Self {
        allows_ignore_case: true,
    };
    pub const LINUX: Self = Self {
        allows_ignore_case: false,
    };

    pub const fn host() -> Self {
        if cfg!(windows) { Self::WINDOWS } else { Self::LINUX }
    }

    const fn ignore_case(self, effect: Effect) -> bool {
        match effect {
            Effect::Allow => self.allows_ignore_case,
            Effect::Deny => true,
        }
    }
}

/// The rules of every group an access holds, as the decision reads them.
#[derive(Debug, Clone, Copy)]
pub struct RuleSet<'a> {
    pub groups: &'a [(i64, &'a [Rule])],
    pub case: CaseRules,
}

/// The rule that decided, by group id and position in the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleRef {
    pub group: i64,
    pub index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allowed {
        rule: RuleRef,
        /// The largest `maxFileSize` among the allowing rules, when every one of them sets one.
        max_file_size: Option<u64>,
    },
    Denied {
        rule: RuleRef,
    },
    /// No rule grants it.
    NoRule,
}

impl Decision {
    pub const fn is_allowed(self) -> bool {
        matches!(self, Decision::Allowed { .. })
    }
}

impl RuleSet<'_> {
    fn rules(&self) -> impl Iterator<Item = (RuleRef, &Rule)> {
        self.groups.iter().flat_map(|(group, rules)| {
            rules
                .iter()
                .enumerate()
                .map(move |(index, rule)| (RuleRef { group: *group, index }, rule))
        })
    }

    /// The decision for `right` on the entry at `path` (never the root). Built-in refusals are
    /// checked apart, before this.
    pub fn decide(&self, path: &[String], right: Right) -> Decision {
        let Some((name, parent)) = path.split_last() else {
            return Decision::NoRule;
        };
        if let Some(rule) = self.denying(path, right) {
            return Decision::Denied { rule };
        }
        let ignore_case = self.case.ignore_case(Effect::Allow);
        let mut first: Option<RuleRef> = None;
        // `None` once a rule without a limit allows it.
        let mut limit: Option<u64> = Some(0);
        for (reference, rule) in self.rules() {
            if rule.effect != Effect::Allow
                || !rule.rights.contains(right)
                || !folder_reaches(rule, parent, ignore_case)
            {
                continue;
            }
            // `makeFolder` is not filtered by names, every other right is.
            if right != Right::MakeFolder && !names_match(&rule.names, name, ignore_case) {
                continue;
            }
            first.get_or_insert(reference);
            limit = limit.zip(rule.max_file_size).map(|(old, size)| old.max(size));
        }
        match first {
            Some(rule) => Decision::Allowed {
                rule,
                max_file_size: limit,
            },
            None => Decision::NoRule,
        }
    }

    /// The first deny rule that refuses `right` on the entry at `path`.
    pub fn denying(&self, path: &[String], right: Right) -> Option<RuleRef> {
        self.rules()
            .find(|(_, rule)| {
                rule.effect == Effect::Deny
                    && rule.rights.denied().contains(right)
                    && deny_matches(rule, path)
            })
            .map(|(reference, _)| reference)
    }

    /// Whether any deny rule, whatever rights it names, matches the entry at `path`.
    pub fn any_deny(&self, path: &[String]) -> Option<RuleRef> {
        self.rules()
            .find(|(_, rule)| rule.effect == Effect::Deny && deny_matches(rule, path))
            .map(|(reference, _)| reference)
    }

    /// Whether the folder at `path` may be listed: an allow rule whose folder is this one (or
    /// above it, for a tree) grants `list`, its names ignored, and no deny refuses `list` to it.
    pub fn may_list(&self, path: &[String]) -> bool {
        if !path.is_empty() && self.denying(path, Right::List).is_some() {
            return false;
        }
        let ignore_case = self.case.ignore_case(Effect::Allow);
        self.rules().any(|(_, rule)| {
            rule.effect == Effect::Allow
                && rule.rights.contains(Right::List)
                && folder_reaches(rule, path, ignore_case)
        })
    }

    /// Whether the folder at `path` lies on the way to an allow rule's folder, so that it is shown
    /// even though it grants nothing.
    pub fn on_the_way(&self, path: &[String]) -> bool {
        let ignore_case = self.case.ignore_case(Effect::Allow);
        self.rules().any(|(_, rule)| {
            rule.effect == Effect::Allow
                && rule.folder_len() > path.len()
                && rule
                    .folder_components()
                    .zip(path)
                    .all(|(glob, component)| glob_matches(glob, component, ignore_case))
        })
    }

    /// Whether a listing shows the entry at `path`: no deny refuses it `list`, and some rule
    /// lets the access do something with it, or, for a folder, leads through it.
    pub fn shows(&self, path: &[String], folder: bool) -> bool {
        if self.denying(path, Right::List).is_some() {
            return false;
        }
        if folder && (self.may_list(path) || self.on_the_way(path)) {
            return true;
        }
        Right::ALL
            .into_iter()
            .filter(|right| *right != Right::MakeFolder)
            .any(|right| self.decide(path, right).is_allowed())
    }
}

/// Whether the rule reaches into `folder`: its own folder, or one below it for a tree.
fn folder_reaches(rule: &Rule, folder: &[String], ignore_case: bool) -> bool {
    let length = rule.folder_len();
    let deep_enough = match rule.depth {
        Depth::Folder => folder.len() == length,
        Depth::Tree => folder.len() >= length,
    };
    deep_enough
        && rule
            .folder_components()
            .zip(folder)
            .all(|(glob, component)| glob_matches(glob, component, ignore_case))
}

/// Whether a deny rule matches the entry at `path` or any folder above it: what a deny hides
/// or protects, it hides or protects with everything inside.
fn deny_matches(rule: &Rule, path: &[String]) -> bool {
    (1..=path.len()).any(|length| deny_matches_entry(rule, &path[..length]))
}

fn deny_matches_entry(rule: &Rule, path: &[String]) -> bool {
    let Some((_, parent)) = path.split_last() else {
        return false;
    };
    if !folder_reaches(rule, parent, true) {
        return false;
    }
    // The entry's own name, or a folder's on the way below the rule's folder.
    rule.names.is_empty()
        || path[rule.folder_len()..]
            .iter()
            .any(|component| names_match(&rule.names, component, true))
}

fn names_match(names: &[String], name: &str, ignore_case: bool) -> bool {
    names.is_empty() || names.iter().any(|glob| glob_matches(glob, name, ignore_case))
}

/// How far a group reaches, shown beside it with its danger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Reach {
    /// Lists, reads and makes folders only.
    Read,
    /// Changes only asset files: streamed models and textures, images, audio, fonts.
    Assets,
    /// Changes anything else, which can run code on the host.
    Code,
}

/// File types players download as data, which run nothing.
pub const ASSET_EXTENSIONS: &[&str] = &[
    "ytd", "ydr", "yft", "ybn", "ymap", "ytyp", "ycd", "ynv", "ypt", "ydd", "awc", "png", "jpg", "jpeg",
    "webp", "gif", "ogg", "mp3", "wav", "ttf", "otf", "woff", "woff2",
];

pub fn reach(rules: &[Rule]) -> Reach {
    let mut reach = Reach::Read;
    for rule in rules.iter().filter(|rule| rule.effect == Effect::Allow) {
        if rule.rights.is_within(Rights::READ_REACH) {
            continue;
        }
        if rule.names.is_empty() || !rule.names.iter().all(|glob| asset_glob(glob)) {
            return Reach::Code;
        }
        reach = Reach::Assets;
    }
    reach
}

/// A glob that can only match one asset type: it ends with a literal extension from the list.
fn asset_glob(glob: &str) -> bool {
    glob.rsplit_once('.').is_some_and(|(_, extension)| {
        !extension.contains(['*', '?'])
            && ASSET_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

impl fmt::Display for Right {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Right::List => "list",
            Right::Read => "read",
            Right::Create => "create",
            Right::Modify => "modify",
            Right::Rename => "rename",
            Right::Delete => "delete",
            Right::MakeFolder => "makeFolder",
            Right::RemoveFolder => "removeFolder",
        };
        f.write_str(name)
    }
}

/// Whether `ip` falls in one of the CIDR blocks; an empty list allows every address. An IPv4
/// address reached over IPv6 (`::ffff:a.b.c.d`) is compared as IPv4. A block that does not parse
/// allows nothing.
pub fn network_allows(networks: &[String], ip: IpAddr) -> bool {
    if networks.is_empty() {
        return true;
    }
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    };
    networks.iter().any(|network| block_contains(network, ip))
}

fn block_contains(block: &str, ip: IpAddr) -> bool {
    let (address, length) = match block.split_once('/') {
        Some((address, length)) => (address, length.parse::<u32>().ok()),
        None => (block, None),
    };
    match (address.parse::<IpAddr>(), ip) {
        (Ok(IpAddr::V4(network)), IpAddr::V4(ip)) => {
            let length = length.unwrap_or(32);
            length <= 32 && mask_v4(u32::from(network), length) == mask_v4(u32::from(ip), length)
        }
        (Ok(IpAddr::V6(network)), IpAddr::V6(ip)) => {
            let length = length.unwrap_or(128);
            length <= 128 && mask_v6(u128::from(network), length) == mask_v6(u128::from(ip), length)
        }
        _ => false,
    }
}

fn mask_v4(address: u32, length: u32) -> u32 {
    address.checked_shr(32 - length).unwrap_or(0)
}

fn mask_v6(address: u128, length: u32) -> u128 {
    address.checked_shr(128 - length).unwrap_or(0)
}

/// A pipeline's access: a login without a person, for CI/CD uploads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceAccess {
    pub id: i64,
    /// The pipeline's name; it logs in as `+name`.
    pub name: String,
    pub enabled: bool,
    pub networks: Vec<String>,
    pub groups: Vec<FileGroup>,
    pub keys: Vec<AccessKey>,
    /// Bytes per second each of its sessions reads and writes at most; `None` for no cap but the
    /// shared one.
    pub max_rate: Option<u64>,
    /// Bytes it uploads per UTC day at most; `None` for no budget.
    pub daily_budget: Option<u64>,
    /// Bytes it uploaded since midnight UTC.
    pub budget_used: u64,
    #[ts(as = "Option<String>")]
    pub last_login_at: Option<jiff::Timestamp>,
    pub last_login_ip: Option<String>,
    pub version: i64,
}

/// `PATCH /api/files/services/{id}`: a pipeline's settings, all of them, at the version they were
/// read at. Only the owner gives more than the pipeline had; any manager of file access takes away.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ServiceChange {
    pub enabled: bool,
    pub groups: Vec<i64>,
    pub networks: Vec<String>,
    /// When its key stops working, 365 days from now at most; `None` leaves the key as it is.
    #[serde(default)]
    #[ts(optional, as = "Option<String>")]
    pub expires_at: Option<jiff::Timestamp>,
    #[serde(default)]
    pub max_rate: Option<u64>,
    #[serde(default)]
    pub daily_budget: Option<u64>,
    pub version: i64,
}

/// `POST /api/files/services/{id}/key`: a new key pair for a pipeline, its old keys revoked.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RotateKeyRequest {
    /// The new key's life in days: 90 by default, 365 at most.
    #[serde(default)]
    #[ts(optional)]
    pub expires_in_days: Option<u32>,
}

/// What a live SFTP session moved so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Transfer {
    pub files: u64,
    pub bytes: u64,
}

/// `GET /api/files/sessions`: an SFTP session logged in now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileSession {
    pub id: u64,
    /// The username, or `+name` for a pipeline.
    pub login: String,
    pub pipeline: bool,
    pub ip: String,
    /// The servers whose folders it reaches, by id.
    pub servers: Vec<String>,
    #[ts(as = "String")]
    pub opened_at: jiff::Timestamp,
    /// Files opened for reading, and the bytes read from them.
    pub read: Transfer,
    /// Uploads committed, and the bytes written.
    pub written: Transfer,
}

/// `GET /api/files/settings`, and the answer to a change: what every SFTP session shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileSettings {
    /// Bytes per second all uploads share; `None` for no cap.
    pub max_rate: Option<u64>,
    /// The free space an upload leaves on the server folder's volume, in bytes: a write that
    /// would go below it fails.
    pub disk_floor: u64,
    /// Connections that have not logged in yet, at once; one more is closed as it comes.
    pub max_pending: u32,
    /// The same, from one network: an IPv4 address, an IPv6 /64.
    pub max_pending_per_network: u32,
    pub version: i64,
}

impl FileSettings {
    pub const MAX_PENDING: u32 = 1024;
}

impl Default for FileSettings {
    fn default() -> Self {
        Self {
            max_rate: Some(50_000_000),
            disk_floor: 2 * 1024 * 1024 * 1024,
            max_pending: 64,
            max_pending_per_network: 8,
            version: 1,
        }
    }
}

/// `PUT /api/files/settings`, at the version they were read at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FileSettingsChange {
    pub max_rate: Option<u64>,
    pub disk_floor: u64,
    pub max_pending: u32,
    pub max_pending_per_network: u32,
    pub version: i64,
}

/// Whether every address `after` allows, `before` allowed too: an empty list allows any.
pub fn networks_narrow(before: &[String], after: &[String]) -> bool {
    if before.is_empty() {
        return true;
    }
    !after.is_empty()
        && after.iter().all(|block| {
            let (address, length) = block
                .split_once('/')
                .map_or((block.as_str(), None), |(address, length)| {
                    (address, length.parse::<u32>().ok())
                });
            let Ok(ip) = address.parse::<IpAddr>() else {
                return false;
            };
            let length = length.unwrap_or(if ip.is_ipv4() { 32 } else { 128 });
            before.iter().any(|outer| {
                let outer_length = outer
                    .split_once('/')
                    .and_then(|(_, length)| length.parse::<u32>().ok())
                    .unwrap_or(if ip.is_ipv4() { 32 } else { 128 });
                outer_length <= length && network_allows(std::slice::from_ref(outer), ip)
            })
        })
}

/// Whether a cap goes no higher: `None` is none.
pub fn cap_narrows(before: Option<u64>, after: Option<u64>) -> bool {
    match (before, after) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(before), Some(after)) => after <= before,
    }
}

/// An account and the groups it holds, for the People view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UserAccess {
    pub user_id: i64,
    pub username: String,
    pub is_owner: bool,
    pub groups: Vec<i64>,
    pub keys: usize,
    #[ts(as = "Option<String>")]
    pub last_login_at: Option<jiff::Timestamp>,
}

/// Every account and every pipeline, as a manager of file access sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileAccesses {
    pub users: Vec<UserAccess>,
    pub services: Vec<ServiceAccess>,
}

/// A pipeline to create. Its key pair is made by Observer and its private key shown once.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CreateServiceRequest {
    pub name: String,
    pub groups: Vec<i64>,
    #[serde(default)]
    pub networks: Vec<String>,
    /// The key's life in days: 90 by default, 365 at most.
    #[serde(default)]
    #[ts(optional)]
    pub expires_in_days: Option<u32>,
}

/// A new pipeline, with the only copy of its private key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedServiceAccess {
    pub access: ServiceAccess,
    /// The login to give the pipeline: `+name`.
    pub login: String,
    /// In OpenSSH's format; never stored, never shown again.
    pub private_key: String,
}

/// A public key an access logs in with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccessKey {
    pub id: i64,
    pub algorithm: String,
    /// `SHA256:` and the digest, as OpenSSH prints it.
    pub fingerprint: String,
    pub comment: String,
    #[ts(as = "String")]
    pub created_at: jiff::Timestamp,
    #[ts(as = "Option<String>")]
    pub expires_at: Option<jiff::Timestamp>,
    #[ts(as = "Option<String>")]
    pub last_used_at: Option<jiff::Timestamp>,
    pub last_used_ip: Option<String>,
}

/// What the signed-in account reaches over SFTP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MyFileAccess {
    /// The name to log in with: the username.
    pub login: String,
    pub keys: Vec<AccessKey>,
    pub groups: Vec<FileGroup>,
    /// The folders at the root of a login whose groups are on several servers, one per server,
    /// named by its id; empty when they are on one, whose folder is the root.
    pub folders: Vec<String>,
    /// Whether SFTP runs: while it does not, keys are only removed.
    pub running: bool,
}

/// A public key to register: one line of an OpenSSH `.pub` file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AddKeyRequest {
    pub public_key: String,
}

/// A group of rules, as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileGroup {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub rules: Vec<Rule>,
    pub reach: Reach,
    pub version: i64,
}

/// A group to create, or to save at the version it was read at.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FileGroupRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub rules: Vec<Rule>,
    /// Required to save an existing group.
    #[serde(default)]
    #[ts(optional)]
    pub version: Option<i64>,
}

/// The groups an account is to hold, all of them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UserGroupsRequest {
    pub groups: Vec<i64>,
    /// The groups the account held when the dialog read them: a save over someone else's change
    /// is refused (`conflict`) rather than undoing it.
    #[serde(default)]
    #[ts(optional)]
    pub previous: Option<Vec<i64>>,
}

/// Whether a change gives an access more than it had, or only takes some away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessChange {
    Give,
    TakeAway,
}

/// The account whose access is edited; `None` for a pipeline's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessHolder {
    pub user_id: i64,
    pub is_owner: bool,
    pub permissions: Permissions,
}

/// Whether `editor` may make `change` to the access of `holder`. The owner edits any access,
/// their own included. Anyone else never edits their own (`SelfEdit`), never the owner's
/// (`OwnerProtected`), and gives access only to an account holding no panel permission they lack
/// (`Hierarchy`); taking access away skips that last rule. A pipeline's access belongs to no
/// account: any manager may take from it, and only the owner gives to it.
pub fn may_manage(
    editor: &Account,
    holder: Option<&AccessHolder>,
    change: AccessChange,
) -> Result<(), ErrorCode> {
    if editor.is_owner {
        return Ok(());
    }
    let Some(holder) = holder else {
        return match change {
            AccessChange::Give => Err(ErrorCode::OwnerOnly),
            AccessChange::TakeAway => Ok(()),
        };
    };
    if holder.user_id == editor.id {
        return Err(ErrorCode::SelfEdit);
    }
    if holder.is_owner {
        return Err(ErrorCode::OwnerProtected);
    }
    if change == AccessChange::Give && !editor.permissions.contains(holder.permissions) {
        return Err(ErrorCode::Hierarchy);
    }
    Ok(())
}

/// Whether removing `removed` from an access that keeps `kept` lifts a denial: the removed group
/// denies a right that a kept group allows. Rights are compared, folders and names are not, so the
/// answer errs toward asking the owner.
pub fn lifts_denial(removed: &[Rule], kept: &[&[Rule]]) -> bool {
    let denied = removed
        .iter()
        .filter(|rule| rule.effect == Effect::Deny)
        .fold(Rights::NONE, |rights, rule| rights.union(rule.rights.denied()));
    kept.iter()
        .flat_map(|rules| rules.iter())
        .any(|rule| rule.effect == Effect::Allow && rule.rights.iter().any(|right| denied.contains(right)))
}

#[cfg(test)]
mod tests;
