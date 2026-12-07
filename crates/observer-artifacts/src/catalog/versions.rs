//! Cfx.re's versions document on txApi, which txAdmin reads since 8.1.3: for each edition, platform
//! and channel, a build, its archive and, for cfx-server, the archive's SHA-256. Each entry is read
//! on its own, so one Observer cannot read leaves the others listed. Observer only reads this
//! document: txApi also takes txAdmin's telemetry, and Observer sends it nothing.

use serde::Deserialize;
use serde_json::{Map, Value};

use observer_domain::edition::ServerProgram;

use super::Source;
use crate::Platform;
use crate::archive::{ArchiveLocation, CdnArchive, Located, program_build_number};
use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Versions {
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub channel: Channel,
    pub located: Located,
    /// In lower-case hexadecimal.
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channel {
    Recommended,
    /// cfx-server's one channel, `main`, is its latest.
    Latest,
}

/// What the document names for one program on one platform.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Channels<'a> {
    pub recommended: Option<&'a Entry>,
    pub latest: Option<&'a Entry>,
}

#[derive(Deserialize)]
struct Document {
    fxserver: Map<String, Value>,
}

#[derive(Deserialize)]
struct Fields {
    build: u64,
    download: String,
    sha256: Option<String>,
}

pub(crate) fn parse(json: &str) -> Result<Versions, Error> {
    let document: Document = serde_json::from_str(json).map_err(|error| Error::FormatChanged {
        origin: Source::TxApi,
        reason: format!("its answer does not parse: {error}"),
    })?;
    let mut entries = Vec::new();
    for (key, value) in document.fxserver {
        let Some((program, platform, channel)) = key_of(&key) else {
            continue;
        };
        match entry(program, platform, channel, value) {
            Ok(entry) => entries.push(entry),
            Err(reason) => tracing::warn!(key = ?key, reason, "an entry of the versions document is skipped"),
        }
    }
    if entries.is_empty() {
        return Err(Error::FormatChanged {
            origin: Source::TxApi,
            reason: "it has no entry Observer reads".to_owned(),
        });
    }
    Ok(Versions { entries })
}

impl Versions {
    /// The newest build of each channel, when the document names several.
    pub fn channels(&self, program: ServerProgram, platform: Platform) -> Channels<'_> {
        let newest = |channel: Channel| {
            self.entries
                .iter()
                .filter(|entry| {
                    entry.channel == channel
                        && entry.located.platform() == platform
                        && program_of(&entry.located) == program
                })
                .max_by_key(|entry| entry.located.build())
        };
        Channels {
            recommended: newest(Channel::Recommended),
            latest: newest(Channel::Latest),
        }
    }
}

impl Channels<'_> {
    pub fn is_empty(&self) -> bool {
        self.recommended.is_none() && self.latest.is_none()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.recommended.into_iter().chain(self.latest)
    }
}

fn program_of(located: &Located) -> ServerProgram {
    match located {
        Located::Runtime(_) => ServerProgram::FxServer,
        Located::Cdn(archive) => archive.program,
    }
}

/// `<edition>:<platform>:<channel>`; a key in any other shape, or naming something Observer does
/// not install, is left out.
fn key_of(key: &str) -> Option<(ServerProgram, Platform, Channel)> {
    let mut parts = key.split(':');
    let (Some(edition), Some(platform), Some(channel), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let program = match edition {
        "legacy" => ServerProgram::FxServer,
        "enhanced" => ServerProgram::CfxServer,
        _ => return None,
    };
    let channel = match (program, channel) {
        (ServerProgram::FxServer, "recommended") => Channel::Recommended,
        (ServerProgram::FxServer, "latest") | (ServerProgram::CfxServer, "main") => Channel::Latest,
        _ => return None,
    };
    Some((program, platform.parse().ok()?, channel))
}

fn entry(
    program: ServerProgram,
    platform: Platform,
    channel: Channel,
    value: Value,
) -> Result<Entry, String> {
    let fields: Fields = serde_json::from_value(value).map_err(|error| error.to_string())?;
    let build = u32::try_from(fields.build)
        .ok()
        .and_then(|build| program_build_number(program, &build.to_string()))
        .ok_or_else(|| format!("{} is not a build", fields.build))?;
    let located = match ArchiveLocation::parse(&fields.download) {
        Some(location) if program == ServerProgram::FxServer && location.build == build => {
            Some(Located::Runtime(location))
        }
        Some(_) => None,
        None => CdnArchive::parse(&fields.download, build, program).map(Located::Cdn),
    }
    .filter(|located| located.platform() == platform)
    .ok_or_else(|| format!("{:?} is not a {platform} archive Observer knows", fields.download))?;
    let sha256 = fields
        .sha256
        .map(|sha256| {
            if sha256.len() == 64 && sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                Ok(sha256.to_ascii_lowercase())
            } else {
                Err(format!("{sha256:?} is not a SHA-256"))
            }
        })
        .transpose()?;
    Ok(Entry {
        channel,
        located,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENT: &str = include_str!("../../tests/fixtures/txapi-versions.json");

    fn build_of(entry: Option<&Entry>) -> Option<u32> {
        entry.map(|entry| entry.located.build())
    }

    #[test]
    fn the_document_of_december_2026_names_recommended_and_latest_for_each_edition_and_platform() {
        let versions = parse(DOCUMENT).unwrap();

        for platform in [Platform::Windows, Platform::Linux] {
            let legacy = versions.channels(ServerProgram::FxServer, platform);
            assert_eq!(build_of(legacy.recommended), Some(38435), "{platform}");
            assert_eq!(build_of(legacy.latest), Some(38784), "{platform}");
            assert_eq!(legacy.latest.unwrap().sha256, None);
            assert_eq!(legacy.latest.unwrap().located.platform(), platform);
            let enhanced = versions.channels(ServerProgram::CfxServer, platform);
            assert_eq!(enhanced.recommended, None);
            assert_eq!(build_of(enhanced.latest), Some(182));
        }
        let windows = versions.channels(ServerProgram::CfxServer, Platform::Windows);
        let latest = windows.latest.unwrap();
        assert_eq!(
            latest.located.url().as_str(),
            "https://cfx-downloads.akamaized.net/prod/01a241fc-e1f1-7c70-9946-dd8a5dd97ba9/cfx-server_win_x64.zip"
        );
        assert_eq!(
            latest.sha256.as_deref(),
            Some("73f3c40ed712a2277e911fecd242c5ad72f370a854e3d4016f31d9cd0608b9dd")
        );
        assert_eq!(
            versions
                .channels(ServerProgram::FxServer, Platform::Windows)
                .recommended
                .unwrap()
                .located
                .url()
                .as_str(),
            "https://cfx-downloads.akamaized.net/prod/01a23105-88ad-70d8-a919-589b2ad13380/server.zip"
        );
    }

    #[test]
    fn a_bad_entry_hides_no_other() {
        let broken = DOCUMENT
            .replacen("\"build\":38784", "\"build\":\"38784\"", 1)
            .replace(
                "73f3c40ed712a2277e911fecd242c5ad72f370a854e3d4016f31d9cd0608b9dd",
                "not a checksum",
            );

        let versions = parse(&broken).unwrap();

        let linux = versions.channels(ServerProgram::FxServer, Platform::Linux);
        assert_eq!(linux.latest, None);
        assert_eq!(build_of(linux.recommended), Some(38435));
        let windows = versions.channels(ServerProgram::FxServer, Platform::Windows);
        assert_eq!(build_of(windows.latest), Some(38784));
        assert_eq!(
            versions
                .channels(ServerProgram::CfxServer, Platform::Windows)
                .latest,
            None
        );
        assert_eq!(
            build_of(
                versions
                    .channels(ServerProgram::CfxServer, Platform::Linux)
                    .latest
            ),
            Some(182)
        );
    }

    #[test]
    fn unknown_keys_and_fields_are_ignored() {
        let document = r#"{
            "fxserver": {
                "legacy:windows:latest": {"build": 38784, "download": "https://cfx-downloads.akamaized.net/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.zip", "sha256": null, "channelNotes": "x"},
                "legacy:windows:beta": {"build": 39000, "download": "https://cfx-downloads.akamaized.net/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.zip"},
                "redm:windows:latest": {"build": 1},
                "legacy:macos:latest": {"build": 38784},
                "legacy:windows:latest:extra": {"build": 38784},
                "plain": 3
            },
            "txadmin": {"8.1.3": {"critical": false}},
            "somethingNew": []
        }"#;

        let versions = parse(document).unwrap();

        let windows = versions.channels(ServerProgram::FxServer, Platform::Windows);
        assert_eq!(build_of(windows.latest), Some(38784));
        assert_eq!(windows.recommended, None);
        assert!(
            versions
                .channels(ServerProgram::FxServer, Platform::Linux)
                .is_empty()
        );
    }

    #[test]
    fn a_link_outside_the_cfx_hosts_or_to_the_other_platform_is_refused() {
        for download in [
            "https://cfx-downloads.akamaized.net.example.com/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.zip",
            "http://cfx-downloads.akamaized.net/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.zip",
            "https://example.com/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.zip",
            "https://cfx-downloads.akamaized.net/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/fx.tar.xz",
            "https://cfx-downloads.akamaized.net/prod/01a2500a-7a78-7005-aeee-5275cba3a8fd/server.7z",
            "https://runtime.fivem.net/artifacts/fivem/build_server_windows/master/37872-0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607/server.zip",
        ] {
            let document = format!(
                r#"{{"fxserver": {{"legacy:windows:latest": {{"build": 38784, "download": "{download}"}}}}}}"#
            );

            let error = parse(&document).unwrap_err();

            assert!(
                matches!(
                    error,
                    Error::FormatChanged {
                        origin: Source::TxApi,
                        ..
                    }
                ),
                "{download}: {error}"
            );
        }
    }

    #[test]
    fn a_runtime_folder_of_the_same_build_is_read_with_its_commit() {
        let document = r#"{"fxserver": {"legacy:linux:recommended": {"build": 37872, "download": "https://runtime.fivem.net/artifacts/fivem/build_proot_linux/master/37872-0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607/fx.tar.xz"}}}"#;

        let versions = parse(document).unwrap();

        let recommended = versions
            .channels(ServerProgram::FxServer, Platform::Linux)
            .recommended
            .unwrap();
        assert_eq!(
            recommended.located.commit().unwrap().to_string(),
            "0cfcdb5ead57a4a26fcb6ebad98adbcd0273e607"
        );
    }

    #[test]
    fn an_answer_in_another_shape_is_a_format_change() {
        for answer in [
            "null",
            "{}",
            r#"{"fxserver": []}"#,
            "<html>",
            r#"{"fxserver": {}}"#,
        ] {
            let error = parse(answer).unwrap_err();

            assert!(
                error
                    .to_string()
                    .starts_with("Cfx.re's versions document changed format"),
                "{answer}: {error}"
            );
        }
    }
}
