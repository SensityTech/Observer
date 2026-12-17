//! Observer's build archive as the panel sees it: the builds kept so that they stay installable
//! once Cfx.re stops offering them, the one download or import under way, and the owner's
//! settings. The archive is Observer's, shared by every server.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::artifacts::{DiskSpace, DownloadProgress, InstallFailure, JobStep, PolicyDay};
use crate::edition::ServerProgram;

/// The largest disk budget, in GiB.
pub const MAX_BUDGET_GIB: u32 = 10_000;
/// The download rates the owner may choose, in MiB a second.
pub const RATES_MIB: std::ops::RangeInclusive<u32> = 1..=1000;
/// The longest folder path the owner may name.
pub const MAX_FOLDER: usize = 400;

/// Which builds the archive downloads. Whatever the mode, it keeps what it holds until the budget
/// or the owner removes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeepMode {
    /// Nothing is downloaded.
    Off,
    /// The builds Cfx.re marks recommended or latest, and every build installed here.
    #[default]
    Current,
    /// Every build Cfx.re offers for the host's platform.
    Every,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveSettings {
    pub mode: KeepMode,
    /// A folder of the owner's, outside Observer's own; none for `build-archive` under the data
    /// folder. Taken when Observer starts.
    pub folder: Option<String>,
    /// The most the kept builds may take, in GiB; 0 for no limit.
    pub budget_gib: u32,
    /// The most a download takes of the host's line, in MiB a second.
    pub rate_mib: u32,
}

impl Default for ArchiveSettings {
    fn default() -> Self {
        Self {
            mode: KeepMode::Current,
            folder: None,
            budget_gib: 20,
            rate_mib: 5,
        }
    }
}

/// `PUT /api/build-archive/settings`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveSettingsChange {
    pub settings: ArchiveSettings,
    /// The version the change was made on; none before the first save.
    pub version: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArchiveSettingsField {
    Folder,
    BudgetGib,
    RateMib,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArchiveSettingsProblem {
    TooLong,
    OutOfRange,
    NotAbsolute,
    /// Inside Observer's own folders, the artifacts folder or a server's folder, or holding one of
    /// them.
    OwnFolder,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveSettingsIssue {
    pub field: ArchiveSettingsField,
    pub problem: ArchiveSettingsProblem,
}

/// What a kept build holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeptKind {
    Zip,
    SevenZip,
    TarXz,
    /// A copy of a build folder.
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeptSource {
    /// Downloaded from Cfx.re.
    Cfx,
    /// The owner's archive or folder.
    Import,
    /// A copy of a build installed here.
    Installed,
}

/// Why the archive will not remove a kept build on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArchiveProtection {
    /// A server runs it, or will at its next start or scheduled restart.
    InUse,
    /// A server's last healthy build.
    LastHealthy,
    Pinned,
    /// Cfx.re no longer offers it: this copy is the last one.
    NoLongerOffered,
    /// A build is being installed from it.
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchivedBuild {
    pub program: ServerProgram,
    pub build: u32,
    pub kind: KeptKind,
    pub source: KeptSource,
    pub bytes: u64,
    #[ts(as = "String")]
    pub kept_at: Timestamp,
    /// The SHA-256 of the archive; none for a folder's copy.
    pub sha256: Option<String>,
    pub pinned: bool,
    /// Cfx.re offered it at the archive's last look; a build it no longer offers can only be
    /// installed from here.
    pub offered: bool,
    /// The support policy's last dates for it, kept once Cfx.re no longer names it.
    pub end_of_support: Option<PolicyDay>,
    pub end_of_life: Option<PolicyDay>,
    pub protected: Vec<ArchiveProtection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArchiveJobKind {
    /// From Cfx.re, by the archive itself.
    Download,
    /// The owner's archive or folder.
    Import,
    /// A copy of a build installed here that Cfx.re no longer offers.
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveJob {
    pub kind: ArchiveJobKind,
    pub program: ServerProgram,
    pub build: u32,
    pub step: JobStep,
    #[ts(as = "String")]
    pub started_at: Timestamp,
    pub download: Option<DownloadProgress>,
    /// The builds still to download after this one.
    pub queued: u32,
}

/// The end of the last job, kept until the next one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveOutcome {
    pub kind: ArchiveJobKind,
    pub program: ServerProgram,
    pub build: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    /// None when the build was kept.
    pub failure: Option<InstallFailure>,
}

/// What the last look at Cfx.re's catalog found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveCheck {
    #[ts(as = "String")]
    pub at: Timestamp,
    /// No listing could be read: what Cfx.re offers is as the look before found it.
    pub failed: bool,
    /// Builds the mode wants that the budget leaves out.
    pub over_budget: u32,
}

/// `GET /api/build-archive`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveStatus {
    pub settings: ArchiveSettings,
    pub version: Option<i64>,
    /// Where the builds are kept, for the owner; none for anyone else.
    pub folder: Option<String>,
    /// The settings name another folder than the one in use, which Observer takes when it starts.
    pub folder_pending: bool,
    /// Newest first, program by program.
    pub builds: Vec<ArchivedBuild>,
    pub bytes: u64,
    pub disk: Option<DiskSpace>,
    pub job: Option<ArchiveJob>,
    pub last: Option<ArchiveOutcome>,
    pub check: Option<ArchiveCheck>,
}

/// `POST /api/build-archive/import`: an archive or a folder of the owner's, as build `build` of
/// `program`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveImport {
    pub program: ServerProgram,
    pub build: u32,
    pub path: String,
}

/// `PUT /api/build-archive/{program}/{build}`: the pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchivePin {
    pub pinned: bool,
}

/// `POST /api/build-archive/{program}/{build}/remove`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveRemoval {
    /// The owner knows Cfx.re no longer offers it and that this copy is the last one.
    #[serde(default)]
    pub last_copy: bool,
}

/// The issues of a settings change, empty when it can be saved. `own` says whether a folder lies
/// inside or holds one of Observer's own folders; the caller resolves the paths.
pub fn settings_issues(settings: &ArchiveSettings, own: impl Fn(&str) -> bool) -> Vec<ArchiveSettingsIssue> {
    let mut issues = Vec::new();
    let mut issue = |field, problem| issues.push(ArchiveSettingsIssue { field, problem });
    if settings.budget_gib > MAX_BUDGET_GIB {
        issue(
            ArchiveSettingsField::BudgetGib,
            ArchiveSettingsProblem::OutOfRange,
        );
    }
    if !RATES_MIB.contains(&settings.rate_mib) {
        issue(ArchiveSettingsField::RateMib, ArchiveSettingsProblem::OutOfRange);
    }
    if let Some(folder) = &settings.folder {
        if folder.len() > MAX_FOLDER {
            issue(ArchiveSettingsField::Folder, ArchiveSettingsProblem::TooLong);
        } else if folder.trim() != folder || folder.is_empty() || folder.chars().any(char::is_control) {
            issue(ArchiveSettingsField::Folder, ArchiveSettingsProblem::Invalid);
        } else if !absolute(folder) {
            issue(ArchiveSettingsField::Folder, ArchiveSettingsProblem::NotAbsolute);
        } else if own(folder) {
            issue(ArchiveSettingsField::Folder, ArchiveSettingsProblem::OwnFolder);
        }
    }
    issues
}

/// A full path on either system: `/srv/archive`, `D:\archive` or a share, `\\host\share`.
fn absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || path.starts_with(r"\\")
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issues(settings: &ArchiveSettings) -> Vec<(ArchiveSettingsField, ArchiveSettingsProblem)> {
        settings_issues(settings, |folder| folder.starts_with("C:\\Observer"))
            .into_iter()
            .map(|issue| (issue.field, issue.problem))
            .collect()
    }

    fn named(folder: &str) -> ArchiveSettings {
        ArchiveSettings {
            folder: Some(folder.to_owned()),
            ..ArchiveSettings::default()
        }
    }

    #[test]
    fn the_default_settings_keep_the_current_builds_under_a_budget() {
        let settings = ArchiveSettings::default();

        assert_eq!(settings.mode, KeepMode::Current);
        assert_eq!(settings.folder, None);
        assert_eq!(issues(&settings), []);
    }

    #[test]
    fn a_budget_or_a_rate_out_of_bounds_is_named() {
        let settings = ArchiveSettings {
            budget_gib: MAX_BUDGET_GIB + 1,
            rate_mib: 0,
            ..ArchiveSettings::default()
        };

        assert_eq!(
            issues(&settings),
            [
                (
                    ArchiveSettingsField::BudgetGib,
                    ArchiveSettingsProblem::OutOfRange
                ),
                (ArchiveSettingsField::RateMib, ArchiveSettingsProblem::OutOfRange)
            ]
        );
    }

    #[test]
    fn a_folder_must_be_a_full_path_outside_observer_s_own() {
        let folder = |problem| [(ArchiveSettingsField::Folder, problem)];

        assert_eq!(
            issues(&named("archive")),
            folder(ArchiveSettingsProblem::NotAbsolute)
        );
        assert_eq!(
            issues(&named(" D:\\archive")),
            folder(ArchiveSettingsProblem::Invalid)
        );
        assert_eq!(
            issues(&named("C:\\Observer\\data\\elsewhere")),
            folder(ArchiveSettingsProblem::OwnFolder)
        );
        assert_eq!(
            issues(&named(&format!("D:\\{}", "a".repeat(MAX_FOLDER)))),
            folder(ArchiveSettingsProblem::TooLong)
        );
        for fine in ["D:\\FXServer builds", "/srv/archive", "\\\\nas\\builds"] {
            assert_eq!(issues(&named(fine)), [], "{fine}");
        }
    }
}
