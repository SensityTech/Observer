//! Which game server Observer runs. The owner picks the edition at setup, and only the setup changes
//! it: neither a build, nor the cfg, nor anything Observer sees makes it change. It decides the
//! server program and so the builds offered, the OneSync modes, and the game the cfg should run.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::launch::OneSync;
use crate::server_data::Game;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Edition {
    /// FiveM for GTA V Legacy, on FXServer.
    FivemLegacy,
    /// FiveM for GTA V Enhanced, on cfx-server: OneSync in big mode only, and builds of its own.
    FivemEnhanced,
    /// RedM, on FXServer with `gamename rdr3`.
    Redm,
}

/// The program an edition runs. Each has its own builds and its own numbering: a build of one is
/// never offered, selected or gone back to for the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ServerProgram {
    FxServer,
    CfxServer,
}

impl Edition {
    pub const ALL: [Self; 3] = [Self::FivemLegacy, Self::FivemEnhanced, Self::Redm];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FivemLegacy => "fivemLegacy",
            Self::FivemEnhanced => "fivemEnhanced",
            Self::Redm => "redm",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|edition| edition.as_str() == name)
    }

    pub const fn program(self) -> ServerProgram {
        match self {
            Self::FivemLegacy | Self::Redm => ServerProgram::FxServer,
            Self::FivemEnhanced => ServerProgram::CfxServer,
        }
    }

    /// The game the cfg's `gamename` should name. Without one, FXServer runs GTA V.
    pub const fn game(self) -> Game {
        match self {
            Self::FivemLegacy | Self::FivemEnhanced => Game::Gta5,
            Self::Redm => Game::Rdr3,
        }
    }

    /// Cfx.re's "What's Changed in FiveM for GTAV Enhanced": big mode is the only OneSync left.
    pub const fn onesync_modes(self) -> &'static [OneSync] {
        match self {
            Self::FivemLegacy | Self::Redm => &OneSync::ALL,
            Self::FivemEnhanced => &[OneSync::On],
        }
    }
}

impl ServerProgram {
    pub const ALL: [Self; 2] = [Self::FxServer, Self::CfxServer];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FxServer => "fxServer",
            Self::CfxServer => "cfxServer",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|program| program.as_str() == name)
    }

    /// The program's own name, as people say it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::FxServer => "FXServer",
            Self::CfxServer => "cfx-server",
        }
    }

    /// The executable a build of this program starts, on Windows. cfx-server's name is Cfx.re's
    /// ("File Name Changes" on the same page).
    pub const fn windows_executable(self) -> &'static str {
        match self {
            Self::FxServer => "FXServer.exe",
            Self::CfxServer => "cfx-server.exe",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_edition_runs_one_program_and_one_game() {
        let table: Vec<_> = Edition::ALL
            .into_iter()
            .map(|edition| (edition.as_str(), edition.program(), edition.game()))
            .collect();

        assert_eq!(
            table,
            [
                ("fivemLegacy", ServerProgram::FxServer, Game::Gta5),
                ("fivemEnhanced", ServerProgram::CfxServer, Game::Gta5),
                ("redm", ServerProgram::FxServer, Game::Rdr3),
            ]
        );
        for edition in Edition::ALL {
            assert_eq!(serde_json::to_value(edition).unwrap(), edition.as_str());
            assert_eq!(Edition::from_name(edition.as_str()), Some(edition));
        }
        assert_eq!(Edition::from_name("enhanced"), None);
        for program in ServerProgram::ALL {
            assert_eq!(serde_json::to_value(program).unwrap(), program.as_str());
            assert_eq!(ServerProgram::from_name(program.as_str()), Some(program));
        }
    }

    #[test]
    fn enhanced_runs_onesync_in_big_mode_only() {
        assert_eq!(Edition::FivemEnhanced.onesync_modes(), [OneSync::On]);
        assert_eq!(Edition::FivemLegacy.onesync_modes(), OneSync::ALL);
        assert_eq!(Edition::Redm.onesync_modes(), OneSync::ALL);
    }
}
