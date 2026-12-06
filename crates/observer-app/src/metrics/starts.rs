//! The starts whose times are kept, and one set beside another: which resources took longer, which
//! are new and which are gone.

use std::collections::HashMap;

use jiff::Timestamp;
use observer_domain::metrics::{
    StartBefore, StartComparison, StartKind, StartResource, StartRow, StartSummary,
};
use observer_store::metrics::starts::{StoredStart, StoredTime};

pub(super) fn summary(start: StoredStart) -> StartSummary {
    let took_ms = start
        .spawned_ms
        .zip(start.ready_ms)
        .and_then(|(spawned, ready)| u64::try_from(ready - spawned).ok());
    StartSummary {
        id: start.id,
        started_at: Timestamp::from_millisecond(start.started_ms).unwrap_or(Timestamp::UNIX_EPOCH),
        took_ms,
        build: start.build,
        kind: match start.start_cause.as_str() {
            "restart" => StartKind::Restart,
            "recovery" => StartKind::Recovery,
            _ => StartKind::Requested,
        },
        started: start.started,
        failed: start.failed,
        timed_ms: start.timed_ms,
        slowest: start.slowest.map(|(resource, ms)| StartResource { resource, ms }),
        cut: start.cut,
    }
}

/// A start's resources set beside `before`'s, matched by name whatever its case.
pub(super) fn compare(
    start: StartSummary,
    times: Vec<StoredTime>,
    against: Option<(StartSummary, Vec<StoredTime>)>,
) -> StartComparison {
    let (against, before) = match against {
        Some((summary, times)) => (Some(summary), Some(times)),
        None => (None, None),
    };
    let mut earlier: HashMap<String, Option<u64>> = before
        .unwrap_or_default()
        .into_iter()
        .map(|time| (time.resource.to_ascii_lowercase(), time.ms))
        .collect();
    let compared = against.is_some();
    let resources = times
        .into_iter()
        .map(|time| {
            let then = earlier.remove(&time.resource.to_ascii_lowercase());
            let before = compared.then_some(match then {
                Some(Some(_)) => StartBefore::Started,
                Some(None) => StartBefore::Failed,
                None => StartBefore::Absent,
            });
            let before_ms = then.flatten();
            let delta_ms = time.ms.zip(before_ms).map(|(now, then)| {
                i64::try_from(now).unwrap_or(i64::MAX) - i64::try_from(then).unwrap_or(i64::MAX)
            });
            StartRow {
                resource: time.resource,
                ms: time.ms,
                before,
                before_ms,
                delta_ms,
            }
        })
        .collect();
    let mut gone: Vec<String> = earlier
        .into_iter()
        .filter(|(_, ms)| ms.is_some())
        .map(|(resource, _)| resource)
        .collect();
    gone.sort();
    StartComparison {
        start,
        against,
        resources,
        gone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(id: i64, cause: &str) -> StoredStart {
        StoredStart {
            id,
            started_ms: 1_761_642_000_000,
            spawned_ms: Some(1_761_642_002_000),
            ready_ms: Some(1_761_642_032_500),
            build: Some(35245),
            start_cause: cause.to_owned(),
            started: 3,
            failed: 1,
            timed_ms: 10_500,
            slowest: Some(("garage".to_owned(), 9000)),
            cut: false,
        }
    }

    fn time(resource: &str, ms: Option<u64>) -> StoredTime {
        StoredTime {
            resource: resource.to_owned(),
            ms,
        }
    }

    #[test]
    fn a_start_reads_how_long_fxserver_took_from_its_spawn_to_ready() {
        let summary = summary(stored(4, "recovery"));

        assert_eq!(summary.took_ms, Some(30_500));
        assert_eq!(summary.kind, StartKind::Recovery);
        assert_eq!(summary.started_at.as_millisecond(), 1_761_642_000_000);
        assert_eq!(
            summary.slowest,
            Some(StartResource {
                resource: "garage".to_owned(),
                ms: 9000
            })
        );
        let unready = StoredStart {
            ready_ms: None,
            ..stored(5, "restart")
        };
        assert_eq!(super::summary(unready).took_ms, None);
    }

    #[test]
    fn each_resource_is_set_beside_its_time_in_the_other_start_and_the_gone_ones_are_listed() {
        let now = vec![
            time("chat", Some(300)),
            time("Garage", Some(9000)),
            time("newhud", Some(800)),
            time("bank", Some(400)),
            time("broken", None),
        ];
        let before = vec![
            time("garage", Some(1200)),
            time("chat", Some(320)),
            time("bank", None),
            time("oldmap", Some(50)),
            time("neverup", None),
        ];

        let comparison = compare(
            summary(stored(5, "restart")),
            now,
            Some((summary(stored(4, "restart")), before)),
        );

        let rows: Vec<(&str, Option<StartBefore>, Option<i64>)> = comparison
            .resources
            .iter()
            .map(|row| (row.resource.as_str(), row.before, row.delta_ms))
            .collect();
        assert_eq!(
            rows,
            [
                ("chat", Some(StartBefore::Started), Some(-20)),
                ("Garage", Some(StartBefore::Started), Some(7800)),
                ("newhud", Some(StartBefore::Absent), None),
                ("bank", Some(StartBefore::Failed), None),
                ("broken", Some(StartBefore::Absent), None),
            ]
        );
        assert_eq!(comparison.resources[1].before_ms, Some(1200));
        assert_eq!(comparison.gone, ["oldmap"], "one that never started is not gone");
        assert_eq!(comparison.against.map(|against| against.id), Some(4));
    }

    #[test]
    fn a_start_with_nothing_to_compare_with_says_nothing_of_before() {
        let comparison = compare(
            summary(stored(1, "requested")),
            vec![time("chat", Some(300))],
            None,
        );

        assert_eq!(comparison.resources[0].before, None);
        assert_eq!(comparison.resources[0].delta_ms, None);
        assert_eq!(comparison.gone, Vec::<String>::new());
    }
}
