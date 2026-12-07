//! What the archive downloads and what it lets go of: rules over what Cfx.re offers, what is
//! installed and what is kept, apart from the disk and the network.

use std::cmp::Reverse;

use observer_domain::build_archive::KeepMode;
use observer_domain::edition::ServerProgram;

/// What a build whose archive's size is unknown is counted as.
pub(crate) const UNKNOWN_SIZE: u64 = 100 * 1024 * 1024;

/// A build Cfx.re offers now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Offered {
    pub build: u32,
    pub recommended: bool,
    pub latest: bool,
    pub bytes: Option<u64>,
}

/// A build installed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Installed {
    pub build: u32,
    /// A server runs it, waits for it or would go back to it.
    pub in_use: bool,
    pub bytes: Option<u64>,
}

/// A build the archive holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Held {
    pub program: ServerProgram,
    pub build: u32,
    pub bytes: u64,
    /// It is never removed for the budget.
    pub protected: bool,
}

/// How much a build is needed: the lower, the more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Need {
    InUse,
    Installed,
    Current,
    Offered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Want {
    pub program: ServerProgram,
    pub build: u32,
    pub bytes: Option<u64>,
    pub need: Need,
}

/// The builds of `program` that `mode` asks for: those the servers use, the others installed here,
/// recommended and latest, then, for every build, the others Cfx.re offers.
pub(crate) fn wanted(
    mode: KeepMode,
    program: ServerProgram,
    offered: &[Offered],
    installed: &[Installed],
) -> Vec<Want> {
    if mode == KeepMode::Off {
        return Vec::new();
    }
    let mut wants: Vec<Want> = installed
        .iter()
        .map(|installed| Want {
            program,
            build: installed.build,
            bytes: installed.bytes,
            need: if installed.in_use {
                Need::InUse
            } else {
                Need::Installed
            },
        })
        .collect();
    for offer in offered {
        if wants.iter().any(|want| want.build == offer.build) {
            continue;
        }
        let need = if offer.recommended || offer.latest {
            Need::Current
        } else if mode == KeepMode::Every {
            Need::Offered
        } else {
            continue;
        };
        wants.push(Want {
            program,
            build: offer.build,
            bytes: offer.bytes,
            need,
        });
    }
    wants
}

/// What fits the budget.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Fit {
    /// The wanted builds to download, most needed first.
    pub download: Vec<Want>,
    /// The kept builds to remove, oldest first.
    pub prune: Vec<(ServerProgram, u32)>,
    /// The wanted builds the budget leaves out.
    pub left_out: u32,
}

/// Fits the kept builds and the wanted ones within `budget` bytes, none for no limit: what is
/// protected stays whatever it takes, then the wanted builds in their order of need, then the other
/// kept builds, newest first. What does not fit is not downloaded, or is removed, oldest first.
pub(crate) fn fit(held: &[Held], wanted: &[Want], budget: Option<u64>) -> Fit {
    let kept = |program: ServerProgram, build: u32| {
        held.iter()
            .find(|held| held.program == program && held.build == build)
    };
    let mut wanted = wanted.to_vec();
    wanted.sort_by_key(|want| (want.need, Reverse(want.build)));
    let Some(budget) = budget else {
        return Fit {
            download: wanted
                .into_iter()
                .filter(|want| kept(want.program, want.build).is_none())
                .collect(),
            ..Fit::default()
        };
    };
    let mut used: u64 = held
        .iter()
        .filter(|held| held.protected)
        .map(|held| held.bytes)
        .sum();
    let mut fit = Fit::default();
    let mut placed: Vec<(ServerProgram, u32)> = Vec::new();
    for want in &wanted {
        match kept(want.program, want.build) {
            Some(held) if held.protected => {}
            Some(held) => {
                if used + held.bytes <= budget {
                    used += held.bytes;
                } else {
                    fit.prune.push((held.program, held.build));
                }
            }
            None => {
                let bytes = want.bytes.unwrap_or(UNKNOWN_SIZE);
                if used + bytes <= budget {
                    used += bytes;
                    fit.download.push(*want);
                } else {
                    fit.left_out += 1;
                }
            }
        }
        placed.push((want.program, want.build));
    }
    let mut others: Vec<&Held> = held
        .iter()
        .filter(|held| !held.protected && !placed.contains(&(held.program, held.build)))
        .collect();
    others.sort_by_key(|held| Reverse(held.build));
    for held in others {
        if used + held.bytes <= budget {
            used += held.bytes;
        } else {
            fit.prune.push((held.program, held.build));
        }
    }
    fit.prune.sort_by_key(|(_, build)| *build);
    fit
}

#[cfg(test)]
mod tests {
    use super::*;

    const FX: ServerProgram = ServerProgram::FxServer;
    const MIB: u64 = 1024 * 1024;

    fn offered(build: u32) -> Offered {
        Offered {
            build,
            recommended: false,
            latest: false,
            bytes: Some(50 * MIB),
        }
    }

    fn policy() -> Vec<Offered> {
        let mut builds = vec![
            Offered {
                latest: true,
                ..offered(38787)
            },
            offered(38784),
            Offered {
                recommended: true,
                ..offered(38435)
            },
            offered(35245),
        ];
        builds.sort_by_key(|offer| Reverse(offer.build));
        builds
    }

    fn held(build: u32, protected: bool) -> Held {
        Held {
            program: FX,
            build,
            bytes: 50 * MIB,
            protected,
        }
    }

    fn builds(wants: &[Want]) -> Vec<u32> {
        wants.iter().map(|want| want.build).collect()
    }

    #[test]
    fn the_current_builds_and_those_installed_here_are_wanted_by_default() {
        let installed = [Installed {
            build: 35245,
            in_use: true,
            bytes: Some(60 * MIB),
        }];

        let wants = wanted(KeepMode::Current, FX, &policy(), &installed);

        assert_eq!(builds(&wants), [35245, 38787, 38435]);
        assert_eq!(wants[0].need, Need::InUse);
        assert_eq!(wants[1].need, Need::Current);
    }

    #[test]
    fn every_build_offered_is_wanted_in_its_mode_and_none_when_off() {
        assert_eq!(
            builds(&wanted(KeepMode::Every, FX, &policy(), &[])),
            [38787, 38784, 38435, 35245]
        );
        assert_eq!(wanted(KeepMode::Off, FX, &policy(), &[]), []);
    }

    #[test]
    fn without_a_budget_every_wanted_build_not_kept_is_downloaded() {
        let wants = wanted(KeepMode::Every, FX, &policy(), &[]);

        let fit = fit(&[held(38787, false)], &wants, None);

        assert_eq!(builds(&fit.download), [38435, 38784, 35245]);
        assert_eq!(fit.prune, []);
    }

    #[test]
    fn the_budget_keeps_the_most_needed_builds_and_leaves_the_rest_out() {
        let installed = [Installed {
            build: 37000,
            in_use: true,
            bytes: Some(50 * MIB),
        }];
        let wants = wanted(KeepMode::Every, FX, &policy(), &installed);

        let fit = fit(&[], &wants, Some(150 * MIB));

        assert_eq!(builds(&fit.download), [37000, 38787, 38435]);
        assert_eq!(fit.left_out, 2);
    }

    #[test]
    fn kept_builds_beyond_the_budget_go_oldest_first_and_protected_ones_never() {
        let kept = [
            held(30000, false),
            held(31000, true),
            held(32000, false),
            held(33000, false),
        ];

        let fit = fit(&kept, &[], Some(100 * MIB));

        assert_eq!(fit.prune, [(FX, 30000), (FX, 32000)]);
        assert_eq!(fit.download, []);
    }

    #[test]
    fn protected_builds_past_the_budget_stay_and_nothing_more_comes() {
        let kept = [held(30000, true), held(31000, true), held(32000, true)];
        let wants = wanted(KeepMode::Current, FX, &policy(), &[]);

        let fit = fit(&kept, &wants, Some(100 * MIB));

        assert_eq!(fit.prune, []);
        assert_eq!(fit.download, []);
        assert_eq!(fit.left_out, 2);
    }

    #[test]
    fn a_wanted_build_kept_already_counts_and_is_not_downloaded_again() {
        let wants = wanted(KeepMode::Current, FX, &policy(), &[]);

        let fit = fit(&[held(38787, false)], &wants, Some(100 * MIB));

        assert_eq!(builds(&fit.download), [38435]);
        assert_eq!(fit.prune, []);
    }

    #[test]
    fn a_build_of_unknown_size_is_counted_as_a_hundred_mebibytes() {
        let wants = [Want {
            program: FX,
            build: 38787,
            bytes: None,
            need: Need::Current,
        }];

        assert_eq!(fit(&[], &wants, Some(99 * MIB)).left_out, 1);
        assert_eq!(builds(&fit(&[], &wants, Some(UNKNOWN_SIZE)).download), [38787]);
    }
}
