//! What the tests of the crates above need from the host.
#![allow(clippy::unwrap_used, reason = "test support, where a failure is the test's")]

use std::path::Path;

/// A link at `link` to the folder `target`, which any account may make: a symbolic link on Unix, a
/// junction on Windows.
pub fn folder_link(link: &Path, target: &Path) {
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "no junction at {}", link.display());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
}
