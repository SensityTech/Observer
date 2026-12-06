//! Where things are inside an FXServer build, which depends on how the build is packaged, and
//! inside a cfx-server build, the server of FiveM for GTAV Enhanced.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use observer_domain::edition::ServerProgram;

/// How a build is packaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavour {
    /// `server.zip`: `FXServer.exe` at the root.
    Windows,
    /// `fx.tar.xz`: an Alpine tree run through its own musl loader.
    Linux,
}

impl Flavour {
    pub const HOST: Self = if cfg!(windows) { Self::Windows } else { Self::Linux };
}

/// Paths under the citizen root that FXServer writes while a build runs, which a verification of
/// the build must skip, with the folders of Observer's bridge in `system_resources`.
pub const RUNTIME_PATHS: [&str; 3] = ["crashes", "server-tls.crt", "server-tls.key"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    flavour: Flavour,
    program: ServerProgram,
    build: PathBuf,
}

impl Layout {
    /// An FXServer build.
    pub fn new(build: impl Into<PathBuf>, flavour: Flavour) -> Self {
        Self {
            flavour,
            program: ServerProgram::FxServer,
            build: build.into(),
        }
    }

    /// A build of `program`, `None` where what one holds was never measured: cfx-server's Windows
    /// archive was, on 2026-12-06 (`cfx-server.exe` and `system_resources/` at its root, no
    /// `citizen/`); its Linux archive was not.
    pub fn of(build: impl Into<PathBuf>, flavour: Flavour, program: ServerProgram) -> Option<Self> {
        if program == ServerProgram::CfxServer && flavour == Flavour::Linux {
            return None;
        }
        Some(Self {
            flavour,
            program,
            build: build.into(),
        })
    }

    pub fn flavour(&self) -> Flavour {
        self.flavour
    }

    pub fn server_program(&self) -> ServerProgram {
        self.program
    }

    /// The folder FXServer calls `citizen_root`: it holds `citizen/` and gets `crashes/`. A
    /// cfx-server build's own root, where it keeps `system_resources/`.
    pub fn citizen_root(&self) -> PathBuf {
        match self.flavour {
            Flavour::Windows => self.build.clone(),
            Flavour::Linux => self.build.join("alpine/opt/cfx-server"),
        }
    }

    pub fn system_resources(&self) -> PathBuf {
        match self.program {
            ServerProgram::FxServer => self.citizen_root().join("citizen").join("system_resources"),
            ServerProgram::CfxServer => self.citizen_root().join("system_resources"),
        }
    }

    /// The server's own executable, the one the process tree is named after.
    pub fn executable(&self) -> PathBuf {
        match self.flavour {
            Flavour::Windows => self.build.join(self.program.windows_executable()),
            Flavour::Linux => self.citizen_root().join("FXServer"),
        }
    }

    pub fn crashes(&self) -> PathBuf {
        self.citizen_root().join("crashes")
    }

    /// The program to start and the arguments that come before FXServer's own.
    pub(crate) fn program(&self) -> (PathBuf, Vec<OsString>) {
        match self.flavour {
            Flavour::Windows => (self.executable(), Vec::new()),
            Flavour::Linux => {
                // The loader runs FXServer inside its own process, so the pid is FXServer's.
                // `run.sh` does the same but splits arguments that hold blanks.
                let alpine = self.build.join("alpine");
                let root = self.citizen_root();
                let mut libraries = OsString::new();
                for (index, dir) in ["usr/lib/v8/", "lib/", "usr/lib/"].into_iter().enumerate() {
                    if index > 0 {
                        libraries.push(":");
                    }
                    libraries.push(alpine.join(dir));
                }
                let mut citizen = root.join("citizen").into_os_string();
                citizen.push("/");
                (
                    root.join("ld-musl-x86_64.so.1"),
                    vec![
                        "--library-path".into(),
                        libraries,
                        "--".into(),
                        self.executable().into(),
                        "+set".into(),
                        "citizen_dir".into(),
                        citizen,
                    ],
                )
            }
        }
    }

    pub fn build(&self) -> &Path {
        &self.build
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_build_runs_fxserver_from_its_root() {
        let layout = Layout::new("builds/35245", Flavour::Windows);

        assert_eq!(
            layout.program(),
            (Path::new("builds/35245/FXServer.exe").into(), Vec::new())
        );
        assert_eq!(layout.citizen_root(), Path::new("builds/35245"));
        assert_eq!(
            layout.system_resources(),
            Path::new("builds/35245/citizen/system_resources")
        );
        assert_eq!(layout.crashes(), Path::new("builds/35245/crashes"));
    }

    #[test]
    fn a_cfx_server_build_runs_from_its_root_and_holds_its_system_resources_there() {
        let layout = Layout::of(
            "builds/cfx-server/182",
            Flavour::Windows,
            ServerProgram::CfxServer,
        )
        .unwrap();

        assert_eq!(
            layout.program(),
            (
                Path::new("builds/cfx-server/182/cfx-server.exe").into(),
                Vec::new()
            )
        );
        assert_eq!(
            layout.system_resources(),
            Path::new("builds/cfx-server/182/system_resources")
        );
        assert_eq!(layout.crashes(), Path::new("builds/cfx-server/182/crashes"));
        assert_eq!(
            Layout::of("/srv/cfx", Flavour::Linux, ServerProgram::CfxServer),
            None
        );
        assert_eq!(
            Layout::of("builds/35245", Flavour::Windows, ServerProgram::FxServer),
            Some(Layout::new("builds/35245", Flavour::Windows))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_build_runs_fxserver_through_its_musl_loader() {
        let layout = Layout::new("/srv/fx", Flavour::Linux);

        let (program, args) = layout.program();

        assert_eq!(
            program,
            Path::new("/srv/fx/alpine/opt/cfx-server/ld-musl-x86_64.so.1")
        );
        assert_eq!(
            args,
            [
                "--library-path",
                "/srv/fx/alpine/usr/lib/v8/:/srv/fx/alpine/lib/:/srv/fx/alpine/usr/lib/",
                "--",
                "/srv/fx/alpine/opt/cfx-server/FXServer",
                "+set",
                "citizen_dir",
                "/srv/fx/alpine/opt/cfx-server/citizen/",
            ]
        );
        assert_eq!(
            layout.crashes(),
            Path::new("/srv/fx/alpine/opt/cfx-server/crashes")
        );
        assert_eq!(
            layout.system_resources(),
            Path::new("/srv/fx/alpine/opt/cfx-server/citizen/system_resources")
        );
    }
}
