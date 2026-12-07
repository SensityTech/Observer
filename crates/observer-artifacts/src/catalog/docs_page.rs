//! The Cfx.re docs download page, a Next.js page whose `__NEXT_DATA__` script carries the build
//! lists: FXServer's recommended build and latest master builds for both platforms, and the one
//! current build of cfx-server, FiveM for GTAV Enhanced's server, for each. None is dated.

use observer_domain::edition::ServerProgram;
use reqwest::Url;
use serde::Deserialize;

use super::Source;
use crate::Platform;
use crate::archive::{ArchiveLocation, CdnArchive, Located, program_build_number};
use crate::error::Error;

/// A build the page lists, and where its archive is when Observer can install it: the page links
/// FXServer's Windows builds as `server.7z`, which it cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsBuild {
    pub build: u32,
    pub located: Option<Located>,
    /// The `server.7z` the page links when it links no archive Observer installs.
    pub packed: Option<Url>,
}

/// The builds the page lists for one platform, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DocsLists {
    pub recommended: Vec<DocsBuild>,
    pub latest: Vec<DocsBuild>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocsPage {
    windows: DocsLists,
    linux: DocsLists,
    /// cfx-server's builds for Windows, then Linux; `None` when the page has no `enhanced` lists.
    enhanced: Option<[Vec<DocsBuild>; 2]>,
}

impl DocsPage {
    pub fn lists(&self, platform: Platform) -> &DocsLists {
        match platform {
            Platform::Windows => &self.windows,
            Platform::Linux => &self.linux,
        }
    }

    /// cfx-server's builds for `platform`, `None` when the page does not list them.
    pub fn enhanced(&self, platform: Platform) -> Option<&[DocsBuild]> {
        let [windows, linux] = self.enhanced.as_ref()?;
        Some(match platform {
            Platform::Windows => windows,
            Platform::Linux => linux,
        })
    }
}

#[derive(Deserialize)]
struct NextData {
    props: Props,
}

#[derive(Deserialize)]
struct Props {
    #[serde(rename = "pageProps")]
    page_props: PageProps,
}

#[derive(Deserialize)]
struct PageProps {
    legacy: Legacy,
    enhanced: Option<PerPlatform>,
}

#[derive(Deserialize)]
struct Legacy {
    recommended: PerPlatform,
    latest: PerPlatform,
}

#[derive(Deserialize)]
struct PerPlatform {
    windows: Vec<Link>,
    linux: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    #[serde(rename = "downloadURL")]
    download_url: String,
    /// `build 38435`: what says the build of a link to the CDN.
    subtitle: Option<String>,
}

pub(crate) fn parse(html: &str) -> Result<DocsPage, Error> {
    let changed = |reason: String| Error::FormatChanged {
        origin: Source::DocsPage,
        reason,
    };
    let script = html
        .find(r#"id="__NEXT_DATA__""#)
        .map(|at| &html[at..])
        .and_then(|rest| Some(&rest[rest.find('>')? + 1..]))
        .and_then(|rest| Some(&rest[..rest.find("</script>")?]))
        .ok_or_else(|| changed("it has no __NEXT_DATA__ script".to_owned()))?;
    let data: NextData = serde_json::from_str(script)
        .map_err(|error| changed(format!("its build lists do not parse: {error}")))?;
    let PageProps { legacy, enhanced } = data.props.page_props;
    let fx = |links: &[Link], platform| builds(links, platform, ServerProgram::FxServer).map_err(changed);
    let cfx = |links: &[Link], platform| builds(links, platform, ServerProgram::CfxServer).map_err(changed);

    let page = DocsPage {
        windows: DocsLists {
            recommended: fx(&legacy.recommended.windows, Platform::Windows)?,
            latest: fx(&legacy.latest.windows, Platform::Windows)?,
        },
        linux: DocsLists {
            recommended: fx(&legacy.recommended.linux, Platform::Linux)?,
            latest: fx(&legacy.latest.linux, Platform::Linux)?,
        },
        enhanced: match enhanced {
            Some(lists) => Some([
                cfx(&lists.windows, Platform::Windows)?,
                cfx(&lists.linux, Platform::Linux)?,
            ]),
            None => None,
        },
    };
    for platform in [Platform::Windows, Platform::Linux] {
        if page.lists(platform).latest.is_empty() {
            return Err(changed(format!("it lists no {platform} build")));
        }
    }
    Ok(page)
}

/// What a link of the page is.
enum Read {
    Build(DocsBuild),
    /// A folder of runtime.fivem.net of another platform or branch: left out.
    Elsewhere,
    /// Neither a folder of runtime.fivem.net nor a file of the CDN it knows.
    Unknown,
}

/// Every link as a build. A link it cannot read means the page changed, not that the build is gone.
fn builds(links: &[Link], platform: Platform, program: ServerProgram) -> Result<Vec<DocsBuild>, String> {
    let mut builds = Vec::with_capacity(links.len());
    for link in links {
        match read(link, platform, program) {
            Read::Build(build) => builds.push(build),
            Read::Elsewhere => {}
            Read::Unknown => {
                return Err(format!(
                    "a {platform} link is not a build: {:?}",
                    link.download_url
                ));
            }
        }
    }
    Ok(builds)
}

fn read(link: &Link, platform: Platform, program: ServerProgram) -> Read {
    let url = link.download_url.as_str();
    if program == ServerProgram::FxServer
        && let Some(location) = ArchiveLocation::parse(url)
    {
        if location.platform != platform || !location.branch.is_master() {
            return Read::Elsewhere;
        }
        return Read::Build(DocsBuild {
            build: location.build,
            located: Some(Located::Runtime(location)),
            packed: None,
        });
    }
    let Some(build) = link
        .subtitle
        .as_deref()
        .and_then(|subtitle| subtitle.strip_prefix("build "))
        .and_then(|number| program_build_number(program, number))
    else {
        return Read::Unknown;
    };
    let (located, packed) = match CdnArchive::parse(url, build, program) {
        Some(archive) if archive.platform == platform => (Some(Located::Cdn(archive)), None),
        // FXServer's Windows builds come as `server.7z` alone: a build without an archive Observer
        // installs from Cfx.re, which its build archive can keep.
        None if program == ServerProgram::FxServer
            && platform == Platform::Windows
            && url.strip_suffix("/server.7z").is_some_and(|folder| {
                CdnArchive::parse(&format!("{folder}/server.zip"), build, program).is_some()
            }) =>
        {
            (None, Url::parse(url).ok())
        }
        _ => return Read::Unknown,
    };
    Read::Build(DocsBuild {
        build,
        located,
        packed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = include_str!("../../tests/fixtures/docs-page.html");
    const CDN: &str = include_str!("../../tests/fixtures/docs-page-cdn.html");
    const REDESIGNED: &str = include_str!("../../tests/fixtures/docs-page-redesigned.html");

    fn builds(listed: &[DocsBuild]) -> Vec<u32> {
        listed.iter().map(|listed| listed.build).collect()
    }

    fn commit(listed: &DocsBuild) -> String {
        listed.located.as_ref().unwrap().commit().unwrap().to_string()
    }

    #[test]
    fn the_docs_page_lists_recommended_and_latest_per_platform() {
        let page = parse(PAGE).unwrap();

        let windows = page.lists(Platform::Windows);
        assert_eq!(builds(&windows.recommended), [35245]);
        assert_eq!(
            commit(&windows.recommended[0]),
            "6efb47dff473c0e2a12fb50b08d74c0eb24a50d5"
        );
        assert_eq!(windows.latest.len(), 32);
        assert_eq!(windows.latest[0].build, 37872);
        assert_eq!(windows.latest[31].build, 34629);
        assert!(builds(&windows.latest).contains(&36727));

        let linux = page.lists(Platform::Linux);
        assert_eq!(builds(&linux.recommended), [35245]);
        assert_eq!(linux.latest.len(), 32);
        assert!(!builds(&linux.latest).contains(&36727));
        assert_eq!(linux.latest[31].build, 33864);
        assert!(
            linux
                .latest
                .iter()
                .all(|listed| listed.located.as_ref().unwrap().platform() == Platform::Linux)
        );
    }

    #[test]
    fn the_cdn_links_of_december_2026_are_read_with_the_build_their_subtitle_gives() {
        let page = parse(CDN).unwrap();

        let windows = page.lists(Platform::Windows);
        assert_eq!(builds(&windows.recommended), [38435]);
        assert_eq!(windows.latest.len(), 33);
        assert_eq!(windows.latest[0].build, 38783);
        // `server.7z` only: listed, with no archive Observer installs, and the 7z kept aside.
        assert!(windows.latest.iter().all(|listed| listed.located.is_none()));
        assert!(windows.latest.iter().all(|listed| {
            listed
                .packed
                .as_ref()
                .is_some_and(|url| url.as_str().ends_with("/server.7z"))
        }));

        let linux = page.lists(Platform::Linux);
        assert_eq!(builds(&linux.recommended), [38435]);
        let recommended = linux.recommended[0].located.as_ref().unwrap();
        assert_eq!(
            recommended.url().as_str(),
            "https://cfx-downloads.akamaized.net/prod/01a23105-a67f-78e3-9b08-b9484342f464/fx.tar.xz"
        );
        assert_eq!((recommended.commit(), recommended.branch()), (None, None));
        assert_eq!(recommended.kind(), crate::ArchiveKind::TarXz);
        assert_eq!(linux.latest.len(), 33);
    }

    #[test]
    fn cfx_server_has_one_build_per_platform_and_a_numbering_of_its_own() {
        for (page, build) in [(parse(PAGE).unwrap(), 170), (parse(CDN).unwrap(), 182)] {
            for (platform, kind, file) in [
                (
                    Platform::Windows,
                    crate::ArchiveKind::Zip,
                    "cfx-server_win_x64.zip",
                ),
                (
                    Platform::Linux,
                    crate::ArchiveKind::TarXz,
                    "cfx-server_linux_x64.tar.xz",
                ),
            ] {
                let listed = page.enhanced(platform).unwrap();
                assert_eq!(builds(listed), [build], "{platform}");
                let located = listed[0].located.as_ref().unwrap();
                assert_eq!(located.kind(), kind);
                assert!(located.url().as_str().ends_with(file), "{}", located.url());
                assert!(!builds(&page.lists(platform).latest).contains(&build));
            }
        }
    }

    #[test]
    fn a_page_without_enhanced_lists_still_lists_fxserver() {
        let page = parse(&CDN.replacen("\"enhanced\":", "\"retired\":", 1)).unwrap();

        assert_eq!(page.enhanced(Platform::Windows), None);
        assert_eq!(builds(&page.lists(Platform::Linux).recommended), [38435]);
    }

    #[test]
    fn a_redesigned_page_is_reported_as_a_format_change() {
        let error = parse(REDESIGNED).unwrap_err();

        assert!(
            matches!(&error, Error::FormatChanged { origin: Source::DocsPage, reason } if reason.contains("missing field `legacy`")),
            "{error}"
        );
    }

    #[test]
    fn a_page_without_next_data_is_reported_as_a_format_change() {
        let maintenance = "<!DOCTYPE html><html><body><h1>Down for maintenance</h1></body></html>";

        let error = parse(maintenance).unwrap_err();

        assert_eq!(
            error.to_string(),
            "the docs download page changed format: it has no __NEXT_DATA__ script"
        );
    }

    #[test]
    fn a_page_whose_links_moved_to_another_host_is_reported_as_a_format_change() {
        for (page, from, to) in [
            (
                PAGE,
                "https://runtime.fivem.net/",
                "https://downloads.example.net/",
            ),
            (
                CDN,
                "https://cfx-downloads.akamaized.net/",
                "https://downloads.example.net/",
            ),
            (CDN, "/server.7z", "/server.rar"),
            (CDN, "\"build 38435\"", "\"38435\""),
        ] {
            let error = parse(&page.replace(from, to)).unwrap_err();

            assert!(matches!(error, Error::FormatChanged { .. }), "{to}: {error}");
        }
    }
}
