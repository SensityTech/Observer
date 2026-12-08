//! What the console of the latest start showed that points at a fault: every line FXServer prints
//! goes through the rules of `observer_fxserver::findings`, and what they find is counted here,
//! in memory, until the next start.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use observer_domain::findings::{
    ConsoleFinding, ConsoleFindings, ConsoleRule, FindingResource, FindingSeverity,
};
use observer_fxserver::console::{ConsoleHub, ConsoleLine, LineKind, plain};
use observer_fxserver::findings::{self, Hit};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// The findings kept apart; past it the rest are counted as cut.
const MAX_FINDINGS: usize = 2000;

type Key = (ConsoleRule, Option<String>, Option<String>);

#[derive(Debug, Clone)]
struct Entry {
    detail: Option<String>,
    count: u64,
    first_ms: i64,
    last_ms: i64,
    line: String,
}

/// What the console of a start said of Cfx.re's server list: it could not reach the server, which
/// FXServer says at each heartbeat but the first, and never says once it can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unlisted {
    pub generation: u32,
    pub first_ms: i64,
    pub last_ms: i64,
    pub count: u64,
}

/// The findings of one start.
#[derive(Debug, Default)]
pub(crate) struct Findings {
    generation: u32,
    entries: HashMap<Key, Entry>,
    truncated: bool,
}

impl Findings {
    fn take(&mut self, line: &ConsoleLine) {
        if !matches!(line.kind, LineKind::Stdout | LineKind::Stderr) {
            return;
        }
        // Any line of a new start ends the one before, faults or not.
        self.of_start(line.generation);
        let text = plain(&line.text);
        let Some(hit) = findings::read(&text) else {
            return;
        };
        self.add(hit, line.ts_ms, &text);
    }

    /// Starts over for the start `generation`, unless it is the one counted.
    fn of_start(&mut self, generation: u32) {
        if generation != self.generation {
            *self = Self {
                generation,
                ..Self::default()
            };
        }
    }

    fn add(&mut self, hit: Hit, at_ms: i64, text: &str) {
        let Hit {
            rule,
            resource,
            subject,
            detail,
        } = hit;
        let key = (rule, resource, subject);
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.count += 1;
            entry.last_ms = at_ms;
            entry.detail = detail;
            entry.line = findings::example(text);
            return;
        }
        if self.entries.len() >= MAX_FINDINGS {
            self.truncated = true;
            return;
        }
        self.entries.insert(
            key,
            Entry {
                detail,
                count: 1,
                first_ms: at_ms,
                last_ms: at_ms,
                line: findings::example(text),
            },
        );
    }

    /// An alert rule of the log channels, `rule`, matched a line of `resource` in `channel` during
    /// the start `generation`; a line of no resource is one of Observer's own.
    pub(crate) fn note_log_alert(
        &mut self,
        generation: u32,
        rule: &str,
        resource: Option<&str>,
        channel: &str,
        at_ms: i64,
    ) {
        self.of_start(generation);
        let hit = Hit {
            rule: ConsoleRule::LogAlert,
            resource: Some(
                resource
                    .filter(|resource| !resource.is_empty())
                    .unwrap_or("observer")
                    .to_owned(),
            ),
            subject: Some(rule.to_owned()),
            detail: Some(channel.to_owned()),
        };
        self.add(hit, at_ms, "");
    }

    /// Only while the latest such line says the list could not reach the server: a failure of this
    /// host to reach the list calls for nothing on the way in.
    fn unlisted(&self) -> Option<Unlisted> {
        let entry = self
            .entries
            .get(&(ConsoleRule::ListingUnreachable, None, None))
            .filter(|entry| entry.detail.as_deref().is_some_and(findings::unreached))?;
        Some(Unlisted {
            generation: self.generation,
            first_ms: entry.first_ms,
            last_ms: entry.last_ms,
            count: entry.count,
        })
    }

    pub(crate) fn snapshot(&self) -> ConsoleFindings {
        let at = |ms: i64| Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
        let mut findings: Vec<ConsoleFinding> = self
            .entries
            .iter()
            .map(|((rule, resource, subject), entry)| ConsoleFinding {
                rule: *rule,
                severity: rule.severity(),
                resource: resource.clone(),
                subject: subject.clone(),
                detail: entry.detail.clone(),
                count: entry.count,
                first_at: at(entry.first_ms),
                last_at: at(entry.last_ms),
                line: entry.line.clone(),
            })
            .collect();
        findings.sort_by(|a, b| {
            (
                a.severity,
                std::cmp::Reverse(a.count),
                a.rule,
                &a.resource,
                &a.subject,
            )
                .cmp(&(
                    b.severity,
                    std::cmp::Reverse(b.count),
                    b.rule,
                    &b.resource,
                    &b.subject,
                ))
        });
        let mut resources: HashMap<&str, FindingResource> = HashMap::new();
        for finding in &findings {
            let Some(resource) = finding.resource.as_deref() else {
                continue;
            };
            let row = resources.entry(resource).or_insert_with(|| FindingResource {
                resource: resource.to_owned(),
                errors: 0,
                warnings: 0,
                notices: 0,
            });
            match finding.severity {
                FindingSeverity::Error => row.errors += 1,
                FindingSeverity::Warning => row.warnings += 1,
                FindingSeverity::Notice => row.notices += 1,
            }
        }
        let mut resources: Vec<FindingResource> = resources.into_values().collect();
        resources.sort_by(|a, b| {
            (
                std::cmp::Reverse(a.errors),
                std::cmp::Reverse(a.warnings),
                &a.resource,
            )
                .cmp(&(
                    std::cmp::Reverse(b.errors),
                    std::cmp::Reverse(b.warnings),
                    &b.resource,
                ))
        });
        ConsoleFindings {
            generation: self.generation,
            findings,
            resources,
            truncated: self.truncated,
        }
    }
}

/// Reads every console line until `stop`, and tells `unlisted` what the start says of the server
/// list.
pub(crate) async fn follow(
    console: Arc<ConsoleHub>,
    findings: Arc<Mutex<Findings>>,
    unlisted: watch::Sender<Option<Unlisted>>,
    stop: CancellationToken,
) {
    let mut lines = console.follow();
    loop {
        let line = tokio::select! {
            () = stop.cancelled() => return,
            line = lines.recv() => line,
        };
        let now = {
            let mut findings = findings.lock().unwrap_or_else(PoisonError::into_inner);
            match line {
                Ok(line) => findings.take(&line),
                Err(RecvError::Lagged(_)) => findings.truncated = true,
                Err(RecvError::Closed) => return,
            }
            findings.unlisted()
        };
        unlisted.send_if_modified(|current| {
            let changed = *current != now;
            *current = now;
            changed
        });
    }
}

#[cfg(test)]
mod tests {
    use observer_fxserver::console::LineFlags;

    use super::*;

    fn line(generation: u32, ts_ms: i64, kind: LineKind, text: &str) -> ConsoleLine {
        ConsoleLine {
            seq: 1,
            ts_ms,
            generation,
            kind,
            actor: None,
            text: text.to_owned(),
            flags: LineFlags::default(),
        }
    }

    const T: i64 = 1_765_000_000_000;

    #[test]
    fn the_server_is_unlisted_only_while_the_list_says_it_could_not_reach_it() {
        let mut findings = Findings::default();
        let listing =
            |error: &str| format!("[ citizen-server-impl] Server list query returned an error: {error}");

        findings.take(&line(
            1,
            T,
            LineKind::Stdout,
            &listing("Couldn't resolve host name"),
        ));
        let outbound = findings.unlisted();
        findings.take(&line(
            1,
            T + 30_000,
            LineKind::Stdout,
            &listing(
                "Cfx failed to reach the server at 203.0.113.10:30120 - check if the sv_listingIpOverride",
            ),
        ));
        let inbound = findings.unlisted();

        assert_eq!(outbound, None);
        assert_eq!(
            inbound.map(|unlisted| (unlisted.generation, unlisted.count, unlisted.last_ms)),
            Some((1, 2, T + 30_000))
        );
    }

    #[test]
    fn the_lines_of_a_start_are_counted_by_rule_resource_and_subject_errors_first() {
        let mut findings = Findings::default();
        for (at, text) in [
            (
                T,
                "[      script:garage] SCRIPT ERROR: @garage/server/main.lua:88: attempt to index a nil value",
            ),
            (
                T + 1000,
                "[      script:garage] SCRIPT ERROR: @garage/server/main.lua:88: attempt to index a nil value",
            ),
            (
                T + 2000,
                "[      script:garage] SCRIPT ERROR: @garage/server/main.lua:12: bad argument",
            ),
            (T + 3000, "[ citizen-server-impl] Couldn't start resource bank."),
            (
                T + 4000,
                "[09:10:51] [error] [citizen-server-i] Command kick is already registered.",
            ),
            (
                T + 5000,
                "[09:10:51] [ warn] [citizen-server-i] SetPlayerCullingRadius is deprecated and has no effect.",
            ),
            (T + 6000, "[           resources] Started resource chat"),
        ] {
            findings.take(&line(3, at, LineKind::Stdout, text));
        }
        findings.take(&line(
            3,
            T + 7000,
            LineKind::Command,
            "Couldn't start resource typed",
        ));

        let snapshot = findings.snapshot();

        assert_eq!(snapshot.generation, 3);
        let rows: Vec<(ConsoleRule, Option<&str>, Option<&str>, u64)> = snapshot
            .findings
            .iter()
            .map(|finding| {
                (
                    finding.rule,
                    finding.resource.as_deref(),
                    finding.subject.as_deref(),
                    finding.count,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    ConsoleRule::ScriptError,
                    Some("garage"),
                    Some("server/main.lua:88"),
                    2
                ),
                (
                    ConsoleRule::ScriptError,
                    Some("garage"),
                    Some("server/main.lua:12"),
                    1
                ),
                (ConsoleRule::ResourceStartFailed, Some("bank"), None, 1),
                (ConsoleRule::CommandTaken, None, Some("kick"), 1),
                (
                    ConsoleRule::DeprecatedNative,
                    None,
                    Some("SetPlayerCullingRadius"),
                    1
                ),
            ]
        );
        let first = &snapshot.findings[0];
        assert_eq!(
            (first.first_at.as_millisecond(), first.last_at.as_millisecond()),
            (T, T + 1000)
        );
        assert!(first.line.contains("main.lua:88"));
        let resources: Vec<(&str, u32, u32)> = snapshot
            .resources
            .iter()
            .map(|row| (row.resource.as_str(), row.errors, row.warnings))
            .collect();
        assert_eq!(resources, [("garage", 2, 0), ("bank", 1, 0)]);
    }

    #[test]
    fn a_new_start_forgets_the_findings_of_the_one_before_and_a_full_list_says_so() {
        let mut findings = Findings::default();
        findings.take(&line(
            1,
            T,
            LineKind::Stdout,
            "[ citizen-server-impl] Couldn't start resource bank.",
        ));
        findings.take(&line(
            2,
            T,
            LineKind::Stdout,
            "[ citizen-server-impl] Couldn't start resource shop.",
        ));

        let snapshot = findings.snapshot();
        assert_eq!(snapshot.generation, 2);
        assert_eq!(snapshot.findings.len(), 1);
        assert_eq!(snapshot.findings[0].resource.as_deref(), Some("shop"));

        for index in 0..=MAX_FINDINGS {
            findings.take(&line(
                2,
                T,
                LineKind::Stdout,
                &format!("[09:10:51] [error] [citizen-server-i] Command c{index} is already registered."),
            ));
        }
        let full = findings.snapshot();
        assert_eq!(full.findings.len(), MAX_FINDINGS);
        assert!(full.truncated);
    }

    #[test]
    fn a_start_without_a_fault_is_the_start_shown_and_leaves_the_one_before_behind() {
        let mut findings = Findings::default();
        findings.take(&line(
            1,
            T,
            LineKind::Stdout,
            "[ citizen-server-impl] Couldn't start resource bank.",
        ));
        findings.take(&line(
            2,
            T + 60_000,
            LineKind::Stdout,
            "[           resources] Started resource chat",
        ));

        let snapshot = findings.snapshot();

        assert_eq!(snapshot.generation, 2);
        assert_eq!(snapshot.findings, []);
        assert_eq!(snapshot.resources, []);
    }

    #[test]
    fn a_log_alert_counts_in_the_start_under_way_even_before_any_console_finding() {
        let mut findings = Findings::default();

        findings.note_log_alert(3, "Aimbot", Some("sensity"), "anticheat", T);
        findings.note_log_alert(3, "Aimbot", None, "observer.bans", T + 1);
        findings.note_log_alert(3, "Aimbot", Some("sensity"), "anticheat", T + 2);

        let snapshot = findings.snapshot();
        assert_eq!(
            snapshot.generation, 3,
            "the page shows them for the start under way"
        );
        let counted: Vec<(Option<&str>, u64)> = snapshot
            .findings
            .iter()
            .map(|finding| (finding.resource.as_deref(), finding.count))
            .collect();
        assert_eq!(counted, [(Some("sensity"), 2), (Some("observer"), 1)]);
        assert!(snapshot.findings.iter().all(|finding| finding.line.is_empty()));

        findings.note_log_alert(4, "Aimbot", Some("sensity"), "anticheat", T + 3);
        assert_eq!(
            findings.snapshot().findings.len(),
            1,
            "a new start forgets the one before"
        );
    }
}
