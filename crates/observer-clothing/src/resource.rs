//! A resource of the server folder, read through a [`ConfinedTree`] of that folder: FXServer, which
//! may run as an account of its own, can change it, and a link or a junction it planted is never
//! followed, so that nothing outside the folder is read as the resource's.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use observer_platform::{ConfinedTree, EntryKind, RelativePath, TreeError};

/// `path` below `server`, as the components a confined tree of `server` takes.
pub fn below(server: &Path, path: &Path) -> Option<RelativePath> {
    let rest = path.strip_prefix(server).ok()?;
    RelativePath::new(rest.iter().map(|part| part.to_string_lossy().into_owned())).ok()
}

fn tree_io(error: TreeError) -> io::Error {
    match error {
        TreeError::Io(error) => error,
        TreeError::NotFound => io::Error::new(io::ErrorKind::NotFound, error.to_string()),
        other => io::Error::other(other.to_string()),
    }
}

/// What a listing does with a reparse point that is not a link, such as a deduplicated or a cloud
/// file, which a confined tree never reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReparsePoints {
    /// Leaves it out, as a count may.
    Skip,
    /// Refuses the whole listing (`ReparsePoint`), so that nothing goes missing without a word.
    Refuse,
}

/// Every regular file below `folder`, by its path from it, `/` separated, in byte order. A link or a
/// junction is neither followed nor listed.
pub fn files_below(
    tree: &ConfinedTree,
    folder: &RelativePath,
    reparse_points: ReparsePoints,
) -> Result<Vec<String>, TreeError> {
    let mut found = Vec::new();
    let mut pending = vec![(folder.clone(), String::new())];
    while let Some((at, prefix)) = pending.pop() {
        let opened = tree.open_folder(&at)?;
        for entry in tree.list(&opened)? {
            let relative = if prefix.is_empty() {
                entry.name.clone()
            } else {
                format!("{prefix}/{}", entry.name)
            };
            match entry.kind {
                EntryKind::Folder => {
                    let inner = at.join(&entry.name).map_err(|_| TreeError::Escaped)?;
                    pending.push((inner, relative));
                }
                EntryKind::File => found.push(relative),
                EntryKind::ReparsePoint if reparse_points == ReparsePoints::Refuse => {
                    return Err(TreeError::ReparsePoint);
                }
                EntryKind::ReparsePoint => {}
            }
        }
    }
    found.sort();
    Ok(found)
}

/// One resource's folder, its files read one component at a time below the server folder.
#[derive(Debug)]
pub struct ResourceFiles {
    tree: ConfinedTree,
    at: RelativePath,
    path: PathBuf,
}

impl ResourceFiles {
    /// The resource at `resource`, a folder below the server folder `server`, which roots the tree.
    pub fn open(server: &Path, resource: &Path) -> io::Result<Self> {
        let at = below(server, resource).ok_or_else(|| {
            io::Error::other(format!(
                "{} is not below {}",
                resource.display(),
                server.display()
            ))
        })?;
        Ok(Self {
            tree: ConfinedTree::open(server)?,
            at,
            path: resource.to_path_buf(),
        })
    }

    /// The resource's folder, as named to open it.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn inside(&self, relative: &str) -> Result<RelativePath, TreeError> {
        relative
            .split('/')
            .filter(|part| !part.is_empty())
            .try_fold(self.at.clone(), |path, part| path.join(part))
            .map_err(|_| TreeError::Escaped)
    }

    /// Whether `relative` is a folder of the resource, reached without any link.
    pub fn is_folder(&self, relative: &str) -> bool {
        self.inside(relative)
            .and_then(|path| self.tree.entry(&path))
            .is_ok_and(|entry| entry.kind == EntryKind::Folder)
    }

    /// Every regular file below the resource's folder `relative`, by its path in the resource.
    pub fn files_below(&self, relative: &str) -> io::Result<Vec<String>> {
        let folder = self.inside(relative).map_err(tree_io)?;
        let prefix = relative.trim_matches('/');
        Ok(files_below(&self.tree, &folder, ReparsePoints::Refuse)
            .map_err(tree_io)?
            .into_iter()
            .map(|path| {
                if prefix.is_empty() {
                    path
                } else {
                    format!("{prefix}/{path}")
                }
            })
            .collect())
    }

    /// A file of the resource, read whole. A file other hard links share is read: FXServer links
    /// each file it streams into its cache.
    pub fn read(&self, relative: &str) -> io::Result<Vec<u8>> {
        self.read_linked(relative).map(|(bytes, _)| bytes)
    }

    /// [`Self::read`], and whether another hard link of the file lies outside the server folder, as
    /// one planted to a file of the host would.
    pub fn read_linked(&self, relative: &str) -> io::Result<(Vec<u8>, bool)> {
        let path = self.inside(relative).map_err(tree_io)?;
        let (mut file, _) = self.tree.open_file_shared(&path).map_err(tree_io)?;
        let outside = self.tree.linked_from_outside(&file).map_err(tree_io)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok((bytes, outside))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[cfg(windows)]
    fn link_folder(link: &Path, target: &Path) {
        // A junction needs no administrator, unlike a symbolic link.
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("mklink runs");
        assert!(status.success());
    }

    #[cfg(unix)]
    fn link_folder(link: &Path, target: &Path) {
        std::os::unix::fs::symlink(target, link).expect("linked");
    }

    #[test]
    fn a_resource_is_read_without_ever_going_through_a_link() {
        let dir = tempfile::tempdir().expect("made");
        let server = dir.path().join("server");
        let resource = server.join("resources").join("[clothes]").join("pack");
        fs::create_dir_all(resource.join("stream").join("male")).expect("made");
        fs::write(resource.join("fxmanifest.lua"), "fx_version 'cerulean'").expect("written");
        fs::write(resource.join("stream").join("male").join("a.ydd"), "inside").expect("written");
        let outside = dir.path().join("outside");
        fs::create_dir_all(&outside).expect("made");
        fs::write(outside.join("b.ydd"), "outside").expect("written");
        link_folder(&resource.join("stream").join("linked"), &outside);

        let files = ResourceFiles::open(&server, &resource).expect("opened");
        assert_eq!(
            files.files_below("stream").expect("listed"),
            ["stream/male/a.ydd"]
        );
        assert_eq!(files.read("stream/male/a.ydd").expect("read"), b"inside");
        assert!(files.read("stream/linked/b.ydd").is_err());
        assert!(files.read("../../../../outside/b.ydd").is_err());
        assert!(files.is_folder("stream"));
        assert!(!files.is_folder("stream/linked"));

        // The resource's own folder a junction: nothing of it is read.
        let moved = dir.path().join("moved");
        fs::rename(server.join("resources").join("[clothes]"), &moved).expect("moved");
        link_folder(&server.join("resources").join("[clothes]"), &moved);
        let through = ResourceFiles::open(&server, &resource).expect("opened");
        assert!(!through.is_folder("stream"));
        assert!(through.files_below("stream").is_err());
        assert!(through.read("stream/male/a.ydd").is_err());
        assert!(ResourceFiles::open(&server, &dir.path().join("elsewhere")).is_err());
    }

    #[test]
    fn a_file_linked_from_outside_the_server_folder_is_said_so() {
        let dir = tempfile::tempdir().expect("made");
        let server = dir.path().join("server");
        let resource = server.join("resources").join("pack");
        fs::create_dir_all(resource.join("stream")).expect("made");
        fs::write(dir.path().join("host.txt"), "the host's").expect("written");
        fs::hard_link(dir.path().join("host.txt"), resource.join("stream").join("a.ydd")).expect("linked");
        fs::write(resource.join("stream").join("b.ydd"), "the pack's").expect("written");
        fs::create_dir_all(server.join("cache")).expect("made");
        fs::hard_link(
            resource.join("stream").join("b.ydd"),
            server.join("cache").join("b.ydd"),
        )
        .expect("linked");

        let files = ResourceFiles::open(&server, &resource).expect("opened");

        let (bytes, outside) = files.read_linked("stream/a.ydd").expect("read");
        assert_eq!(bytes, b"the host's");
        assert_eq!(outside, cfg!(windows), "Unix lists no link");
        assert_eq!(
            files.read_linked("stream/b.ydd").expect("read"),
            (b"the pack's".to_vec(), false)
        );
    }
}
