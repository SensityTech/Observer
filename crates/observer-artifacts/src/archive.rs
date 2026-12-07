use std::fmt;
use std::str::FromStr;

use observer_domain::edition::ServerProgram;
use reqwest::Url;
use serde::{Deserialize, Serialize};

const RUNTIME: &str = "https://runtime.fivem.net/artifacts/fivem/";
/// Cfx.re's CDN, which the docs page and the changelogs API link instead of runtime.fivem.net since
/// the end of 2026. The second is where the docs page linked cfx-server's archives before.
pub(crate) const CDN_HOSTS: &[&str] = &["cfx-downloads.akamaized.net", "downloads.cfx-services.net"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    pub const fn host() -> Self {
        if cfg!(windows) { Self::Windows } else { Self::Linux }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    pub const fn archive(self) -> ArchiveKind {
        match self {
            Self::Windows => ArchiveKind::Zip,
            Self::Linux => ArchiveKind::TarXz,
        }
    }

    pub(crate) const fn other(self) -> Self {
        match self {
            Self::Windows => Self::Linux,
            Self::Linux => Self::Windows,
        }
    }

    /// The folder runtime.fivem.net keeps this platform's builds in. `proot` is historical: the
    /// Linux builds no longer use it.
    pub(crate) const fn runtime_folder(self) -> &'static str {
        match self {
            Self::Windows => "build_server_windows",
            Self::Linux => "build_proot_linux",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Platform {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "windows" => Ok(Self::Windows),
            "linux" => Ok(Self::Linux),
            _ => Err(format!("{text:?} is not a platform; use windows or linux")),
        }
    }
}

/// The archive of a build. Observer downloads a platform's own to install; FXServer's Windows
/// builds also come as `server.7z`, which Cfx.re publishes alone for most of them since the end of
/// 2026 and which Observer installs only from its build archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArchiveKind {
    Zip,
    TarXz,
    SevenZip,
}

impl ArchiveKind {
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Zip => "server.zip",
            Self::TarXz => "fx.tar.xz",
            Self::SevenZip => "server.7z",
        }
    }
}

/// A branch of runtime.fivem.net, such as `master` or `feature/network-improvements-clean`. The name
/// goes into URL paths, so each `/`-separated segment is 1 to 40 of `a-z`, `0-9`, `_` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Branch(String);

impl Branch {
    const MASTER: &str = "master";

    pub fn master() -> Self {
        Self(Self::MASTER.to_owned())
    }

    pub fn is_master(&self) -> bool {
        self.0 == Self::MASTER
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Branch {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let valid_segment = |segment: &str| {
            (1..=40).contains(&segment.len())
                && segment
                    .bytes()
                    .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
        };
        let segments = text.split('/').count();
        if (1..=4).contains(&segments) && text.split('/').all(valid_segment) {
            Ok(Self(text.to_owned()))
        } else {
            Err(format!(
                "{text:?} is not a branch name: up to 4 segments joined by `/`, each 1 to 40 of a-z, 0-9, `_` and `-`"
            ))
        }
    }
}

impl TryFrom<String> for Branch {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Branch> for String {
    fn from(branch: Branch) -> Self {
        branch.0
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The citizenfx/fivem commit a build was made from. It names the build's folder on
/// runtime.fivem.net; it says nothing about the archive's content.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommitSha([u8; 20]);

impl FromStr for CommitSha {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || format!("{text:?} is not a 40-character commit sha");
        let (pairs, rest) = text.as_bytes().as_chunks::<2>();
        if pairs.len() != 20 || !rest.is_empty() {
            return Err(invalid());
        }
        // Only what `Display` writes back: `from_str_radix` would also take a sign or upper case.
        let nibble = |digit: u8| match digit {
            b'0'..=b'9' => Some(digit - b'0'),
            b'a'..=b'f' => Some(digit - b'a' + 10),
            _ => None,
        };
        let mut bytes = [0; 20];
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (nibble(*high).ok_or_else(invalid)? << 4) | nibble(*low).ok_or_else(invalid)?;
        }
        Ok(Self(bytes))
    }
}

impl TryFrom<String> for CommitSha {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<CommitSha> for String {
    fn from(sha: CommitSha) -> Self {
        sha.to_string()
    }
}

impl fmt::Display for CommitSha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for CommitSha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CommitSha({self})")
    }
}

/// A build's folder on runtime.fivem.net: `<platform folder>/<branch>/<build>-<commit>/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArchiveLocation {
    pub platform: Platform,
    pub branch: Branch,
    pub build: u32,
    pub commit: CommitSha,
}

impl ArchiveLocation {
    /// Reads a link to any archive of a build, `server.7z` included, as the docs page gives them.
    pub fn parse(url: &str) -> Option<Self> {
        let path = url.strip_prefix(RUNTIME)?;
        let segments: Vec<&str> = path.split('/').collect();
        let [folder, branch @ .., folder_name, file] = segments.as_slice() else {
            return None;
        };
        let platform = [Platform::Windows, Platform::Linux]
            .into_iter()
            .find(|platform| platform.runtime_folder() == *folder)?;
        let known_file = match platform {
            Platform::Windows => matches!(*file, "server.zip" | "server.7z"),
            Platform::Linux => *file == "fx.tar.xz",
        };
        if !known_file {
            return None;
        }
        let (build, commit) = folder_name.split_once('-')?;
        Some(Self {
            platform,
            branch: branch.join("/").parse().ok()?,
            build: build_number(build)?,
            commit: commit.parse().ok()?,
        })
    }

    /// The archive Observer downloads from this folder.
    pub fn url(&self) -> Url {
        let text = format!(
            "{RUNTIME}{}/{}/{}-{}/{}",
            self.platform.runtime_folder(),
            self.branch,
            self.build,
            self.commit,
            self.platform.archive().file_name(),
        );
        Url::parse(&text).expect("a runtime.fivem.net URL made of validated parts parses")
    }

    pub fn on(&self, platform: Platform) -> Self {
        Self {
            platform,
            ..self.clone()
        }
    }
}

/// One archive on Cfx.re's CDN, `https://<host>/prod/<id>/<file>`. The id names that file alone
/// and says nothing of the build: the page or the API that links it gives the build beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CdnArchive {
    pub program: ServerProgram,
    pub platform: Platform,
    pub build: u32,
    pub url: Url,
    pub kind: ArchiveKind,
}

impl CdnArchive {
    /// A link to an archive of `program` that Observer can install: `server.7z`, which the docs
    /// page links for FXServer on Windows, is not one.
    pub fn parse(url: &str, build: u32, program: ServerProgram) -> Option<Self> {
        let parsed = Url::parse(url).ok()?;
        let plain = parsed.scheme() == "https"
            && parsed.port().is_none()
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_none()
            && parsed.fragment().is_none();
        if !plain || !CDN_HOSTS.contains(&parsed.host_str()?) {
            return None;
        }
        let segments: Vec<&str> = parsed.path_segments()?.collect();
        let ["prod", id, file] = segments.as_slice() else {
            return None;
        };
        if !cdn_id(id) {
            return None;
        }
        let (platform, kind) = cdn_file(program, file)?;
        Some(Self {
            program,
            platform,
            build,
            url: parsed,
            kind,
        })
    }
}

/// A UUID in lower case, as every link of the CDN has had.
fn cdn_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(at, byte)| {
            if matches!(at, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
}

/// The archives Observer installs from the CDN. cfx-server's names are those its download page
/// links, which Cfx.re's "What's Changed in FiveM for GTAV Enhanced" spells
/// `cfx-server-linux_x64` for Linux.
fn cdn_file(program: ServerProgram, file: &str) -> Option<(Platform, ArchiveKind)> {
    match (program, file) {
        (ServerProgram::FxServer, "server.zip") | (ServerProgram::CfxServer, "cfx-server_win_x64.zip") => {
            Some((Platform::Windows, ArchiveKind::Zip))
        }
        (ServerProgram::FxServer, "fx.tar.xz")
        | (ServerProgram::CfxServer, "cfx-server_linux_x64.tar.xz") => {
            Some((Platform::Linux, ArchiveKind::TarXz))
        }
        _ => None,
    }
}

/// Where a build's archive can be downloaded: a build folder on runtime.fivem.net, which names its
/// commit and branch, or a file on the CDN, which names neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Located {
    Runtime(ArchiveLocation),
    Cdn(CdnArchive),
}

impl Located {
    pub fn build(&self) -> u32 {
        match self {
            Self::Runtime(location) => location.build,
            Self::Cdn(archive) => archive.build,
        }
    }

    pub fn platform(&self) -> Platform {
        match self {
            Self::Runtime(location) => location.platform,
            Self::Cdn(archive) => archive.platform,
        }
    }

    pub fn url(&self) -> Url {
        match self {
            Self::Runtime(location) => location.url(),
            Self::Cdn(archive) => archive.url.clone(),
        }
    }

    pub fn kind(&self) -> ArchiveKind {
        match self {
            Self::Runtime(location) => location.platform.archive(),
            Self::Cdn(archive) => archive.kind,
        }
    }

    pub fn commit(&self) -> Option<CommitSha> {
        match self {
            Self::Runtime(location) => Some(location.commit),
            Self::Cdn(_) => None,
        }
    }

    pub fn branch(&self) -> Option<&Branch> {
        match self {
            Self::Runtime(location) => Some(&location.branch),
            Self::Cdn(_) => None,
        }
    }
}

/// Build numbers have 4 to 7 digits on every source Cfx.re publishes for FXServer.
pub(crate) fn build_number(text: &str) -> Option<u32> {
    if (4..=7).contains(&text.len()) && text.bytes().all(|digit| digit.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// A build number of `program`. cfx-server counts from its own start: build 182 on 2026-12-06.
pub(crate) fn program_build_number(program: ServerProgram, text: &str) -> Option<u32> {
    match program {
        ServerProgram::FxServer => build_number(text),
        ServerProgram::CfxServer => (1..=7)
            .contains(&text.len())
            .then_some(text)
            .filter(|text| !text.starts_with('0') && text.bytes().all(|digit| digit.is_ascii_digit()))
            .and_then(|text| text.parse().ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607";

    #[test]
    fn a_docs_page_link_to_server_7z_downloads_server_zip() {
        let url = format!("{RUNTIME}build_server_windows/master/37872-{SHA}/server.7z");

        let location = ArchiveLocation::parse(&url).unwrap();

        assert_eq!(location.platform, Platform::Windows);
        assert!(location.branch.is_master());
        assert_eq!(location.build, 37872);
        assert_eq!(location.commit.to_string(), SHA);
        assert_eq!(
            location.url().as_str(),
            format!("{RUNTIME}build_server_windows/master/37872-{SHA}/server.zip")
        );
    }

    #[test]
    fn a_branch_folder_keeps_its_segments() {
        let url =
            format!("{RUNTIME}build_proot_linux/feature/network-improvements-clean/37862-{SHA}/fx.tar.xz");

        let location = ArchiveLocation::parse(&url).unwrap();

        assert_eq!(location.branch.as_str(), "feature/network-improvements-clean");
        assert_eq!(location.url().as_str(), url);
    }

    #[test]
    fn links_elsewhere_or_to_the_wrong_archive_are_not_build_folders() {
        for url in [
            format!("https://downloads.cfx-services.net/prod/37872-{SHA}/server.zip"),
            format!(
                "http://runtime.fivem.net/artifacts/fivem/build_server_windows/master/37872-{SHA}/server.zip"
            ),
            format!("{RUNTIME}build_server_windows/master/37872-{SHA}/fx.tar.xz"),
            format!(
                "{RUNTIME}build_server_windows/master/37872-{}/server.zip",
                SHA.to_uppercase()
            ),
            format!("{RUNTIME}build_server_windows/master/378-{SHA}/server.zip"),
            format!("{RUNTIME}build_server_windows/../37872-{SHA}/server.zip"),
            format!("{RUNTIME}build_server_windows/37872-{SHA}/server.zip"),
        ] {
            assert_eq!(ArchiveLocation::parse(&url), None, "{url}");
        }
    }

    #[test]
    fn a_commit_sha_is_forty_lower_case_hexadecimal_digits() {
        assert_eq!(SHA.parse::<CommitSha>().unwrap().to_string(), SHA);
        let signed = "+0".repeat(20);
        for invalid in [
            signed.as_str(),
            &SHA.to_uppercase(),
            &SHA[..39],
            &format!("{SHA}0"),
            &SHA.replace('c', "g"),
        ] {
            assert!(invalid.parse::<CommitSha>().is_err(), "{invalid}");
        }
        let url = format!("{RUNTIME}build_server_windows/master/37872-{signed}/server.zip");
        assert_eq!(ArchiveLocation::parse(&url), None);
    }

    #[test]
    fn branch_names_only_take_url_safe_segments() {
        for valid in ["master", "feature/network-improvements-clean", "a_b-9"] {
            assert!(valid.parse::<Branch>().is_ok(), "{valid}");
        }
        let long = "a".repeat(41);
        for invalid in [
            "",
            "Feature",
            "a/../b",
            "a//b",
            "a/",
            "a.b",
            "a b",
            "a/b/c/d/e",
            long.as_str(),
        ] {
            assert!(invalid.parse::<Branch>().is_err(), "{invalid}");
        }
    }
}
