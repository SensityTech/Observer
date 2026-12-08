//! Where a path leads on this host, for telling whether a folder lies in another before either
//! exists: links, junctions, short 8.3 names and the case on disk all resolve to one spelling.

use std::path::{Component, Path, PathBuf};

/// The components of `path` that lie below `outer`, both resolved as far as they exist: empty when
/// they are the same folder, `None` when `path` lies elsewhere or `outer` is empty. On Windows the
/// comparison ignores case, as the file system does.
pub fn below(path: &Path, outer: &Path) -> Option<Vec<String>> {
    let (path, outer) = (parts(&resolved(path)), parts(&resolved(outer)));
    let key = |part: &str| {
        let part = part.trim_start_matches(r"\\?\");
        if cfg!(windows) {
            part.to_lowercase()
        } else {
            part.to_owned()
        }
    };
    let holds = !outer.is_empty()
        && path.len() >= outer.len()
        && outer
            .iter()
            .zip(&path)
            .all(|(outer, path)| key(outer) == key(path));
    holds.then(|| path[outer.len()..].to_vec())
}

/// Whether `path` is `outer` or lies below it, both resolved as far as they exist.
pub fn inside(path: &Path, outer: &Path) -> bool {
    below(path, outer).is_some()
}

/// `path` with its longest existing start resolved by the file system and the rest added as
/// written. What does not exist yet holds no link, so its `..` is taken as written too.
fn resolved(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    for start in path.ancestors() {
        let (Ok(mut resolved), Ok(rest)) = (std::fs::canonicalize(start), path.strip_prefix(start)) else {
            continue;
        };
        for part in rest.components() {
            match part {
                Component::ParentDir => {
                    resolved.pop();
                }
                Component::Normal(name) => resolved.push(name),
                Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
            }
        }
        return resolved;
    }
    path
}

fn parts(path: &Path) -> Vec<String> {
    path.components()
        .filter(|part| !matches!(part, Component::CurDir))
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::folder_link;

    fn strings(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_folder_under_another_is_below_it_even_before_it_exists() {
        let dir = tempfile::tempdir().unwrap();
        let server = dir.path().join("server-data");
        fs::create_dir(&server).unwrap();

        assert_eq!(
            below(&server.join("resources").join("dumps"), &server),
            Some(strings(&["resources", "dumps"]))
        );
        assert_eq!(below(&server, &server), Some(strings(&[])));
        assert_eq!(
            below(&server.join("missing").join("..").join("x"), &server),
            Some(strings(&["x"]))
        );
        assert_eq!(below(&dir.path().join("server-data-backups"), &server), None);
        assert_eq!(below(dir.path(), &server), None);
        assert_eq!(below(&server, Path::new("")), None);
    }

    #[test]
    fn a_missing_folder_past_a_link_is_below_where_the_link_leads() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let link = dir.path().join("link");
        fs::create_dir(&data).unwrap();
        folder_link(&link, &data);

        assert_eq!(
            below(&link.join("elsewhere").join("builds"), &data),
            Some(strings(&["elsewhere", "builds"]))
        );
        assert!(inside(&data.join("elsewhere"), &link));
        assert!(!inside(&dir.path().join("elsewhere"), &link));
    }

    #[cfg(windows)]
    #[test]
    fn a_missing_folder_past_a_short_name_is_below_the_long_one() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("a folder with a long name");
        fs::create_dir(&data).unwrap();
        let Some(short) = short_name(&data) else {
            // The volume makes no 8.3 names: there is no other spelling to resolve.
            return;
        };

        assert_eq!(
            below(&short.join("elsewhere"), &data),
            Some(strings(&["elsewhere"]))
        );
    }

    /// The 8.3 spelling of `path`, when the volume makes one.
    #[cfg(windows)]
    fn short_name(path: &Path) -> Option<PathBuf> {
        let output = std::process::Command::new("cmd")
            .args(["/C", "for", "%I", "in", "(.)", "do", "@echo", "%~sI"])
            .current_dir(path)
            .output()
            .unwrap();
        let short = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        (short != path && short.exists()).then_some(short)
    }
}
