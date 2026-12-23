use observer_domain::schedule::{DEFAULT_WARNINGS, ScheduleSettings};

const GIB: u64 = 1024 * 1024 * 1024;

use super::*;

fn ts(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn fixed(zone: &str, times: &[&str]) -> Settings {
    Settings {
        stored: ScheduleSettings {
            enabled: true,
            times: times.iter().map(|&time| time.to_owned()).collect(),
            skip_after_start: 0,
            ..ScheduleSettings::default()
        },
        version: Some(1),
        zone: TimeZone::get(zone).unwrap(),
        zone_name: zone.to_owned(),
        memory_settled: MEMORY_SETTLED,
        memory_lead: MEMORY_LEAD,
    }
}

fn paris(times: &[&str]) -> Settings {
    fixed("Europe/Paris", times)
}

fn interval(minutes: u32) -> Settings {
    let mut settings = paris(&[]);
    settings.stored.mode = ScheduleMode::Interval;
    settings.stored.interval_minutes = minutes;
    settings
}

fn view(state: ServerState, generation: u32, started_at: Option<&str>) -> ServerView {
    ServerView {
        state,
        generation,
        started_at: started_at.map(ts),
        players: None,
    }
}

fn scheduled(at: &str, seconds_remaining: u64) -> BridgeEvent {
    BridgeEvent::RestartScheduled {
        at: ts(at).as_millisecond(),
        seconds_remaining,
        reason: RestartSource::Schedule,
        message: None,
    }
}

/// The engine as the driver runs it, without the 30-second cap: a step at each deadline.
struct Sim {
    state: State,
    settings: Settings,
    now: Timestamp,
}

impl Sim {
    fn new(settings: Settings, now: &str) -> Self {
        Self::restored(settings, now, SchedulePlan::default())
    }

    fn restored(settings: Settings, now: &str, plan: SchedulePlan) -> Self {
        Self {
            state: State::restored(plan),
            settings,
            now: ts(now),
        }
    }

    /// A server online since `started_at`, as generation 1.
    fn running(settings: Settings, started_at: &str, now: &str) -> Self {
        let mut sim = Self::new(settings, now);
        sim.send(Input::Server(view(ServerState::Online, 1, Some(started_at))));
        sim
    }

    fn send(&mut self, input: Input) -> Vec<Effect> {
        let (state, effects) = step(self.state.clone(), &self.settings, input, self.now);
        self.state = state;
        if let Some(deadline) = deadline(&self.state, &self.settings, self.now) {
            assert!(deadline > self.now, "a deadline at or before now loops");
        }
        effects
    }

    fn at(&mut self, now: &str, input: Input) -> Vec<Effect> {
        self.now = ts(now);
        self.send(input)
    }

    fn tick(&mut self, now: &str) -> Vec<Effect> {
        self.at(now, Input::Tick)
    }

    fn server(
        &mut self,
        now: &str,
        state: ServerState,
        generation: u32,
        started_at: Option<&str>,
    ) -> Vec<Effect> {
        self.at(now, Input::Server(view(state, generation, started_at)))
    }

    /// Steps at every deadline up to `until`, then at `until`.
    fn run_until(&mut self, until: &str) -> Vec<(Timestamp, Effect)> {
        let until = ts(until);
        let mut seen = Vec::new();
        while let Some(next) = deadline(&self.state, &self.settings, self.now).filter(|next| *next <= until) {
            self.now = next;
            seen.extend(self.send(Input::Tick).into_iter().map(|effect| (next, effect)));
        }
        self.now = until;
        seen.extend(self.send(Input::Tick).into_iter().map(|effect| (until, effect)));
        seen
    }

    fn next(&self) -> Option<Timestamp> {
        self.state.armed.as_ref().map(|target| target.at)
    }

    fn status(&self) -> ScheduleStatus {
        status(&self.state, &self.settings, self.now)
    }
}

fn restarts(log: &[(Timestamp, Effect)]) -> Vec<Timestamp> {
    log.iter()
        .filter_map(|(now, effect)| matches!(effect, Effect::Restart(_)).then_some(*now))
        .collect()
}

fn announcements(log: &[(Timestamp, Effect)]) -> Vec<(Timestamp, BridgeEvent)> {
    log.iter()
        .filter_map(|(now, effect)| match effect {
            Effect::Announce(event) => Some((*now, event.clone())),
            _ => None,
        })
        .collect()
}

fn events(effects: &[Effect]) -> Vec<BridgeEvent> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Announce(event) => Some(event.clone()),
            _ => None,
        })
        .collect()
}

fn missed(effects: &[Effect]) -> Vec<Miss> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Missed { reason, .. } => Some(*reason),
            _ => None,
        })
        .collect()
}

fn refusal(effects: &[Effect]) -> Option<ErrorCode> {
    match effects {
        [Effect::Refused(error)] => Some(error.code),
        _ => None,
    }
}

fn persisted(effects: &[Effect]) -> bool {
    effects.contains(&Effect::Persist)
}

fn occurrences(settings: &Settings, after: &str, count: usize) -> Vec<Timestamp> {
    fixed_occurrences(&settings.stored.times, &settings.zone, ts(after), count)
        .into_iter()
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn a_time_in_the_hour_the_clock_skips_fires_after_the_gap_with_its_warning_half_an_hour_before() {
    let mut sim = Sim::running(paris(&["02:30"]), "2026-03-28T20:00:00Z", "2026-03-28T22:00:00Z");

    let log = sim.run_until("2026-03-29T02:00:00Z");

    assert_eq!(restarts(&log), [ts("2026-03-29T01:30:00Z")]);
    assert_eq!(
        announcements(&log)[0],
        (
            ts("2026-03-29T01:00:00Z"),
            scheduled("2026-03-29T01:30:00Z", 1800)
        )
    );
    assert_eq!(announcements(&log).len(), DEFAULT_WARNINGS.len());
}

#[test]
fn two_times_the_clock_change_puts_on_one_instant_fire_once() {
    let mut sim = Sim::running(
        paris(&["02:30", "03:30"]),
        "2026-03-28T20:00:00Z",
        "2026-03-28T22:00:00Z",
    );

    let log = sim.run_until("2026-03-29T12:00:00Z");

    assert_eq!(restarts(&log), [ts("2026-03-29T01:30:00Z")]);
    assert_eq!(sim.next(), Some(ts("2026-03-30T00:30:00Z")));
}

#[test]
fn a_time_the_clock_change_moves_next_to_another_is_dropped_that_day() {
    for (times, kept) in [
        (["02:10", "03:00"], "2026-03-29T01:00:00Z"),
        (["02:01", "03:00"], "2026-03-29T01:00:00Z"),
        (["02:30", "03:45"], "2026-03-29T01:45:00Z"),
    ] {
        let settings = paris(&times);
        assert_eq!(settings.stored.issues(), [], "{times:?} are valid");
        let mut sim = Sim::running(settings, "2026-03-28T20:00:00Z", "2026-03-28T22:00:00Z");
        let listed: Vec<Timestamp> = sim.status().upcoming.iter().map(|each| each.at).collect();

        let first = sim.run_until("2026-03-29T01:00:30Z");
        sim.server(
            "2026-03-29T01:00:35Z",
            ServerState::Starting,
            2,
            Some("2026-03-29T01:00:35Z"),
        );
        sim.server(
            "2026-03-29T01:01:00Z",
            ServerState::Online,
            2,
            Some("2026-03-29T01:00:35Z"),
        );
        let rest = sim.run_until("2026-03-29T12:00:00Z");

        assert_eq!(
            [restarts(&first), restarts(&rest)].concat(),
            [ts(kept)],
            "{times:?}"
        );
        assert_eq!(listed[0], ts(kept), "{times:?}");
        assert!(listed[1] > ts("2026-03-29T12:00:00Z"), "{times:?}: {listed:?}");
    }
    assert_eq!(
        occurrences(&paris(&["02:10", "03:00"]), "2026-03-29T12:00:00Z", 2),
        [ts("2026-03-30T00:10:00Z"), ts("2026-03-30T01:00:00Z")],
        "both are back the next day"
    );
}

#[test]
fn the_day_the_clock_goes_forward_is_23_hours_long() {
    let at_four = occurrences(&paris(&["04:00"]), "2026-03-28T00:00:00Z", 2);

    assert_eq!(at_four, [ts("2026-03-28T03:00:00Z"), ts("2026-03-29T02:00:00Z")]);
    assert_eq!(
        at_four[1].duration_since(at_four[0]),
        SignedDuration::from_hours(23)
    );
}

#[test]
fn a_time_in_the_hour_the_clock_repeats_fires_on_its_first_pass_only() {
    let mut sim = Sim::running(paris(&["02:30"]), "2026-10-24T20:00:00Z", "2026-10-24T21:00:00Z");

    let log = sim.run_until("2026-10-25T12:00:00Z");

    assert_eq!(restarts(&log), [ts("2026-10-25T00:30:00Z")]);
    assert_eq!(sim.next(), Some(ts("2026-10-26T01:30:00Z")));
}

#[test]
fn the_day_the_clock_goes_back_is_25_hours_long() {
    let at_four = occurrences(&paris(&["04:00"]), "2026-10-24T00:00:00Z", 2);

    assert_eq!(at_four, [ts("2026-10-24T02:00:00Z"), ts("2026-10-25T03:00:00Z")]);
    assert_eq!(
        at_four[1].duration_since(at_four[0]),
        SignedDuration::from_hours(25)
    );
}

#[test]
fn other_zones_follow_their_own_clock_changes() {
    let new_york = fixed("America/New_York", &["02:30", "13:30"]);
    let new_york_fall = fixed("America/New_York", &["01:30"]);
    let lord_howe = fixed("Australia/Lord_Howe", &["02:15"]);

    assert_eq!(
        occurrences(&new_york, "2026-03-08T05:00:00Z", 1),
        [ts("2026-03-08T07:30:00Z")]
    );
    assert_eq!(
        occurrences(&new_york_fall, "2026-11-01T04:00:00Z", 2),
        [ts("2026-11-01T05:30:00Z"), ts("2026-11-02T06:30:00Z")]
    );
    assert_eq!(
        occurrences(&lord_howe, "2026-10-03T00:00:00Z", 1),
        [ts("2026-10-03T15:45:00Z")],
        "02:15 falls in a half-hour gap and happens at 02:45 +11:00"
    );
    assert_eq!(
        occurrences(&fixed("Asia/Kolkata", &["04:00"]), "2026-10-28T00:00:00Z", 1),
        [ts("2026-10-28T22:30:00Z")]
    );
    assert_eq!(
        occurrences(&fixed("UTC", &["04:00"]), "2026-10-28T00:00:00Z", 1),
        [ts("2026-10-28T04:00:00Z")]
    );
}

#[test]
fn an_interval_counts_real_hours_across_both_clock_changes() {
    let spring = Sim::running(interval(360), "2026-03-28T23:00:00Z", "2026-03-28T23:00:01Z");
    let autumn = Sim::running(interval(360), "2026-10-24T22:00:00Z", "2026-10-24T22:00:01Z");

    assert_eq!(spring.next(), Some(ts("2026-03-29T05:00:00Z")), "07:00 CEST");
    assert_eq!(autumn.next(), Some(ts("2026-10-25T04:00:00Z")), "05:00 CET");
}

#[test]
fn a_crash_recovery_starts_the_interval_over() {
    let mut sim = Sim::running(interval(360), "2026-10-28T00:00:00Z", "2026-10-28T00:00:01Z");

    sim.server("2026-10-28T03:00:00Z", ServerState::Crashed, 1, None);
    let crashed = sim.next();
    sim.server(
        "2026-10-28T03:00:05Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T03:00:05Z"),
    );
    sim.server(
        "2026-10-28T03:00:20Z",
        ServerState::Online,
        2,
        Some("2026-10-28T03:00:05Z"),
    );

    assert_eq!(crashed, None, "no run, no occurrence");
    assert_eq!(sim.next(), Some(ts("2026-10-28T09:00:05Z")));
}

#[test]
fn an_interval_has_nothing_ahead_while_the_server_is_stopped() {
    let mut sim = Sim::new(interval(360), "2026-10-28T00:00:00Z");
    sim.send(Input::Server(view(ServerState::Stopped, 0, None)));

    let log = sim.run_until("2026-10-30T00:00:00Z");

    assert!(log.is_empty(), "{log:?}");
    assert_eq!(sim.next(), None);
    assert_eq!(sim.status().upcoming, []);
}

#[test]
fn a_skip_of_an_interval_occurrence_is_dropped_by_a_new_run() {
    let mut sim = Sim::running(interval(360), "2026-10-28T00:00:00Z", "2026-10-28T01:00:00Z");
    sim.send(Input::Skip { by: "ada".to_owned() });
    assert!(sim.state.plan.skip.is_some());

    sim.server(
        "2026-10-28T02:00:00Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T02:00:00Z"),
    );
    let effects = sim.server(
        "2026-10-28T02:00:10Z",
        ServerState::Online,
        2,
        Some("2026-10-28T02:00:00Z"),
    );

    assert_eq!(sim.state.plan.skip, None);
    assert!(
        !persisted(&effects),
        "the drop was written with the step that saw the run"
    );
    assert_eq!(sim.next(), Some(ts("2026-10-28T08:00:00Z")));
}

#[test]
fn a_clock_jumping_two_minutes_past_the_time_fires_at_once() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:59:30Z");

    let effects = sim.tick("2026-10-28T03:02:00Z");

    assert!(
        matches!(effects.as_slice(), [Effect::Restart(target), Effect::Persist] if target.at == ts("2026-10-28T03:00:00Z")),
        "{effects:?}"
    );
}

#[test]
fn a_clock_jumping_ten_minutes_past_the_time_misses_it_and_arms_the_next() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:59:30Z",
    );

    let effects = sim.tick("2026-10-28T03:10:00Z");

    assert_eq!(
        missed(&effects),
        [Miss::Late {
            by: SignedDuration::from_mins(10)
        }]
    );
    assert!(!effects.iter().any(|effect| matches!(effect, Effect::Restart(_))));
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
}

fn restarted_at(effects: &[Effect]) -> Vec<Timestamp> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Restart(target) => Some(target.at),
            _ => None,
        })
        .collect()
}

fn missed_at(effects: &[Effect]) -> Vec<Timestamp> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Missed { target, .. } => Some(target.at),
            _ => None,
        })
        .collect()
}

#[test]
fn a_late_wake_misses_each_time_it_passed_and_fires_the_last_one_still_within_grace() {
    let mut sim = Sim::running(
        paris(&["04:00", "04:30", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:20:00Z",
    );
    let mut long = Sim::running(
        paris(&["04:00", "04:30", "05:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:20:00Z",
    );

    let wake = sim.tick("2026-10-28T03:33:00Z");
    let long_wake = long.tick("2026-10-28T04:10:00Z");

    assert_eq!(missed_at(&wake), [ts("2026-10-28T03:00:00Z")]);
    assert_eq!(
        restarted_at(&wake),
        [ts("2026-10-28T03:30:00Z")],
        "3 minutes late"
    );
    assert_eq!(
        missed_at(&long_wake),
        [
            ts("2026-10-28T03:00:00Z"),
            ts("2026-10-28T03:30:00Z"),
            ts("2026-10-28T04:00:00Z"),
        ]
    );
    assert_eq!(restarted_at(&long_wake), []);
    assert_eq!(long.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_missed_one_off_leaves_the_schedules_restart_due_within_grace_to_fire() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:40:00Z",
    );
    sim.send(Input::OneOff {
        at: ts("2026-10-28T02:50:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });
    sim.tick("2026-10-28T02:45:00Z");

    let wake = sim.tick("2026-10-28T03:02:00Z");

    assert_eq!(missed_at(&wake), [ts("2026-10-28T02:50:00Z")]);
    assert_eq!(restarted_at(&wake), [ts("2026-10-28T03:00:00Z")]);
}

#[test]
fn times_that_passed_before_observer_started_or_a_settings_change_added_are_not_owed() {
    let plan = SchedulePlan {
        settled: Some(ts("2026-10-27T15:00:00Z")),
        ..SchedulePlan::default()
    };
    let mut restarted = Sim::restored(paris(&["04:00", "16:00"]), "2026-10-28T03:02:00Z", plan);
    let mut added = Sim::running(paris(&["16:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:59:50Z");
    added.settings.stored.times = vec!["04:00".to_owned(), "16:00".to_owned()];

    let first = restarted.server(
        "2026-10-28T03:02:00Z",
        ServerState::Online,
        1,
        Some("2026-10-27T20:00:00Z"),
    );
    let change = added.at("2026-10-28T03:00:10Z", Input::Settings { by: "ada".to_owned() });

    assert_eq!((missed_at(&first), restarted_at(&first)), (vec![], vec![]));
    assert_eq!((missed_at(&change), restarted_at(&change)), (vec![], vec![]));
    assert_eq!(added.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_clock_set_back_after_the_restart_replays_nothing() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:00:00Z");
    let first = sim.run_until("2026-10-28T03:00:30Z");

    sim.now = ts("2026-10-28T02:40:00Z");
    let again = sim.run_until("2026-10-28T03:30:00Z");

    assert_eq!(restarts(&first).len(), 1);
    assert_eq!(again, []);
    assert_eq!(sim.next(), Some(ts("2026-10-29T03:00:00Z")));
}

#[test]
fn a_clock_set_back_before_the_restart_sends_no_tier_twice_and_fires_once() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:20:00Z");
    let before = sim.run_until("2026-10-28T02:55:30Z");

    sim.now = ts("2026-10-28T02:35:00Z");
    let after = sim.run_until("2026-10-28T03:05:00Z");

    let tiers = |log: &[(Timestamp, Effect)]| -> Vec<u64> {
        announcements(log)
            .into_iter()
            .map(|(_, event)| match event {
                BridgeEvent::RestartScheduled {
                    seconds_remaining, ..
                } => seconds_remaining,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(tiers(&before), [1800, 900, 600, 300]);
    assert_eq!(tiers(&after), [240, 180, 120, 60]);
    assert_eq!(restarts(&after), [ts("2026-10-28T03:00:00Z")]);
}

#[test]
fn a_wake_three_minutes_before_sends_only_the_nearest_tier() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:20:00Z");
    sim.tick("2026-10-28T02:20:00Z");

    let wake = sim.tick("2026-10-28T02:57:00Z");
    let next = sim.tick("2026-10-28T02:58:00Z");

    assert_eq!(events(&wake), [scheduled("2026-10-28T03:00:00Z", 180)]);
    assert_eq!(events(&next), [scheduled("2026-10-28T03:00:00Z", 120)]);
}

#[test]
fn a_wake_thirty_seconds_before_says_thirty() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:20:00Z");

    let wake = sim.tick("2026-10-28T02:59:30Z");

    assert_eq!(events(&wake), [scheduled("2026-10-28T03:00:00Z", 30)]);
}

#[test]
fn a_one_off_seven_minutes_ahead_is_announced_at_once_with_the_time_left() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");

    let effects = sim.send(Input::OneOff {
        at: ts("2026-10-28T09:07:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    assert_eq!(
        events(&effects),
        [BridgeEvent::RestartScheduled {
            at: ts("2026-10-28T09:07:00Z").as_millisecond(),
            seconds_remaining: 420,
            reason: RestartSource::OneOff,
            message: None,
        }]
    );
    assert!(persisted(&effects));
}

#[test]
fn a_one_off_planned_in_minutes_warns_once_per_tier_whatever_the_milliseconds() {
    for (planned, count, expected) in [
        ("2026-10-28T17:45:22.630Z", 1, vec![60]),
        ("2026-10-28T17:45:22.300Z", 1, vec![60]),
        ("2026-10-28T17:45:22.700Z", 5, vec![300, 240, 180, 120, 60]),
    ] {
        let mut sim = Sim::running(paris(&[]), "2026-10-28T17:00:00Z", planned);
        let request = OneOffRequest {
            in_minutes: Some(count),
            at: None,
            replace_next: None,
            message: None,
        };
        let at = resolve_one_off(&request, None, &sim.settings.zone, sim.now).unwrap();
        let mut log: Vec<(Timestamp, Effect)> = sim
            .send(Input::OneOff {
                at,
                replace_next: None,
                message: None,
                by: "ada".to_owned(),
            })
            .into_iter()
            .map(|effect| (ts(planned), effect))
            .collect();
        log.extend(sim.run_until(&(at - SignedDuration::from_secs(1)).to_string()));

        let seconds: Vec<u64> = announcements(&log)
            .into_iter()
            .filter_map(|(_, event)| match event {
                BridgeEvent::RestartScheduled {
                    seconds_remaining, ..
                } => Some(seconds_remaining),
                _ => None,
            })
            .collect();
        assert_eq!(seconds, expected, "planned at {planned} for {count} min");
    }
}

#[test]
fn warnings_wait_for_the_bridge_then_send_the_nearest_only() {
    let mut sim = Sim::new(paris(&["04:00"]), "2026-10-28T02:40:00Z");
    sim.server(
        "2026-10-28T02:40:00Z",
        ServerState::Starting,
        1,
        Some("2026-10-28T02:40:00Z"),
    );
    let starting = sim.run_until("2026-10-28T02:52:00Z");

    let online = sim.server(
        "2026-10-28T02:52:00Z",
        ServerState::Online,
        1,
        Some("2026-10-28T02:40:00Z"),
    );

    assert_eq!(announcements(&starting), []);
    assert_eq!(events(&online), [scheduled("2026-10-28T03:00:00Z", 480)]);
}

#[test]
fn a_stopped_or_crash_looping_server_is_never_restarted_and_nothing_is_audited() {
    for state in [ServerState::Stopped, ServerState::CrashLoop] {
        let mut sim = Sim::new(paris(&["04:00"]), "2026-10-28T02:00:00Z");
        sim.server("2026-10-28T02:00:00Z", state, 3, None);

        let log = sim.run_until("2026-10-28T04:00:00Z");

        assert_eq!(log, [(ts("2026-10-28T03:00:00Z"), Effect::Persist)], "{state:?}");
        assert_eq!(sim.next(), Some(ts("2026-10-29T03:00:00Z")));
    }
}

#[test]
fn a_server_busy_at_the_time_misses_the_restart() {
    for state in [
        ServerState::Starting,
        ServerState::Stopping,
        ServerState::Hung,
        ServerState::Crashed,
    ] {
        let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:00:00Z");
        let started = (state != ServerState::Crashed).then_some("2026-10-27T20:00:00Z");
        sim.server("2026-10-28T02:59:50Z", state, 1, started);

        let log = sim.run_until("2026-10-28T03:01:00Z");

        let effects: Vec<Effect> = log.into_iter().map(|(_, effect)| effect).collect();
        assert_eq!(
            missed(&effects),
            [Miss::ServerBusy { state: Some(state) }],
            "{state:?}"
        );
        assert!(!effects.iter().any(|effect| matches!(effect, Effect::Restart(_))));
    }
}

#[test]
fn a_restart_the_supervisor_refuses_is_missed_with_its_reason() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:59:00Z");
    let fired = sim.run_until("2026-10-28T03:00:00Z");
    assert_eq!(restarts(&fired), [ts("2026-10-28T03:00:00Z")]);

    let refused = sim.send(Input::RestartRefused {
        reason: Miss::LaunchInvalid,
    });

    assert_eq!(missed(&refused), [Miss::LaunchInvalid]);
    assert_eq!(
        events(&refused),
        [BridgeEvent::RestartSkipped {
            at: ts("2026-10-28T03:00:00Z").as_millisecond(),
            by: OBSERVER.to_owned(),
            reason: RestartSource::Schedule,
        }],
        "resources that heard of it learn it will not happen"
    );
    assert_eq!(sim.next(), Some(ts("2026-10-29T03:00:00Z")));
}

fn recent_start(window: u32) -> Settings {
    let mut settings = paris(&["04:00", "16:00"]);
    settings.stored.skip_after_start = window;
    settings
}

#[test]
fn a_start_by_hand_shortly_before_a_fixed_time_skips_it() {
    let mut sim = Sim::new(recent_start(120), "2026-10-28T02:50:00Z");

    let started = sim.server(
        "2026-10-28T02:50:00Z",
        ServerState::Starting,
        1,
        Some("2026-10-28T02:50:00Z"),
    );
    sim.server(
        "2026-10-28T02:50:20Z",
        ServerState::Online,
        1,
        Some("2026-10-28T02:50:00Z"),
    );
    let status = sim.status();
    let log = sim.run_until("2026-10-28T04:00:00Z");

    assert_eq!(
        started,
        [Effect::AutoSkipped {
            at: ts("2026-10-28T03:00:00Z"),
            occurrence: ts("2026-10-28T03:00:00Z"),
            started_at: ts("2026-10-28T02:50:00Z"),
        }]
    );
    assert_eq!(
        status.upcoming[0].skipped,
        Some(Skipped::RecentStart {
            started_at: ts("2026-10-28T02:50:00Z")
        })
    );
    assert_eq!(restarts(&log), []);
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
    assert_eq!(sim.state.plan.settled, Some(ts("2026-10-28T03:00:00Z")));
}

#[test]
fn the_window_after_a_start_is_the_setting() {
    let skipped = |window: u32, started_at: &str| {
        let mut sim = Sim::new(recent_start(window), started_at);
        let effects = sim.server(started_at, ServerState::Starting, 1, Some(started_at));
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::AutoSkipped { .. }))
    };

    assert!(
        !skipped(120, "2026-10-28T00:30:00Z"),
        "01:30, two and a half hours before"
    );
    assert!(
        skipped(120, "2026-10-28T01:30:00Z"),
        "02:30, an hour and a half before"
    );
    assert!(!skipped(60, "2026-10-28T01:30:00Z"));
    assert!(!skipped(0, "2026-10-28T02:50:00Z"), "0 turns the rule off");
}

#[test]
fn the_schedules_own_restart_never_skips_the_next_time() {
    let mut settings = paris(&["04:00", "04:30"]);
    settings.stored.skip_after_start = 120;
    let mut sim = Sim::running(settings, "2026-10-27T20:00:00Z", "2026-10-28T02:59:00Z");
    sim.run_until("2026-10-28T03:00:00Z");

    sim.server(
        "2026-10-28T03:00:05Z",
        ServerState::Stopping,
        1,
        Some("2026-10-27T20:00:00Z"),
    );
    let started = sim.server(
        "2026-10-28T03:00:20Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T03:00:20Z"),
    );
    sim.server(
        "2026-10-28T03:00:40Z",
        ServerState::Online,
        2,
        Some("2026-10-28T03:00:20Z"),
    );
    let log = sim.run_until("2026-10-28T03:31:00Z");

    assert!(
        !started
            .iter()
            .any(|effect| matches!(effect, Effect::AutoSkipped { .. }))
    );
    assert_eq!(restarts(&log), [ts("2026-10-28T03:30:00Z")]);
}

#[test]
fn a_start_by_hand_after_a_scheduled_restart_that_ended_stopped_skips_the_next_time() {
    // A stop overtook the restart during its notice; or the restart's start failed, after the
    // supervisor counted a new generation.
    for stopped_generation in [1, 2] {
        let mut sim = Sim::running(recent_start(120), "2026-10-27T20:00:00Z", "2026-10-28T02:59:00Z");
        let fired = sim.run_until("2026-10-28T03:00:00Z");
        sim.server(
            "2026-10-28T03:00:01Z",
            ServerState::Stopping,
            1,
            Some("2026-10-27T20:00:00Z"),
        );
        sim.server(
            "2026-10-28T03:00:20Z",
            ServerState::Stopped,
            stopped_generation,
            None,
        );
        sim.run_until("2026-10-28T14:50:00Z");

        let started = sim.server(
            "2026-10-28T14:50:00Z",
            ServerState::Starting,
            stopped_generation + 1,
            Some("2026-10-28T14:50:00Z"),
        );

        assert_eq!(restarts(&fired), [ts("2026-10-28T03:00:00Z")]);
        assert_eq!(
            started,
            [Effect::AutoSkipped {
                at: ts("2026-10-28T15:00:00Z"),
                occurrence: ts("2026-10-28T15:00:00Z"),
                started_at: ts("2026-10-28T14:50:00Z"),
            }],
            "stopped as generation {stopped_generation}"
        );
    }
}

/// 03:30 in Paris, half an hour before the first restart of the day, which a start skips.
fn soon_before_four() -> Sim {
    Sim::running(recent_start(120), "2026-10-27T20:00:00Z", "2026-10-28T02:30:00Z")
}

fn besides(at: &str) -> Input {
    Input::OneOff {
        at: ts(at),
        replace_next: Some(false),
        message: None,
        by: "ada".to_owned(),
    }
}

/// What the run a one-off restarts into restarts for by the evening, warnings aside.
fn restarted_after(sim: &mut Sim, at: &str, started: &str) -> Vec<Timestamp> {
    let fired = sim.run_until(at);
    assert_eq!(restarts(&fired), [ts(at)]);
    starts_again(sim, started);
    restarts(&sim.run_until("2026-10-28T14:00:00Z"))
}

#[test]
fn a_restart_asked_for_besides_the_one_off_happens_however_soon_after_it() {
    let four = ts("2026-10-28T03:00:00Z");
    let one_off = "2026-10-28T02:50:00Z";

    let mut kept = soon_before_four();
    kept.send(besides(one_off));
    let mut moved = soon_before_four();
    moved.send(besides("2026-10-28T02:40:00Z"));
    moved.send(Input::OneOff {
        at: ts(one_off),
        replace_next: None,
        message: None,
        by: "grace".to_owned(),
    });
    let mut restored = soon_before_four();
    restored.send(in_place(one_off));
    restored.send(Input::Restore {
        by: "grace".to_owned(),
    });

    for sim in [&mut kept, &mut moved, &mut restored] {
        assert_eq!(replaced(sim), None);
        assert_eq!(restarted_after(sim, one_off, "2026-10-28T02:50:20Z"), [four]);
    }
}

#[test]
fn a_one_off_says_which_restart_its_start_skips_until_someone_brings_that_one_back() {
    let four = ts("2026-10-28T03:00:00Z");
    let one_off = "2026-10-28T02:50:00Z";
    let unanswered = |at: &str| Input::OneOff {
        at: ts(at),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    };
    let restore = || Input::Restore {
        by: "grace".to_owned(),
    };

    let mut left = soon_before_four();
    left.send(unanswered(one_off));
    assert_eq!(replaced(&left), Some(four));
    assert_eq!(left.state.plan.skip, None);
    assert_eq!(restarted_after(&mut left, one_off, "2026-10-28T02:50:20Z"), []);

    let mut brought_back = soon_before_four();
    brought_back.send(unanswered(one_off));
    let applied = brought_back.send(restore());
    assert!(applied.contains(&Effect::Applied(Applied::Restored { at: four })));
    assert!(persisted(&applied));
    assert_eq!(replaced(&brought_back), None);
    assert_eq!(
        brought_back.send(restore()),
        [Effect::Refused(ErrorCode::NothingToRestore.into())]
    );
    assert_eq!(
        restarted_after(&mut brought_back, one_off, "2026-10-28T02:50:20Z"),
        [four]
    );

    // 16:00 is two hours after 14:00, but not after the start that a restart at 14:00 makes.
    let mut afternoon = soon_before_four();
    afternoon.run_until("2026-10-28T03:00:00Z");
    starts_again(&mut afternoon, "2026-10-28T03:00:20Z");
    afternoon.send(unanswered("2026-10-28T12:50:00Z"));
    assert_eq!(replaced(&afternoon), None);
    afternoon.send(unanswered("2026-10-28T13:00:00Z"));
    assert_eq!(replaced(&afternoon), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_one_off_whose_time_passed_without_a_server_brings_back_the_restart_it_replaced() {
    let plan = SchedulePlan {
        skip: Some(PlannedSkip {
            at: ts("2026-10-28T03:00:00Z"),
            by: "ada".to_owned(),
        }),
        one_off: Some(PlannedOneOff {
            at: ts("2026-10-28T02:05:00Z"),
            by: "ada".to_owned(),
            replaces: Some(ts("2026-10-28T03:00:00Z")),
            keeps_next: false,
            message: None,
        }),
        ..SchedulePlan::default()
    };
    let mut sim = Sim::restored(paris(&["04:00", "16:00"]), "2026-10-28T02:00:00Z", plan);

    let passed = sim.tick("2026-10-28T02:20:00Z");

    assert!(passed.iter().any(|effect| matches!(
        effect,
        Effect::OneOffDropped {
            reason: DropReason::ServerStopped,
            restored: Some(at),
            ..
        } if *at == ts("2026-10-28T03:00:00Z")
    )));
    assert_eq!(sim.state.plan.skip, None);
    assert_eq!(sim.status().upcoming[0].skipped, None);
}

#[test]
fn a_one_off_restart_counts_as_a_start_by_hand() {
    let mut sim = Sim::running(recent_start(120), "2026-10-27T20:00:00Z", "2026-10-28T02:30:00Z");
    sim.send(Input::OneOff {
        at: ts("2026-10-28T02:50:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });
    let fired = sim.run_until("2026-10-28T02:50:00Z");

    sim.server(
        "2026-10-28T02:50:05Z",
        ServerState::Stopping,
        1,
        Some("2026-10-27T20:00:00Z"),
    );
    let started = sim.server(
        "2026-10-28T02:50:20Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T02:50:20Z"),
    );

    assert_eq!(restarts(&fired), [ts("2026-10-28T02:50:00Z")]);
    assert!(
        started.iter().any(
            |effect| matches!(effect, Effect::AutoSkipped { at, .. } if *at == ts("2026-10-28T03:00:00Z"))
        )
    );
}

#[test]
fn skip_restore_and_delay_change_the_plan_and_are_written() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:00:00Z",
    );

    let skipped = sim.send(Input::Skip { by: "ada".to_owned() });
    let next_after_skip = sim.next();
    let restored = sim.send(Input::Restore { by: "ada".to_owned() });
    let delayed = sim.send(Input::Delay {
        minutes: 30,
        by: "grace".to_owned(),
    });
    let again = sim.send(Input::Delay {
        minutes: 15,
        by: "grace".to_owned(),
    });

    assert!(skipped.contains(&Effect::Applied(Applied::Skipped {
        at: ts("2026-10-28T03:00:00Z")
    })));
    assert!(persisted(&skipped));
    assert_eq!(next_after_skip, Some(ts("2026-10-28T15:00:00Z")));
    assert!(restored.contains(&Effect::Applied(Applied::Restored {
        at: ts("2026-10-28T03:00:00Z")
    })));
    assert!(persisted(&restored));
    assert!(persisted(&delayed));
    assert!(again.contains(&Effect::Applied(Applied::Delayed {
        occurrence: ts("2026-10-28T03:00:00Z"),
        at: ts("2026-10-28T03:45:00Z"),
        previous_at: ts("2026-10-28T03:30:00Z"),
    })));
    let status = sim.status();
    assert_eq!(
        status.next,
        Some(NextRestart {
            at: ts("2026-10-28T03:45:00Z"),
            source: RestartSource::Schedule,
            by: Some("grace".to_owned()),
            delayed_from: Some(ts("2026-10-28T03:00:00Z")),
        })
    );
    let log = sim.run_until("2026-10-28T04:00:00Z");
    assert_eq!(restarts(&log), [ts("2026-10-28T03:45:00Z")]);
    assert_eq!(sim.state.plan.delay, None);
}

#[test]
fn a_delay_stays_before_the_following_time_and_within_twelve_hours() {
    let mut close = Sim::running(
        paris(&["04:00", "05:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:00:00Z",
    );
    let mut far = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");

    let past_the_next = close.send(Input::Delay {
        minutes: 60,
        by: "ada".to_owned(),
    });
    let just_before = close.send(Input::Delay {
        minutes: 59,
        by: "ada".to_owned(),
    });
    far.send(Input::Delay {
        minutes: 700,
        by: "ada".to_owned(),
    });
    let past_twelve_hours = far.send(Input::Delay {
        minutes: 30,
        by: "ada".to_owned(),
    });

    assert!(matches!(past_the_next.as_slice(), [Effect::Refused(error)]
        if error.code == ErrorCode::DelayTooLong && error.params["maxMinutes"] == 59));
    assert!(persisted(&just_before));
    assert!(matches!(past_twelve_hours.as_slice(), [Effect::Refused(error)]
        if error.code == ErrorCode::DelayTooLong && error.params["maxMinutes"] == 20));
    assert_eq!(far.next(), Some(ts("2026-10-28T14:40:00Z")));
}

/// 04:00 in Paris moved `minutes` later, and a start skips what comes within `skip_after_start`.
fn delayed_by(minutes: u32, skip_after_start: u32) -> Sim {
    let mut sim = Sim::running(
        recent_start(skip_after_start),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:30:00Z",
    );
    sim.send(Input::Delay {
        minutes,
        by: "ada".to_owned(),
    });
    sim
}

fn delayed_to_half_past_four(skip_after_start: u32) -> Sim {
    let mut sim = delayed_by(30, skip_after_start);
    sim.run_until("2026-10-28T02:50:00Z");
    sim
}

/// When each restart a start skipped would have happened, its own time, and that start.
fn auto_skipped(effects: &[Effect]) -> Vec<(Timestamp, Timestamp, Timestamp)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::AutoSkipped {
                at,
                occurrence,
                started_at,
            } => Some((*at, *occurrence, *started_at)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_one_off_before_a_delayed_time_takes_the_delay_with_it_when_a_start_would_skip_it() {
    let mut sim = delayed_to_half_past_four(120);
    sim.send(planned_for("2026-10-28T03:10:00Z", None));
    let said = replaced(&sim);

    sim.run_until("2026-10-28T03:10:00Z");
    let started = starts_again(&mut sim, "2026-10-28T03:10:20Z");
    let listed = sim.status().upcoming[0].clone();
    let after = restarts(&sim.run_until("2026-10-28T14:00:00Z"));

    let four = ts("2026-10-28T03:00:00Z");
    assert_eq!(said, Some(four));
    assert_eq!(
        auto_skipped(&started),
        [(ts("2026-10-28T03:30:00Z"), four, ts("2026-10-28T03:10:20Z"))]
    );
    assert_eq!(listed.at, four);
    assert!(matches!(listed.skipped, Some(Skipped::RecentStart { .. })));
    assert_eq!(after, []);
    assert_eq!(
        sim.state.plan.delay, None,
        "the plan keeps no delay of a settled occurrence"
    );
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_delayed_restart_still_happens_after_a_one_off_it_was_kept_besides_or_that_comes_long_before_it() {
    let one_off = "2026-10-28T03:10:00Z";
    let mut kept = delayed_to_half_past_four(120);
    kept.send(besides(one_off));
    let mut restored = delayed_to_half_past_four(120);
    restored.send(planned_for(one_off, None));
    restored.send(Input::Restore {
        by: "grace".to_owned(),
    });
    let mut far = delayed_to_half_past_four(15);
    far.send(planned_for(one_off, None));

    for sim in [&mut kept, &mut restored, &mut far] {
        assert_eq!(replaced(sim), None);
        assert_eq!(
            restarted_after(sim, one_off, "2026-10-28T03:10:20Z"),
            [ts("2026-10-28T03:30:00Z")]
        );
        assert_eq!(sim.state.plan.delay, None);
    }
}

#[test]
fn a_delayed_restart_a_one_off_left_outlives_an_observer_that_restarts_between_the_two() {
    let mut before = delayed_to_half_past_four(15);
    before.send(planned_for("2026-10-28T03:10:00Z", None));
    before.run_until("2026-10-28T03:10:00Z");
    starts_again(&mut before, "2026-10-28T03:10:20Z");

    let mut after = Sim::restored(
        recent_start(15),
        "2026-10-28T03:12:00Z",
        before.state.plan.clone(),
    );
    after.server(
        "2026-10-28T03:12:10Z",
        ServerState::Online,
        1,
        Some("2026-10-28T03:12:10Z"),
    );

    assert_eq!(
        restarts(&after.run_until("2026-10-28T14:00:00Z")),
        [ts("2026-10-28T03:30:00Z")]
    );
}

#[test]
fn a_start_skips_a_delayed_restart_by_the_time_it_was_delayed_to() {
    let four = ts("2026-10-28T03:00:00Z");
    let five = ts("2026-10-28T04:00:00Z");
    // 02:40 in Paris, then 03:10: two hours and twenty minutes before 05:00, then less than two.
    for (one_off, started, said, happens) in [
        ("2026-10-28T01:40:00Z", "2026-10-28T01:40:20Z", None, vec![five]),
        ("2026-10-28T02:10:00Z", "2026-10-28T02:10:20Z", Some(four), vec![]),
    ] {
        let mut sim = delayed_by(60, 120);
        sim.send(planned_for(one_off, None));

        assert_eq!(replaced(&sim), said, "{one_off}");
        assert_eq!(restarted_after(&mut sim, one_off, started), happens, "{one_off}");
    }
}

#[test]
fn a_start_between_the_two_times_of_a_delayed_restart_skips_it_when_it_comes_too_soon() {
    let four = ts("2026-10-28T03:00:00Z");
    let half_past = ts("2026-10-28T03:30:00Z");
    let ten_past = "2026-10-28T03:10:00Z";
    let crashed_at_ten_past = |sim: &mut Sim| {
        sim.run_until(ten_past);
        let started = starts_again(sim, ten_past);
        (
            auto_skipped(&started),
            restarts(&sim.run_until("2026-10-28T14:00:00Z")),
        )
    };

    let mut soon = delayed_to_half_past_four(120);
    let mut far = delayed_to_half_past_four(15);
    let mut given_back = delayed_to_half_past_four(120);
    given_back.send(in_place("2026-10-28T03:20:00Z"));

    assert_eq!(
        crashed_at_ten_past(&mut soon),
        (vec![(half_past, four, ts(ten_past))], vec![])
    );
    assert_eq!(crashed_at_ten_past(&mut far), (vec![], vec![half_past]));
    assert_eq!(
        crashed_at_ten_past(&mut given_back),
        (vec![(half_past, four, ts(ten_past))], vec![])
    );
}

#[test]
fn one_start_skips_one_restart_the_one_the_one_off_named() {
    let mut settings = paris(&["04:00", "06:00"]);
    settings.stored.skip_after_start = 120;
    let mut sim = Sim::running(settings, "2026-10-27T20:00:00Z", "2026-10-28T02:50:00Z");
    sim.send(Input::Delay {
        minutes: 90,
        by: "ada".to_owned(),
    });
    sim.send(planned_for("2026-10-28T03:30:00Z", None));

    assert_eq!(replaced(&sim), Some(ts("2026-10-28T03:00:00Z")));
    assert_eq!(
        restarted_after(&mut sim, "2026-10-28T03:30:00Z", "2026-10-28T03:30:20Z"),
        [ts("2026-10-28T05:00:00Z")]
    );
}

#[test]
fn a_restart_that_came_due_while_a_one_off_was_under_way_is_the_one_its_start_skips() {
    let mut settings = paris(&["04:00", "04:30"]);
    settings.stored.skip_after_start = 120;
    let mut sim = Sim::running(settings, "2026-10-27T20:00:00Z", "2026-10-28T02:50:00Z");
    sim.send(planned_for("2026-10-28T02:55:00Z", None));
    let said = replaced(&sim);

    let fired = sim.run_until("2026-10-28T02:55:00Z");
    sim.server(
        "2026-10-28T02:55:01Z",
        ServerState::Stopping,
        1,
        Some("2026-10-27T20:00:00Z"),
    );
    let stopping = sim.run_until("2026-10-28T03:02:00Z");
    let started = starts_again(&mut sim, "2026-10-28T03:02:20Z");

    assert_eq!(said, Some(ts("2026-10-28T03:00:00Z")));
    assert_eq!(restarts(&fired), [ts("2026-10-28T02:55:00Z")]);
    assert_eq!(restarts(&stopping), []);
    assert_eq!(auto_skipped(&started), []);
    assert_eq!(
        restarts(&sim.run_until("2026-10-28T14:00:00Z")),
        [ts("2026-10-28T03:30:00Z")]
    );
}

#[test]
fn a_one_off_refused_leaves_the_delayed_restart_it_would_have_skipped() {
    let mut sim = delayed_to_half_past_four(120);
    sim.send(planned_for("2026-10-28T03:10:00Z", None));
    sim.run_until("2026-10-28T03:10:00Z");

    sim.send(Input::RestartRefused {
        reason: Miss::LaunchInvalid,
    });

    assert_eq!(sim.next(), Some(ts("2026-10-28T03:30:00Z")));
}

#[test]
fn the_run_a_restart_ends_hears_nothing_of_the_next_one_which_the_run_it_starts_does() {
    let half_past = ts("2026-10-28T03:30:00Z");
    let told = |events: &[BridgeEvent]| {
        events
            .iter()
            .any(|event| matches!(event, BridgeEvent::RestartScheduled { at, .. } if *at == half_past.as_millisecond()))
    };
    let mut sim = Sim::running(
        paris(&["04:00", "04:30"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:59:00Z",
    );

    let fired: Vec<Effect> = sim
        .run_until("2026-10-28T03:00:00Z")
        .into_iter()
        .map(|(_, effect)| effect)
        .collect();
    let started = starts_again(&mut sim, "2026-10-28T03:00:20Z");

    assert!(fired.iter().any(|effect| matches!(effect, Effect::Restart(_))));
    assert!(!told(&events(&fired)));
    assert!(told(&events(&started)));
}

/// The one-off at `at`, for the reason `message`.
fn planned_for(at: &str, message: Option<&str>) -> Input {
    Input::OneOff {
        at: ts(at),
        replace_next: None,
        message: message.map(str::to_owned),
        by: "ada".to_owned(),
    }
}

/// What each event of `log` tells the players of the reason, warnings first told by their seconds.
fn reasons_told(log: &[(Timestamp, Effect)]) -> Vec<(Option<u64>, Option<String>)> {
    log.iter()
        .filter_map(|(_, effect)| match effect {
            Effect::Announce(BridgeEvent::RestartScheduled {
                seconds_remaining,
                message,
                ..
            }) => Some((Some(*seconds_remaining), message.clone())),
            Effect::Announce(BridgeEvent::RestartRescheduled { message, .. }) => {
                Some((None, message.clone()))
            }
            Effect::Restart(target) => Some((None, target.message.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn every_warning_of_a_one_off_and_its_restart_say_why() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");

    let planned = sim.send(planned_for("2026-10-28T09:03:00Z", Some("Garage update")));
    let mut log: Vec<_> = planned.into_iter().map(|effect| (sim.now, effect)).collect();
    log.extend(sim.run_until("2026-10-28T09:03:00Z"));

    let why = Some("Garage update".to_owned());
    assert_eq!(
        reasons_told(&log),
        [
            (Some(180), why.clone()),
            (Some(120), why.clone()),
            (Some(60), why.clone()),
            (None, why),
        ]
    );
}

#[test]
fn a_one_off_planned_again_keeps_its_reason_until_another_or_an_empty_one_is_given() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");
    sim.send(planned_for("2026-10-28T09:10:00Z", Some("Garage update")));

    let mut told = Vec::new();
    for (at, message) in [
        ("2026-10-28T09:20:00Z", None),
        ("2026-10-28T09:25:00Z", Some("Bigger garage update")),
        ("2026-10-28T09:28:00Z", Some("")),
        ("2026-10-28T09:29:00Z", None),
    ] {
        let effects = sim.send(planned_for(at, message));
        let of_the_plan = sim.status().one_off.unwrap().message;
        let of_the_entry = effects.iter().find_map(|effect| match effect {
            Effect::Applied(Applied::Planned { message, .. }) => Some(message.clone()),
            _ => None,
        });
        assert_eq!(of_the_entry, Some(of_the_plan.clone()));
        for event in events(&effects) {
            if let BridgeEvent::RestartRescheduled { message, .. }
            | BridgeEvent::RestartScheduled { message, .. } = event
            {
                assert_eq!(message, of_the_plan);
            }
        }
        told.push(of_the_plan);
    }

    assert_eq!(
        told,
        [
            Some("Garage update".to_owned()),
            Some("Bigger garage update".to_owned()),
            None,
            None,
        ]
    );
}

#[test]
fn a_reason_given_to_the_one_off_planned_moves_nothing_and_goes_with_the_next_warning() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:35:00Z");
    sim.send(in_place("2026-10-28T02:50:00Z"));
    let planned = sim.state.plan.one_off.clone().unwrap();
    let reason = OneOffRequest {
        in_minutes: None,
        at: None,
        replace_next: None,
        message: Some("Garage update".to_owned()),
    };
    let zone = sim.settings.zone.clone();
    let now = ts("2026-10-28T02:36:00Z");
    let at = resolve_one_off(&reason, Some(planned.at), &zone, now).unwrap();

    let given = sim.at(
        &now.to_string(),
        Input::OneOff {
            at,
            replace_next: None,
            message: Some("Garage update".to_owned()),
            by: "grace".to_owned(),
        },
    );
    let warned = sim.run_until("2026-10-28T02:40:00Z");

    assert_eq!(at, planned.at);
    assert_ne!(planned.by, "grace");
    assert_eq!(events(&given), []);
    assert!(given.contains(&Effect::Applied(Applied::Planned {
        at,
        previous_at: None,
        replaces: planned.replaces,
        message: Some("Garage update".to_owned()),
    })));
    assert_eq!(
        sim.state.plan.one_off,
        Some(PlannedOneOff {
            message: Some("Garage update".to_owned()),
            ..planned
        })
    );
    assert_eq!(
        reasons_told(&warned),
        [(Some(600), Some("Garage update".to_owned()))]
    );
    assert_eq!(
        resolve_one_off(&reason, None, &zone, now).map_err(|error| error.code),
        Err(ErrorCode::NoOneOff)
    );
}

#[test]
fn a_one_off_replaces_the_previous_one_and_can_be_cancelled() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");

    let first = sim.send(Input::OneOff {
        at: ts("2026-10-28T02:00:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });
    let second = sim.send(Input::OneOff {
        at: ts("2026-10-28T02:30:00Z"),
        replace_next: None,
        message: None,
        by: "grace".to_owned(),
    });
    let next = sim.status().next;
    let cancelled = sim.send(Input::CancelOneOff { by: "ada".to_owned() });

    assert!(first.contains(&Effect::Applied(Applied::Planned {
        at: ts("2026-10-28T02:00:00Z"),
        previous_at: None,
        replaces: None,
        message: None,
    })));
    assert!(second.contains(&Effect::Applied(Applied::Planned {
        at: ts("2026-10-28T02:30:00Z"),
        previous_at: Some(ts("2026-10-28T02:00:00Z")),
        replaces: None,
        message: None,
    })));
    assert_eq!(
        next,
        Some(NextRestart {
            at: ts("2026-10-28T02:30:00Z"),
            source: RestartSource::OneOff,
            by: Some("grace".to_owned()),
            delayed_from: None,
        })
    );
    assert!(cancelled.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T02:30:00Z"),
        restored: None,
    })));
    assert!(persisted(&cancelled));
    assert_eq!(sim.next(), Some(ts("2026-10-28T03:00:00Z")));
}

/// A single restart in place of the schedule's next one.
fn in_place(at: &str) -> Input {
    Input::OneOff {
        at: ts(at),
        replace_next: Some(true),
        message: None,
        by: "ada".to_owned(),
    }
}

/// 03:00 in Paris, an hour before the first restart of the day and thirteen before the second.
fn before_four() -> Sim {
    Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:00:00Z",
    )
}

/// The run that follows a restart, as generation 2.
fn starts_again(sim: &mut Sim, now: &str) -> Vec<Effect> {
    let mut effects = sim.server(now, ServerState::Starting, 2, Some(now));
    effects.extend(sim.server(now, ServerState::Online, 2, Some(now)));
    effects
}

fn replaced(sim: &Sim) -> Option<Timestamp> {
    sim.status().one_off.and_then(|one_off| one_off.replaces)
}

#[test]
fn a_one_off_in_place_of_the_next_restart_is_the_only_one_of_the_two_to_happen() {
    let mut sim = before_four();

    let planned = sim.send(in_place("2026-10-28T02:05:00Z"));
    let status = sim.status();
    let fired = sim.run_until("2026-10-28T02:05:00Z");
    starts_again(&mut sim, "2026-10-28T02:05:20Z");
    let still_listed = sim.status().upcoming[0].clone();
    let rest = sim.run_until("2026-10-28T14:00:00Z");

    assert!(planned.contains(&Effect::Applied(Applied::Planned {
        at: ts("2026-10-28T02:05:00Z"),
        previous_at: None,
        replaces: Some(ts("2026-10-28T03:00:00Z")),
        message: None,
    })));
    assert!(persisted(&planned));
    assert_eq!(
        events(&planned),
        [BridgeEvent::RestartScheduled {
            at: ts("2026-10-28T02:05:00Z").as_millisecond(),
            seconds_remaining: 300,
            reason: RestartSource::OneOff,
            message: None,
        }],
        "resources hear of it at once"
    );
    assert_eq!(
        status.one_off.and_then(|one_off| one_off.replaces),
        Some(ts("2026-10-28T03:00:00Z"))
    );
    for upcoming in [&status.upcoming[0], &still_listed] {
        assert_eq!(upcoming.at, ts("2026-10-28T03:00:00Z"));
        assert_eq!(upcoming.skipped, Some(Skipped::Manual { by: "ada".to_owned() }));
    }
    assert_eq!(restarts(&fired), [ts("2026-10-28T02:05:00Z")]);
    assert_eq!(restarts(&rest), []);
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_one_off_later_than_the_announced_restart_it_replaces_moves_it() {
    let mut sim = announced();

    let planned = sim.at("2026-10-28T02:57:00Z", in_place("2026-10-28T03:07:00Z"));
    let log = sim.run_until("2026-10-28T03:07:00Z");

    assert_eq!(
        events(&planned),
        [
            BridgeEvent::RestartRescheduled {
                at: ts("2026-10-28T03:07:00Z").as_millisecond(),
                previous_at: ts("2026-10-28T03:00:00Z").as_millisecond(),
                by: "ada".to_owned(),
                reason: RestartSource::OneOff,
                message: None,
            },
            BridgeEvent::RestartScheduled {
                at: ts("2026-10-28T03:07:00Z").as_millisecond(),
                seconds_remaining: 600,
                reason: RestartSource::OneOff,
                message: None,
            },
        ]
    );
    assert_eq!(restarts(&log), [ts("2026-10-28T03:07:00Z")]);
}

#[test]
fn cancelling_a_one_off_brings_back_the_restart_it_replaced_while_that_one_is_ahead() {
    let mut ahead = before_four();
    let mut passed = before_four();
    ahead.send(in_place("2026-10-28T02:05:00Z"));
    passed.send(in_place("2026-10-28T03:10:00Z"));
    passed.run_until("2026-10-28T03:02:00Z");

    let cancelled = ahead.send(Input::CancelOneOff {
        by: "grace".to_owned(),
    });
    let too_late = passed.send(Input::CancelOneOff {
        by: "grace".to_owned(),
    });

    assert!(cancelled.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T02:05:00Z"),
        restored: Some(ts("2026-10-28T03:00:00Z")),
    })));
    assert_eq!(ahead.state.plan.skip, None);
    assert_eq!(ahead.next(), Some(ts("2026-10-28T03:00:00Z")));
    assert!(too_late.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T03:10:00Z"),
        restored: None,
    })));
    assert_eq!(passed.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_replaced_restart_brought_back_happens_besides_the_one_off() {
    let mut sim = before_four();
    sim.send(in_place("2026-10-28T02:30:00Z"));

    sim.send(Input::Restore {
        by: "grace".to_owned(),
    });
    let both = (replaced(&sim), sim.status().upcoming[0].skipped.clone());
    // Skipped by hand since: not the one-off's to bring back.
    sim.send(Input::Skip {
        by: "grace".to_owned(),
    });
    let cancelled = sim.send(Input::CancelOneOff { by: "ada".to_owned() });

    assert_eq!(both, (None, None));
    assert!(cancelled.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T02:30:00Z"),
        restored: None,
    })));
    assert_eq!(
        sim.status().upcoming[0].skipped,
        Some(Skipped::Manual {
            by: "grace".to_owned()
        })
    );
}

#[test]
fn a_one_off_that_did_not_happen_brings_back_the_restart_it_replaced() {
    let mut slept = before_four();
    let mut refused = before_four();
    slept.send(in_place("2026-10-28T02:05:00Z"));
    refused.send(in_place("2026-10-28T02:05:00Z"));

    let late = slept.tick("2026-10-28T02:20:00Z");
    refused.run_until("2026-10-28T02:05:00Z");
    refused.send(Input::RestartRefused {
        reason: Miss::LaunchInvalid,
    });

    assert_eq!(
        missed(&late),
        [Miss::Late {
            by: SignedDuration::from_mins(15)
        }]
    );
    for sim in [&slept, &refused] {
        assert_eq!(sim.state.plan.skip, None);
        assert_eq!(sim.next(), Some(ts("2026-10-28T03:00:00Z")));
    }
}

#[test]
fn a_restart_by_hand_before_the_one_off_leaves_the_one_it_replaced_skipped_when_it_comes_soon_after() {
    let mut sim = before_four();
    sim.settings.stored.skip_after_start = 120;
    sim.send(in_place("2026-10-28T02:30:00Z"));

    let restarted = starts_again(&mut sim, "2026-10-28T02:10:00Z");
    let rest = sim.run_until("2026-10-28T14:00:00Z");

    assert!(restarted.iter().any(|effect| matches!(
        effect,
        Effect::OneOffDropped {
            reason: DropReason::ServerRestarted,
            restored: Some(_),
            ..
        }
    )));
    assert!(restarted.contains(&Effect::AutoSkipped {
        at: ts("2026-10-28T03:00:00Z"),
        occurrence: ts("2026-10-28T03:00:00Z"),
        started_at: ts("2026-10-28T02:10:00Z"),
    }));
    assert_eq!(restarts(&rest), []);
}

#[test]
fn a_one_off_that_goes_after_observer_restarted_leaves_the_one_it_replaced_to_the_rule_on_starts() {
    let four = ts("2026-10-28T03:00:00Z");
    let read_back = || {
        let plan = SchedulePlan {
            skip: Some(PlannedSkip {
                at: four,
                by: "ada".to_owned(),
            }),
            one_off: Some(PlannedOneOff {
                at: ts("2026-10-28T02:35:00Z"),
                by: "ada".to_owned(),
                replaces: Some(four),
                keeps_next: false,
                message: None,
            }),
            ..SchedulePlan::default()
        };
        let mut sim = Sim::restored(recent_start(120), "2026-10-28T02:32:00Z", plan);
        sim.server(
            "2026-10-28T02:33:00Z",
            ServerState::Starting,
            1,
            Some("2026-10-28T02:33:00Z"),
        );
        sim
    };
    let restarted_later = |sim: &mut Sim| {
        sim.tick("2026-10-28T02:35:00Z");
        sim.server(
            "2026-10-28T02:40:00Z",
            ServerState::Online,
            1,
            Some("2026-10-28T02:33:00Z"),
        );
        restarts(&sim.run_until("2026-10-28T14:00:00Z"))
    };

    let mut busy = read_back();
    let mut cancelled = read_back();
    let gone = cancelled.send(Input::CancelOneOff {
        by: "grace".to_owned(),
    });
    let mut restored = read_back();
    restored.send(Input::Restore {
        by: "grace".to_owned(),
    });
    let mut kept = read_back();
    kept.send(besides("2026-10-28T02:35:00Z"));
    let listed = kept.status().upcoming[0].clone();

    assert!(gone.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T02:35:00Z"),
        restored: None,
    })));
    assert_eq!(restarted_later(&mut busy), []);
    assert_eq!(restarted_later(&mut cancelled), []);
    assert_eq!(restarted_later(&mut restored), [four]);
    assert_eq!((listed.at, listed.skipped), (four, None));
    assert_eq!(restarted_later(&mut kept), [four]);
}

#[test]
fn a_crash_long_before_the_restart_a_one_off_replaced_brings_that_one_back() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T02:00:00Z", "2026-10-27T19:00:00Z");
    sim.send(in_place("2026-10-27T22:00:00Z"));

    let crashed = starts_again(&mut sim, "2026-10-27T19:30:00Z");
    let next = sim.next();
    let rest = sim.run_until("2026-10-28T03:00:00Z");

    assert!(crashed.iter().any(|effect| matches!(
        effect,
        Effect::OneOffDropped { restored: Some(at), .. } if *at == ts("2026-10-28T03:00:00Z")
    )));
    assert!(persisted(&crashed));
    assert_eq!(next, Some(ts("2026-10-28T03:00:00Z")));
    assert_eq!(restarts(&rest), [ts("2026-10-28T03:00:00Z")]);
}

#[test]
fn a_stop_by_hand_brings_back_the_restart_the_one_off_of_its_run_replaced() {
    let mut sim = before_four();
    sim.send(in_place("2026-10-28T02:30:00Z"));

    let stopped = sim.server("2026-10-28T02:10:00Z", ServerState::Stopped, 1, None);

    assert!(stopped.iter().any(|effect| matches!(
        effect,
        Effect::OneOffDropped {
            reason: DropReason::ServerStopped,
            restored: Some(_),
            ..
        }
    )));
    assert_eq!(sim.state.plan.skip, None);
}

#[test]
fn planning_again_keeps_or_gives_back_what_the_one_off_replaced_as_asked() {
    let again = |replace_next| Input::OneOff {
        at: ts("2026-10-28T02:45:00Z"),
        replace_next,
        message: None,
        by: "grace".to_owned(),
    };
    for (replace_next, by) in [
        (None, Some("ada")),
        (Some(true), Some("grace")),
        (Some(false), None),
    ] {
        let mut sim = before_four();
        sim.send(in_place("2026-10-28T02:30:00Z"));

        sim.send(again(replace_next));

        let kept = by.map(|_| ts("2026-10-28T03:00:00Z"));
        assert_eq!(replaced(&sim), kept, "{replace_next:?}");
        assert_eq!(
            sim.state.plan.skip,
            by.map(|by| PlannedSkip {
                at: ts("2026-10-28T03:00:00Z"),
                by: by.to_owned(),
            }),
            "{replace_next:?}"
        );
    }
}

#[test]
fn a_one_off_replaces_nothing_when_the_next_restart_would_not_happen_anyway() {
    let mut skipped = before_four();
    skipped.send(Input::Skip {
        by: "grace".to_owned(),
    });
    let recent = Sim::running(recent_start(120), "2026-10-28T02:00:00Z", "2026-10-28T02:10:00Z");
    let mut off = before_four();
    off.settings.stored.enabled = false;

    for (case, mut sim) in [("skipped", skipped), ("recent start", recent), ("off", off)] {
        let before = sim.state.plan.skip.clone();

        sim.send(in_place("2026-10-28T02:30:00Z"));
        let planned = replaced(&sim);
        sim.send(Input::CancelOneOff { by: "ada".to_owned() });

        assert_eq!(planned, None, "{case}");
        assert_eq!(sim.state.plan.skip, before, "{case}");
    }
}

#[test]
fn a_one_off_in_place_of_a_restart_stays_before_the_one_after() {
    let mut sim = Sim::running(
        paris(&["04:00", "05:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:30:00Z",
    );

    let past_the_next = sim.send(in_place("2026-10-28T04:00:00Z"));
    let just_before = sim.send(in_place("2026-10-28T03:59:00Z"));

    assert!(matches!(past_the_next.as_slice(), [Effect::Refused(error)]
        if error.code == ErrorCode::OneOffTooLate && error.params["maxMinutes"] == 89));
    assert!(persisted(&just_before));
    assert_eq!(sim.next(), Some(ts("2026-10-28T03:59:00Z")));
}

#[test]
fn a_skip_of_a_later_restart_is_never_lost_to_another() {
    let mut sim = before_four();
    sim.send(Input::Skip { by: "ada".to_owned() });
    sim.settings.stored.times.insert(0, "03:30".to_owned());
    sim.send(Input::Settings { by: "ada".to_owned() });
    let before = sim.state.clone();

    let by_hand = sim.send(Input::Skip { by: "ada".to_owned() });
    let for_a_one_off = sim.send(in_place("2026-10-28T02:05:00Z"));

    assert_eq!(refusal(&by_hand), Some(ErrorCode::AlreadySkipped));
    assert_eq!(refusal(&for_a_one_off), Some(ErrorCode::AlreadySkipped));
    assert_eq!(sim.state, before);
}

#[test]
fn a_delayed_restart_a_one_off_replaced_comes_back_at_its_delayed_time() {
    let mut sim = before_four();
    sim.send(Input::Delay {
        minutes: 30,
        by: "ada".to_owned(),
    });
    sim.at("2026-10-28T03:10:00Z", in_place("2026-10-28T03:20:00Z"));
    let planned = replaced(&sim);

    sim.send(Input::CancelOneOff { by: "ada".to_owned() });

    assert_eq!(planned, Some(ts("2026-10-28T03:00:00Z")), "by its own time");
    assert_eq!(sim.next(), Some(ts("2026-10-28T03:30:00Z")));
}

#[test]
fn a_one_off_replaces_the_restart_of_an_interval_which_then_starts_over() {
    let mut sim = Sim::running(interval(360), "2026-10-28T00:00:00Z", "2026-10-28T05:55:00Z");

    sim.send(in_place("2026-10-28T06:05:00Z"));
    let log = sim.run_until("2026-10-28T06:05:00Z");
    starts_again(&mut sim, "2026-10-28T06:05:20Z");

    assert_eq!(restarts(&log), [ts("2026-10-28T06:05:00Z")]);
    assert_eq!(sim.state.plan.skip, None);
    assert_eq!(sim.next(), Some(ts("2026-10-28T12:05:20Z")));
}

#[test]
fn actions_that_do_not_apply_are_refused_and_change_nothing() {
    let mut off = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    off.settings.stored.enabled = false;
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    let mut stopped = Sim::new(paris(&["04:00"]), "2026-10-28T01:00:00Z");
    stopped.send(Input::Server(view(ServerState::Stopped, 0, None)));
    let by = || "ada".to_owned();

    assert_eq!(
        refusal(&off.send(Input::Skip { by: by() })),
        Some(ErrorCode::NothingToSkip)
    );
    assert_eq!(
        refusal(&sim.send(Input::Restore { by: by() })),
        Some(ErrorCode::NothingToRestore)
    );
    sim.send(Input::Skip { by: by() });
    sim.send(Input::Skip { by: by() });
    let before = sim.state.clone();
    assert_eq!(
        refusal(&sim.send(Input::Skip { by: by() })),
        Some(ErrorCode::AlreadySkipped)
    );
    assert_eq!(sim.state, before);
    assert_eq!(
        refusal(&sim.send(Input::CancelOneOff { by: by() })),
        Some(ErrorCode::NoOneOff)
    );
    sim.send(Input::OneOff {
        at: ts("2026-10-28T02:00:00Z"),
        replace_next: None,
        message: None,
        by: by(),
    });
    assert_eq!(
        refusal(&sim.send(Input::Delay {
            minutes: 10,
            by: by()
        })),
        Some(ErrorCode::NothingToDelay),
        "the next restart is the one-off"
    );
    assert_eq!(
        refusal(&stopped.send(Input::OneOff {
            at: ts("2026-10-28T02:00:00Z"),
            replace_next: None,
            message: None,
            by: by()
        })),
        Some(ErrorCode::ServerNotRunning)
    );
}

#[test]
fn a_one_off_is_refused_while_the_server_stops_rather_than_dropped_by_the_stop() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    sim.server(
        "2026-10-28T01:00:00Z",
        ServerState::Stopping,
        1,
        Some("2026-10-27T20:00:00Z"),
    );

    let planned = sim.send(Input::OneOff {
        at: ts("2026-10-28T03:00:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    assert_eq!(refusal(&planned), Some(ErrorCode::ServerStopping));
    assert_eq!(sim.state.plan.one_off, None);
}

#[test]
fn a_one_off_is_refused_while_the_server_hangs_rather_than_dropped_with_the_run_being_killed() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    sim.server(
        "2026-10-28T01:00:00Z",
        ServerState::Hung,
        1,
        Some("2026-10-27T20:00:00Z"),
    );

    let planned = sim.send(Input::OneOff {
        at: ts("2026-10-28T03:00:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    assert_eq!(refusal(&planned), Some(ErrorCode::ServerStopping));
    assert_eq!(sim.state.plan.one_off, None);
}

/// A server online since the day before with 04:00 announced down to the 5-minute tier.
fn announced() -> Sim {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:20:00Z",
    );
    sim.run_until("2026-10-28T02:55:00Z");
    sim
}

#[test]
fn a_delay_of_an_announced_restart_reschedules_it_then_announces_the_nearest_tier() {
    let mut sim = announced();

    let effects = sim.at(
        "2026-10-28T02:56:00Z",
        Input::Delay {
            minutes: 15,
            by: "ada".to_owned(),
        },
    );

    assert_eq!(
        events(&effects),
        [
            BridgeEvent::RestartRescheduled {
                at: ts("2026-10-28T03:15:00Z").as_millisecond(),
                previous_at: ts("2026-10-28T03:00:00Z").as_millisecond(),
                by: "ada".to_owned(),
                reason: RestartSource::Schedule,
                message: None,
            },
            scheduled("2026-10-28T03:15:00Z", 19 * 60),
        ]
    );
}

#[test]
fn a_one_off_before_the_announced_restart_reschedules_it() {
    let mut sim = announced();

    let effects = sim.at(
        "2026-10-28T02:56:00Z",
        Input::OneOff {
            at: ts("2026-10-28T02:58:00Z"),
            replace_next: None,
            message: None,
            by: "grace".to_owned(),
        },
    );

    assert_eq!(
        events(&effects),
        [
            BridgeEvent::RestartRescheduled {
                at: ts("2026-10-28T02:58:00Z").as_millisecond(),
                previous_at: ts("2026-10-28T03:00:00Z").as_millisecond(),
                by: "grace".to_owned(),
                reason: RestartSource::OneOff,
                message: None,
            },
            BridgeEvent::RestartScheduled {
                at: ts("2026-10-28T02:58:00Z").as_millisecond(),
                seconds_remaining: 120,
                reason: RestartSource::OneOff,
                message: None,
            },
        ]
    );
}

#[test]
fn skipping_or_turning_off_an_announced_restart_tells_resources_it_will_not_happen() {
    let skipped_event = |by: &str| BridgeEvent::RestartSkipped {
        at: ts("2026-10-28T03:00:00Z").as_millisecond(),
        by: by.to_owned(),
        reason: RestartSource::Schedule,
    };
    let mut skipped = announced();
    let mut turned_off = announced();

    let skip = skipped.at("2026-10-28T02:56:00Z", Input::Skip { by: "ada".to_owned() });
    turned_off.settings.stored.enabled = false;
    let off = turned_off.at(
        "2026-10-28T02:56:00Z",
        Input::Settings {
            by: "grace".to_owned(),
        },
    );

    assert_eq!(events(&skip), [skipped_event("ada")]);
    assert_eq!(events(&off), [skipped_event("grace")]);
    assert_eq!(turned_off.next(), None);
}

#[test]
fn a_restart_told_skipped_then_brought_back_is_announced_again() {
    // Within the 5-minute tier, which went out at 02:55 and is not due again by itself.
    let mut restored = announced();
    let mut turned_on = announced();
    restored.at("2026-10-28T02:55:10Z", Input::Skip { by: "ada".to_owned() });
    turned_on.settings.stored.enabled = false;
    turned_on.at("2026-10-28T02:55:10Z", Input::Settings { by: "ada".to_owned() });
    turned_on.settings.stored.enabled = true;

    let back = restored.at("2026-10-28T02:55:30Z", Input::Restore { by: "ada".to_owned() });
    let on = turned_on.at("2026-10-28T02:55:30Z", Input::Settings { by: "ada".to_owned() });
    let fired = restored.run_until("2026-10-28T03:00:00Z");

    assert_eq!(events(&back), [scheduled("2026-10-28T03:00:00Z", 270)]);
    assert_eq!(events(&on), [scheduled("2026-10-28T03:00:00Z", 270)]);
    assert_eq!(restarts(&fired), [ts("2026-10-28T03:00:00Z")]);
}

#[test]
fn changes_before_any_announcement_tell_resources_nothing() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:00:00Z",
    );

    let skip = sim.send(Input::Skip { by: "ada".to_owned() });
    let one_off = sim.send(Input::OneOff {
        at: ts("2026-10-28T05:00:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    assert_eq!(events(&skip), []);
    assert_eq!(events(&one_off), []);
}

#[test]
fn a_settings_change_that_keeps_the_time_keeps_the_tiers_sent() {
    let mut sim = announced();
    sim.settings.stored.times = vec!["04:00".to_owned(), "12:00".to_owned()];

    let changed = sim.at("2026-10-28T02:55:30Z", Input::Settings { by: "ada".to_owned() });
    let next = sim.tick("2026-10-28T02:56:00Z");

    assert_eq!(events(&changed), []);
    assert_eq!(events(&next), [scheduled("2026-10-28T03:00:00Z", 240)]);
}

#[test]
fn a_settings_change_that_removes_a_skipped_or_delayed_time_drops_its_plan() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:00:00Z",
    );
    sim.send(Input::Skip { by: "ada".to_owned() });
    sim.send(Input::Delay {
        minutes: 30,
        by: "ada".to_owned(),
    });
    sim.settings.stored.times = vec!["10:00".to_owned()];

    let effects = sim.send(Input::Settings {
        by: "grace".to_owned(),
    });

    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::Dropped { skip: Some(skip), delay: Some(delay) }
            if skip.at == ts("2026-10-28T03:00:00Z") && delay.occurrence == ts("2026-10-28T15:00:00Z"))));
    assert!(persisted(&effects));
    assert_eq!(sim.next(), Some(ts("2026-10-28T09:00:00Z")));
}

#[test]
fn a_skip_whose_time_passed_is_forgotten_and_settles_its_occurrence() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T01:00:00Z",
    );
    sim.send(Input::Skip { by: "ada".to_owned() });

    let log = sim.run_until("2026-10-28T03:00:01Z");

    assert_eq!(restarts(&log), []);
    assert_eq!(sim.state.plan.skip, None);
    assert_eq!(sim.state.plan.settled, Some(ts("2026-10-28T03:00:00Z")));
    assert!(log.iter().any(|(_, effect)| *effect == Effect::Persist));
}

#[test]
fn a_skipped_delayed_restart_can_be_restored_until_its_delayed_time() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:00:00Z",
    );
    sim.send(Input::Delay {
        minutes: 30,
        by: "ada".to_owned(),
    });

    let skipped = sim.at(
        "2026-10-28T03:10:00Z",
        Input::Skip {
            by: "grace".to_owned(),
        },
    );
    let status = sim.status();
    let restored = sim.at(
        "2026-10-28T03:11:00Z",
        Input::Restore {
            by: "grace".to_owned(),
        },
    );
    let next = sim.next();
    let log = sim.run_until("2026-10-28T04:00:00Z");

    assert!(skipped.contains(&Effect::Applied(Applied::Skipped {
        at: ts("2026-10-28T03:00:00Z")
    })));
    assert_eq!(
        status.upcoming[0].skipped,
        Some(Skipped::Manual {
            by: "grace".to_owned()
        })
    );
    assert!(restored.contains(&Effect::Applied(Applied::Restored {
        at: ts("2026-10-28T03:00:00Z")
    })));
    assert_eq!(next, Some(ts("2026-10-28T03:30:00Z")), "back at its delayed time");
    assert_eq!(restarts(&log), [ts("2026-10-28T03:30:00Z")]);
}

#[test]
fn a_skipped_delayed_restart_is_forgotten_once_its_delayed_time_passes() {
    let mut sim = Sim::running(
        paris(&["04:00", "16:00"]),
        "2026-10-27T20:00:00Z",
        "2026-10-28T02:00:00Z",
    );
    sim.send(Input::Delay {
        minutes: 30,
        by: "ada".to_owned(),
    });
    sim.send(Input::Skip {
        by: "grace".to_owned(),
    });

    let log = sim.run_until("2026-10-28T03:30:01Z");

    assert_eq!(restarts(&log), []);
    assert_eq!(sim.state.plan.skip, None);
    assert_eq!(sim.state.plan.delay, None);
    assert_eq!(
        refusal(&sim.send(Input::Restore {
            by: "grace".to_owned()
        })),
        Some(ErrorCode::NothingToRestore)
    );
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn a_plan_read_back_after_observer_restarted_still_fires_the_one_off_the_skip_and_the_delay() {
    let plan = SchedulePlan {
        skip: Some(PlannedSkip {
            at: ts("2026-10-28T03:00:00Z"),
            by: "ada".to_owned(),
        }),
        delay: Some(PlannedDelay {
            occurrence: ts("2026-10-28T09:00:00Z"),
            to: ts("2026-10-28T09:20:00Z"),
            by: "grace".to_owned(),
        }),
        one_off: Some(PlannedOneOff {
            at: ts("2026-10-28T02:30:00Z"),
            by: "ada".to_owned(),
            replaces: Some(ts("2026-10-28T03:00:00Z")),
            keeps_next: false,
            message: None,
        }),
        settled: Some(ts("2026-10-27T15:00:00Z")),
    };
    let mut sim = Sim::restored(paris(&["04:00", "10:00", "16:00"]), "2026-10-28T02:00:00Z", plan);
    sim.server("2026-10-28T02:00:00Z", ServerState::Stopped, 0, None);
    sim.server(
        "2026-10-28T02:00:01Z",
        ServerState::Starting,
        1,
        Some("2026-10-28T02:00:01Z"),
    );
    sim.server(
        "2026-10-28T02:00:20Z",
        ServerState::Online,
        1,
        Some("2026-10-28T02:00:01Z"),
    );

    let read_back = replaced(&sim);
    let one_off = sim.run_until("2026-10-28T02:30:00Z");
    sim.server(
        "2026-10-28T02:30:20Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T02:30:20Z"),
    );
    sim.server(
        "2026-10-28T02:30:40Z",
        ServerState::Online,
        2,
        Some("2026-10-28T02:30:20Z"),
    );
    let rest = sim.run_until("2026-10-28T10:00:00Z");

    assert_eq!(read_back, Some(ts("2026-10-28T03:00:00Z")));
    assert_eq!(restarts(&one_off), [ts("2026-10-28T02:30:00Z")]);
    assert_eq!(
        restarts(&rest),
        [ts("2026-10-28T09:20:00Z")],
        "04:00 skipped, 10:00 delayed"
    );
}

#[test]
fn the_first_run_seen_keeps_a_read_back_one_off_and_the_next_drops_it() {
    let plan = SchedulePlan {
        one_off: Some(PlannedOneOff {
            at: ts("2026-10-28T05:00:00Z"),
            by: "ada".to_owned(),
            replaces: None,
            keeps_next: false,
            message: None,
        }),
        ..SchedulePlan::default()
    };
    let mut sim = Sim::restored(paris(&[]), "2026-10-28T02:00:00Z", plan);
    sim.server("2026-10-28T02:00:00Z", ServerState::Stopped, 0, None);
    let first = sim.server(
        "2026-10-28T02:00:01Z",
        ServerState::Starting,
        1,
        Some("2026-10-28T02:00:01Z"),
    );
    sim.server(
        "2026-10-28T03:00:00Z",
        ServerState::Stopping,
        1,
        Some("2026-10-28T02:00:01Z"),
    );
    let second = sim.server(
        "2026-10-28T03:00:20Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T03:00:20Z"),
    );

    assert!(sim.state.plan.one_off.is_none());
    assert!(
        !first
            .iter()
            .any(|effect| matches!(effect, Effect::OneOffDropped { .. }))
    );
    assert!(second.iter().any(|effect| matches!(effect,
        Effect::OneOffDropped { one_off, reason: DropReason::ServerRestarted, .. } if one_off.by == "ada")));
    assert!(persisted(&second));
}

#[test]
fn a_stop_by_hand_drops_the_one_off_of_its_run() {
    let mut sim = Sim::running(paris(&[]), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    sim.send(Input::OneOff {
        at: ts("2026-10-28T02:00:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    sim.server(
        "2026-10-28T01:10:00Z",
        ServerState::Stopping,
        1,
        Some("2026-10-27T20:00:00Z"),
    );
    let stopped = sim.server("2026-10-28T01:10:20Z", ServerState::Stopped, 1, None);

    assert!(stopped.iter().any(|effect| matches!(
        effect,
        Effect::OneOffDropped {
            reason: DropReason::ServerStopped,
            ..
        }
    )));
    assert_eq!(sim.next(), None);
}

#[test]
fn a_settled_mark_two_days_ahead_is_dropped() {
    let plan = SchedulePlan {
        settled: Some(ts("2026-10-30T03:00:00Z")),
        ..SchedulePlan::default()
    };
    let mut sim = Sim::restored(paris(&["04:00"]), "2026-10-28T01:00:00Z", plan);

    let effects = sim.send(Input::Server(view(ServerState::Stopped, 0, None)));

    assert!(effects.contains(&Effect::SettledAhead(ts("2026-10-30T03:00:00Z"))));
    assert!(persisted(&effects));
    assert_eq!(sim.next(), Some(ts("2026-10-28T03:00:00Z")));
}

#[test]
fn the_deadline_is_the_next_tier_or_the_restart_and_always_after_now() {
    let mut sim = Sim::running(paris(&["04:00"]), "2026-10-27T20:00:00Z", "2026-10-28T02:20:00Z");
    sim.tick("2026-10-28T02:20:00Z");
    let first = deadline(&sim.state, &sim.settings, sim.now);
    sim.tick("2026-10-28T02:59:30Z");
    let last = deadline(&sim.state, &sim.settings, sim.now);
    sim.settings.stored.enabled = false;
    sim.send(Input::Settings { by: "ada".to_owned() });
    let none = deadline(&sim.state, &sim.settings, sim.now);

    assert_eq!(first, Some(ts("2026-10-28T02:30:00Z")));
    assert_eq!(last, Some(ts("2026-10-28T03:00:00Z")));
    assert_eq!(none, None);
}

#[test]
fn a_one_off_at_a_wall_time_is_the_first_such_time_at_least_a_minute_ahead() {
    let zone = TimeZone::get("Europe/Paris").unwrap();
    let at = |time: &str, now: &str| {
        let request = OneOffRequest {
            in_minutes: None,
            at: Some(time.to_owned()),
            replace_next: None,
            message: None,
        };
        resolve_one_off(&request, None, &zone, ts(now)).map_err(|error| error.code)
    };
    let within = |count: u32| {
        let request = OneOffRequest {
            in_minutes: Some(count),
            at: None,
            replace_next: None,
            message: None,
        };
        resolve_one_off(&request, None, &zone, ts("2026-10-28T08:59:59.7Z")).map_err(|error| error.code)
    };

    assert_eq!(
        at("02:30", "2026-03-29T00:00:00Z"),
        Ok(ts("2026-03-29T01:30:00Z")),
        "01:00 CET, in the gap"
    );
    assert_eq!(
        at("04:00", "2026-10-28T02:59:30Z"),
        Ok(ts("2026-10-29T03:00:00Z")),
        "less than a minute ahead"
    );
    assert_eq!(
        at("04:00", "2026-10-28T02:58:59Z"),
        Ok(ts("2026-10-28T03:00:00Z"))
    );
    assert_eq!(at("4:00", "2026-10-28T02:00:00Z"), Err(ErrorCode::InvalidRequest));
    assert_eq!(within(5), Ok(ts("2026-10-28T09:05:00Z")), "to the nearest second");
    assert_eq!(within(0), Err(ErrorCode::InvalidRequest));
    assert_eq!(within(1441), Err(ErrorCode::InvalidRequest));
    let both = OneOffRequest {
        in_minutes: Some(5),
        at: Some("04:00".to_owned()),
        replace_next: None,
        message: None,
    };
    assert_eq!(
        resolve_one_off(&both, None, &zone, ts("2026-10-28T09:00:00Z")).map_err(|error| error.code),
        Err(ErrorCode::InvalidRequest)
    );
}

#[test]
fn a_one_off_at_a_wall_time_the_clock_repeats_takes_the_pass_still_ahead() {
    let zone = TimeZone::get("Europe/Paris").unwrap();
    let at = |time: &str, now: &str| {
        let request = OneOffRequest {
            in_minutes: None,
            at: Some(time.to_owned()),
            replace_next: None,
            message: None,
        };
        resolve_one_off(&request, None, &zone, ts(now)).unwrap()
    };

    assert_eq!(
        at("02:30", "2026-10-25T00:45:00Z"),
        ts("2026-10-25T01:30:00Z"),
        "at 02:45 CEST, 02:30 CET is 45 minutes ahead"
    );
    assert_eq!(
        at("02:30", "2026-10-25T00:00:00Z"),
        ts("2026-10-25T00:30:00Z"),
        "the first pass while it is ahead"
    );
    assert_eq!(
        at("00:00", "2026-10-24T22:01:00Z"),
        ts("2026-10-25T23:00:00Z"),
        "the next midnight, 24 h 59 min ahead on the day that lasts 25 hours"
    );
}

#[test]
fn the_status_lists_five_occurrences_with_the_time_each_comes_from() {
    let mut sim = Sim::running(
        paris(&["02:30", "12:00"]),
        "2026-03-28T20:00:00Z",
        "2026-03-28T20:00:01Z",
    );
    sim.send(Input::Skip { by: "ada".to_owned() });

    let status = sim.status();

    let listed: Vec<(Timestamp, Option<&str>)> = status
        .upcoming
        .iter()
        .map(|occurrence| (occurrence.at, occurrence.time.as_deref()))
        .collect();
    assert_eq!(
        listed,
        [
            (ts("2026-03-29T01:30:00Z"), Some("02:30")),
            (ts("2026-03-29T10:00:00Z"), Some("12:00")),
            (ts("2026-03-30T00:30:00Z"), Some("02:30")),
            (ts("2026-03-30T10:00:00Z"), Some("12:00")),
            (ts("2026-03-31T00:30:00Z"), Some("02:30")),
        ]
    );
    assert_eq!(
        status.upcoming[0].skipped,
        Some(Skipped::Manual { by: "ada".to_owned() })
    );
    assert_eq!(status.zone, "Europe/Paris");
    assert_eq!(status.next.map(|next| next.at), Some(ts("2026-03-29T10:00:00Z")));
}

fn empty_rule(on: bool) -> Settings {
    let mut settings = paris(&["04:00", "16:00"]);
    settings.stored.skip_when_empty = on;
    settings
}

/// The server of [`Sim::running`] from `2026-10-27T20:00:00Z`, with `count` online.
fn online(sim: &mut Sim, now: &str, count: Option<u64>) -> Vec<Effect> {
    sim.at(
        now,
        Input::Server(ServerView {
            players: count,
            ..view(ServerState::Online, 1, Some("2026-10-27T20:00:00Z"))
        }),
    )
}

#[test]
fn a_scheduled_restart_that_comes_while_no_one_is_online_is_skipped_when_the_rule_is_on() {
    let mut sim = Sim::running(empty_rule(true), "2026-10-27T20:00:00Z", "2026-10-28T02:00:00Z");
    online(&mut sim, "2026-10-28T02:00:00Z", Some(0));

    let log = sim.run_until("2026-10-28T03:30:00Z");

    assert_eq!(restarts(&log), []);
    assert!(log.iter().any(|(now, effect)| *now == ts("2026-10-28T03:00:00Z")
        && matches!(effect, Effect::EmptySkipped(target) if target.at == ts("2026-10-28T03:00:00Z"))));
    assert_eq!(
        announcements(&log).last().map(|(_, event)| event.clone()),
        Some(BridgeEvent::RestartSkipped {
            at: ts("2026-10-28T03:00:00Z").as_millisecond(),
            by: OBSERVER.to_owned(),
            reason: RestartSource::Schedule,
        }),
        "resources that heard the warnings hear that it is off"
    );
    assert_eq!(sim.next(), Some(ts("2026-10-28T15:00:00Z")));
    assert_eq!(sim.state.plan.settled, Some(ts("2026-10-28T03:00:00Z")));
}

#[test]
fn a_scheduled_restart_still_happens_with_someone_online_a_count_unknown_or_the_rule_off() {
    for (on, count) in [(true, Some(1)), (true, None), (false, Some(0))] {
        let mut sim = Sim::running(empty_rule(on), "2026-10-27T20:00:00Z", "2026-10-28T02:00:00Z");
        online(&mut sim, "2026-10-28T02:00:00Z", count);

        let log = sim.run_until("2026-10-28T03:00:00Z");

        assert_eq!(restarts(&log), [ts("2026-10-28T03:00:00Z")], "{on} {count:?}");
    }
}

#[test]
fn the_count_that_matters_is_the_one_when_the_restart_comes() {
    let mut sim = Sim::running(empty_rule(true), "2026-10-27T20:00:00Z", "2026-10-28T02:00:00Z");
    online(&mut sim, "2026-10-28T02:00:00Z", Some(0));
    sim.run_until("2026-10-28T02:59:00Z");
    online(&mut sim, "2026-10-28T02:59:00Z", Some(2));

    let log = sim.run_until("2026-10-28T03:00:00Z");

    assert_eq!(restarts(&log), [ts("2026-10-28T03:00:00Z")]);
}

#[test]
fn the_empty_rule_leaves_a_planned_single_restart_alone() {
    let mut sim = Sim::running(empty_rule(true), "2026-10-27T20:00:00Z", "2026-10-28T01:00:00Z");
    online(&mut sim, "2026-10-28T01:00:00Z", Some(0));
    sim.send(Input::OneOff {
        at: ts("2026-10-28T01:30:00Z"),
        replace_next: None,
        message: None,
        by: "ada".to_owned(),
    });

    let log = sim.run_until("2026-10-28T01:30:00Z");

    assert_eq!(restarts(&log), [ts("2026-10-28T01:30:00Z")]);
}

fn memory_rule(limit_mb: u32) -> Settings {
    let mut settings = paris(&["04:00", "16:00"]);
    settings.stored.memory_limit_mb = limit_mb;
    settings
}

/// A sample every five seconds, from `from` for `seconds`.
fn samples(sim: &mut Sim, from: &str, seconds: i64, bytes: u64) -> Vec<(Timestamp, Effect)> {
    let start = ts(from);
    let mut seen = Vec::new();
    for offset in (0..=seconds).step_by(5) {
        let now = start + SignedDuration::from_secs(offset);
        sim.now = now;
        seen.extend(
            sim.send(Input::Memory { bytes })
                .into_iter()
                .map(|effect| (now, effect)),
        );
    }
    seen
}

fn planned(log: &[(Timestamp, Effect)]) -> Vec<(Timestamp, Timestamp)> {
    log.iter()
        .filter_map(|(now, effect)| match effect {
            Effect::MemoryPlanned { at, .. } => Some((*now, *at)),
            _ => None,
        })
        .collect()
}

#[test]
fn memory_past_the_limit_for_a_minute_plans_one_restart_ten_minutes_ahead_with_its_warnings() {
    let mut sim = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");

    let early = samples(&mut sim, "2026-10-28T09:00:00Z", 55, 9 * GIB);
    let held = samples(&mut sim, "2026-10-28T09:01:00Z", 0, 9 * GIB);

    assert_eq!(planned(&early), []);
    let memory = MemoryRestart {
        bytes: 9 * GIB,
        limit_mb: 8192,
    };
    assert_eq!(
        held.iter().map(|(_, effect)| effect.clone()).collect::<Vec<_>>(),
        [
            Effect::MemoryPlanned {
                at: ts("2026-10-28T09:11:00Z"),
                memory,
                previous_at: None,
            },
            Effect::Announce(BridgeEvent::RestartScheduled {
                at: ts("2026-10-28T09:11:00Z").as_millisecond(),
                seconds_remaining: 600,
                reason: RestartSource::OneOff,
                message: None,
            }),
            Effect::Persist,
        ]
    );
    assert_eq!(
        sim.status().one_off,
        Some(OneOffRestart {
            at: ts("2026-10-28T09:11:00Z"),
            by: OBSERVER.to_owned(),
            memory: Some(memory),
            replaces: None,
            message: None,
        })
    );
    let log = sim.run_until("2026-10-28T09:11:00Z");
    assert_eq!(restarts(&log), [ts("2026-10-28T09:11:00Z")]);
}

#[test]
fn a_dip_under_the_limit_or_a_gap_in_the_samples_starts_the_minute_again() {
    let mut sim = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");

    let mut log = samples(&mut sim, "2026-10-28T09:00:00Z", 40, 9 * GIB);
    log.extend(samples(&mut sim, "2026-10-28T09:00:45Z", 0, 8 * GIB));
    log.extend(samples(&mut sim, "2026-10-28T09:00:50Z", 40, 9 * GIB));
    log.extend(samples(&mut sim, "2026-10-28T09:02:05Z", 40, 9 * GIB));

    assert_eq!(
        planned(&log),
        [],
        "8 GiB is not past 8192 MB, and 09:01:30 to 09:02:05 is a gap"
    );
    let held = samples(&mut sim, "2026-10-28T09:02:50Z", 15, 9 * GIB);
    assert_eq!(
        planned(&held),
        [(ts("2026-10-28T09:03:05Z"), ts("2026-10-28T09:13:05Z"))]
    );
}

#[test]
fn a_run_gets_one_memory_restart_which_staff_may_cancel() {
    let mut sim = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");
    samples(&mut sim, "2026-10-28T09:00:00Z", 60, 9 * GIB);

    let cancelled = sim.at(
        "2026-10-28T09:02:00Z",
        Input::CancelOneOff { by: "ada".to_owned() },
    );
    let later = samples(&mut sim, "2026-10-28T09:02:05Z", 300, 10 * GIB);

    assert!(cancelled.contains(&Effect::Applied(Applied::Cancelled {
        at: ts("2026-10-28T09:11:00Z"),
        restored: None,
    })));
    assert_eq!(planned(&later), []);
    assert_eq!(sim.status().one_off, None);

    sim.server(
        "2026-10-28T09:08:00Z",
        ServerState::Starting,
        2,
        Some("2026-10-28T09:08:00Z"),
    );
    sim.server(
        "2026-10-28T09:08:30Z",
        ServerState::Online,
        2,
        Some("2026-10-28T09:08:00Z"),
    );
    let young = samples(&mut sim, "2026-10-28T09:10:00Z", 120, 9 * GIB);
    let next_run = samples(&mut sim, "2026-10-28T10:08:00Z", 60, 9 * GIB);
    assert_eq!(
        planned(&young),
        [],
        "a run that holds as much in its first hour is not leaking"
    );
    assert_eq!(
        planned(&next_run),
        [(ts("2026-10-28T10:09:00Z"), ts("2026-10-28T10:19:00Z"))]
    );
}

#[test]
fn shorter_memory_timings_settle_a_run_and_bring_its_restart_as_soon_as_they_say() {
    let mut settings = memory_rule(8192);
    settings.memory_settled = SignedDuration::from_secs(20);
    settings.memory_lead = SignedDuration::from_secs(20);
    let mut sim = Sim::running(settings, "2026-10-28T09:00:00Z", "2026-10-28T09:00:00Z");

    let young = samples(&mut sim, "2026-10-28T09:00:00Z", 15, 9 * GIB);
    let settled = samples(&mut sim, "2026-10-28T09:00:20Z", 60, 9 * GIB);

    assert_eq!(planned(&young), []);
    assert_eq!(
        planned(&settled),
        [(ts("2026-10-28T09:01:20Z"), ts("2026-10-28T09:01:40Z"))]
    );
    let log = sim.run_until("2026-10-28T09:01:40Z");
    assert_eq!(restarts(&log), [ts("2026-10-28T09:01:40Z")]);
}

#[test]
fn no_memory_restart_is_planned_with_a_restart_due_within_ten_minutes_the_rule_off_or_the_server_starting() {
    let mut soon = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T02:51:00Z");
    assert_eq!(
        planned(&samples(&mut soon, "2026-10-28T02:51:00Z", 120, 9 * GIB)),
        []
    );

    let mut off = Sim::running(memory_rule(0), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");
    assert_eq!(
        planned(&samples(&mut off, "2026-10-28T09:00:00Z", 120, 90 * GIB)),
        []
    );

    let mut starting = Sim::new(memory_rule(8192), "2026-10-28T09:00:00Z");
    starting.server(
        "2026-10-28T09:00:00Z",
        ServerState::Starting,
        1,
        Some("2026-10-28T09:00:00Z"),
    );
    assert_eq!(
        planned(&samples(&mut starting, "2026-10-28T09:00:00Z", 120, 9 * GIB)),
        []
    );
}

#[test]
fn a_memory_restart_comes_in_place_of_a_later_single_restart_and_of_what_that_one_replaced() {
    let mut sim = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");
    sim.send(in_place("2026-10-28T10:00:00Z"));

    let log = samples(&mut sim, "2026-10-28T09:00:00Z", 60, 9 * GIB);

    assert!(log.iter().any(|(_, effect)| matches!(
        effect,
        Effect::MemoryPlanned { previous_at: Some(previous), .. } if *previous == ts("2026-10-28T10:00:00Z")
    )));
    assert_eq!(sim.next(), Some(ts("2026-10-28T09:11:00Z")));
    assert_eq!(replaced(&sim), Some(ts("2026-10-28T15:00:00Z")));
}

#[test]
fn resources_that_heard_of_a_single_restart_hear_that_the_memory_one_comes_in_its_place() {
    let mut sim = Sim::running(memory_rule(8192), "2026-10-27T20:00:00Z", "2026-10-28T09:00:00Z");
    let planned = sim.send(planned_for("2026-10-28T09:20:00Z", Some("Garage update")));
    assert!(
        planned
            .iter()
            .any(|effect| matches!(effect, Effect::Announce(BridgeEvent::RestartScheduled { .. }))),
        "{planned:?}"
    );

    let log = samples(&mut sim, "2026-10-28T09:00:00Z", 60, 9 * GIB);

    assert!(
        log.iter().any(|(_, effect)| *effect
            == Effect::Announce(BridgeEvent::RestartRescheduled {
                at: ts("2026-10-28T09:11:00Z").as_millisecond(),
                previous_at: ts("2026-10-28T09:20:00Z").as_millisecond(),
                by: OBSERVER.to_owned(),
                reason: RestartSource::OneOff,
                message: None,
            })),
        "{log:?}"
    );
}
