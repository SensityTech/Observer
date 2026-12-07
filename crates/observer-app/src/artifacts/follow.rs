//! Following the latest build: what the newest build Cfx.re lists asks of the builds now. The
//! driver fetches the catalog and does what this says; the probation it already runs judges the
//! build once the scheduled restart applies it.

/// The newest build the catalog lists, as following needs to see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Latest {
    pub build: u32,
    pub downloadable: bool,
    pub end_of_life: bool,
}

/// What the builds are now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Facts<'a> {
    pub latest: Option<Latest>,
    pub installed: &'a [u32],
    pub selected: Option<u32>,
    pub pending: Option<u32>,
    /// The highest build FXServer ever ran here: a build that failed its probation ran.
    pub highest_run: Option<u32>,
    pub job_running: bool,
    pub probation_open: bool,
    pub restart_ahead: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Nothing,
    /// Download it; it waits for the scheduled restart once installed.
    Install(u32),
    /// Make the installed build wait for the next scheduled restart.
    Pend(u32),
}

/// One step towards the latest build. Never a build already run, which covers one that failed
/// its probation, nor one older than what runs or waits; nothing while a job runs, a probation is
/// open, or no scheduled restart is ahead to apply it.
pub(crate) fn step(facts: &Facts<'_>) -> Step {
    if facts.job_running || facts.probation_open || !facts.restart_ahead {
        return Step::Nothing;
    }
    let Some(latest) = facts
        .latest
        .filter(|latest| latest.downloadable && !latest.end_of_life)
    else {
        return Step::Nothing;
    };
    let reached = [facts.selected, facts.pending, facts.highest_run]
        .into_iter()
        .flatten()
        .max();
    if reached.is_some_and(|reached| latest.build <= reached) {
        return Step::Nothing;
    }
    if facts.installed.contains(&latest.build) {
        Step::Pend(latest.build)
    } else {
        Step::Install(latest.build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: Latest = Latest {
        build: 38435,
        downloadable: true,
        end_of_life: false,
    };

    fn facts(installed: &[u32]) -> Facts<'_> {
        Facts {
            latest: Some(LATEST),
            installed,
            selected: Some(35245),
            pending: None,
            highest_run: Some(35245),
            job_running: false,
            probation_open: false,
            restart_ahead: true,
        }
    }

    #[test]
    fn a_newer_build_is_installed_then_waits_for_the_scheduled_restart() {
        assert_eq!(step(&facts(&[35245])), Step::Install(38435));
        assert_eq!(step(&facts(&[35245, 38435])), Step::Pend(38435));
    }

    #[test]
    fn a_build_already_run_waiting_or_older_is_left_alone() {
        let installed = [35245, 38435];
        let failed = Facts {
            highest_run: Some(38435),
            ..facts(&installed)
        };
        let waiting = Facts {
            pending: Some(38435),
            ..facts(&installed)
        };
        let newer = Facts {
            selected: Some(38500),
            ..facts(&installed)
        };

        assert_eq!(
            step(&failed),
            Step::Nothing,
            "a build that failed its probation ran"
        );
        assert_eq!(step(&waiting), Step::Nothing);
        assert_eq!(step(&newer), Step::Nothing);
    }

    #[test]
    fn nothing_moves_during_a_job_a_probation_or_without_a_restart_ahead() {
        let installed = [35245];
        for blocked in [
            Facts {
                job_running: true,
                ..facts(&installed)
            },
            Facts {
                probation_open: true,
                ..facts(&installed)
            },
            Facts {
                restart_ahead: false,
                ..facts(&installed)
            },
        ] {
            assert_eq!(step(&blocked), Step::Nothing, "{blocked:?}");
        }
    }

    #[test]
    fn a_latest_build_that_cannot_be_downloaded_or_is_past_its_life_is_not_followed() {
        let installed = [35245];
        for latest in [
            Latest {
                downloadable: false,
                ..LATEST
            },
            Latest {
                end_of_life: true,
                ..LATEST
            },
        ] {
            let facts = Facts {
                latest: Some(latest),
                ..facts(&installed)
            };
            assert_eq!(step(&facts), Step::Nothing, "{latest:?}");
        }
        let none = Facts {
            latest: None,
            ..facts(&installed)
        };
        assert_eq!(step(&none), Step::Nothing);
    }

    #[test]
    fn a_first_server_with_no_build_yet_follows_too() {
        let fresh = Facts {
            selected: None,
            highest_run: None,
            ..facts(&[])
        };
        assert_eq!(step(&fresh), Step::Install(38435));
    }
}
