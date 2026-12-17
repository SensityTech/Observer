//! The recordings under way: what came of each part, until every part is done or the wait is over.
//! No clock, disk or network of their own: the service hands the instant to every call, and what
//! the view's resource answered to [`Pending::take`].

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use jiff::Timestamp;
use observer_domain::recordings::RecordingRole;
use observer_fxserver::views::Death;
use tokio::time::Instant;

/// How long a recording waits for its parts after the death is first heard of: a game sends five
/// minutes of its view, base64 over its own connection at 256 KiB a second, in about 85 seconds.
pub(crate) const WAIT: Duration = Duration::from_secs(180);
/// What one part may weigh: five minutes at half a megabit a second are under twenty mebibytes.
pub(crate) const MAX_PART: usize = 64 * 1024 * 1024;
/// The recordings already written whose late parts are left aside rather than begun again.
const REMEMBERED: usize = 256;

/// A player of a death, as Observer knew them when it heard of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Party {
    pub net_id: u32,
    pub license: Option<String>,
    pub name: Option<String>,
}

impl Party {
    fn unknown(net_id: u32) -> Self {
        Self {
            net_id,
            license: None,
            name: None,
        }
    }
}

/// What the service knows as a death is heard of.
pub(crate) struct Context<'a> {
    /// The players asked to keep their view at the last ask.
    pub buffered: &'a [Party],
    pub connected: &'a [Party],
    /// Whether the killer's view goes into a recording.
    pub killer: bool,
}

impl Context<'_> {
    fn who(&self, net_id: u32) -> Party {
        self.connected
            .iter()
            .chain(self.buffered)
            .find(|party| party.net_id == net_id)
            .cloned()
            .unwrap_or_else(|| Party::unknown(net_id))
    }

    fn buffers(&self, net_id: u32) -> bool {
        self.buffered.iter().any(|party| party.net_id == net_id)
    }
}

#[derive(Default)]
struct Part {
    bytes: Vec<u8>,
    done: bool,
    /// More came than a part may weigh: the rest is left out.
    full: bool,
}

struct Recording {
    id: String,
    heard: Instant,
    at: Timestamp,
    victim: Party,
    killer: Option<Party>,
    cause: Option<String>,
    /// The parts Observer expects, from the players it asked to keep their view.
    expected: BTreeSet<RecordingRole>,
    parts: BTreeMap<RecordingRole, Part>,
}

impl Recording {
    fn roles(&self) -> impl Iterator<Item = &RecordingRole> {
        self.expected.iter().chain(self.parts.keys())
    }

    fn is_done(&self) -> bool {
        self.roles().next().is_some()
            && self
                .roles()
                .all(|role| self.parts.get(role).is_some_and(|part| part.done))
    }

    fn finish(self) -> Finished {
        let complete = self.is_done();
        Finished {
            id: self.id,
            at: self.at,
            victim: self.victim,
            killer: self.killer,
            cause: self.cause,
            parts: self
                .parts
                .into_iter()
                .filter(|(_, part)| !part.bytes.is_empty())
                .map(|(role, part)| (role, part.bytes))
                .collect(),
            complete,
        }
    }
}

/// A recording whose parts are all in, or whose wait is over: what is left is to write it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finished {
    pub id: String,
    pub at: Timestamp,
    pub victim: Party,
    pub killer: Option<Party>,
    pub cause: Option<String>,
    /// The parts that brought something, as they came.
    pub parts: Vec<(RecordingRole, Vec<u8>)>,
    /// Every part expected or begun came whole.
    pub complete: bool,
}

#[derive(Default)]
pub(crate) struct Pending {
    recordings: Vec<Recording>,
    written: VecDeque<String>,
}

impl Pending {
    pub(crate) fn is_empty(&self) -> bool {
        self.recordings.is_empty()
    }

    /// Adds what the resource answered, and hands back the recordings now done.
    pub(crate) fn take(
        &mut self,
        deaths: Vec<Death>,
        context: &Context<'_>,
        now: Instant,
        wall: Timestamp,
    ) -> Vec<Finished> {
        for death in deaths {
            if self.written.contains(&death.id) {
                continue;
            }
            let at = if let Some(at) = self
                .recordings
                .iter()
                .position(|recording| recording.id == death.id)
            {
                at
            } else {
                let mut expected = BTreeSet::new();
                if context.buffers(death.victim) {
                    expected.insert(RecordingRole::Victim);
                }
                if context.killer && death.killer.is_some_and(|killer| context.buffers(killer)) {
                    expected.insert(RecordingRole::Killer);
                }
                self.recordings.push(Recording {
                    id: death.id.clone(),
                    heard: now,
                    at: death.at.unwrap_or(wall),
                    victim: context.who(death.victim),
                    killer: death.killer.map(|killer| context.who(killer)),
                    cause: death.cause.clone(),
                    expected,
                    parts: BTreeMap::new(),
                });
                self.recordings.len() - 1
            };
            let recording = &mut self.recordings[at];
            for part in death.parts {
                if part.role == RecordingRole::Killer && !context.killer {
                    continue;
                }
                let kept = recording.parts.entry(part.role).or_default();
                if kept.full || kept.bytes.len() + part.bytes.len() > MAX_PART {
                    kept.full = true;
                } else {
                    kept.bytes.extend_from_slice(&part.bytes);
                }
                kept.done |= part.done;
            }
        }
        self.finish(Recording::is_done)
    }

    /// Hands back the recordings that waited long enough, with what came.
    pub(crate) fn tick(&mut self, now: Instant) -> Vec<Finished> {
        self.finish(|recording| now.saturating_duration_since(recording.heard) >= WAIT)
    }

    /// Hands back every recording, as Observer stops.
    pub(crate) fn drain(&mut self) -> Vec<Finished> {
        self.finish(|_| true)
    }

    fn finish(&mut self, done: impl Fn(&Recording) -> bool) -> Vec<Finished> {
        let (finished, waiting): (Vec<Recording>, Vec<Recording>) = std::mem::take(&mut self.recordings)
            .into_iter()
            .partition(|recording| done(recording));
        self.recordings = waiting;
        finished
            .into_iter()
            .map(|recording| {
                if self.written.len() == REMEMBERED {
                    self.written.pop_front();
                }
                self.written.push_back(recording.id.clone());
                recording.finish()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use observer_fxserver::views::{Bytes, DeathPart};

    use super::*;

    const VICTIM: RecordingRole = RecordingRole::Victim;
    const KILLER: RecordingRole = RecordingRole::Killer;

    fn party(net_id: u32, name: &str) -> Party {
        Party {
            net_id,
            license: Some(format!("license:{net_id:040}")),
            name: Some(name.to_owned()),
        }
    }

    fn death(id: &str, victim: u32, killer: Option<u32>, parts: &[(RecordingRole, bool, &[u8])]) -> Death {
        Death {
            id: id.to_owned(),
            victim,
            killer,
            cause: None,
            at: None,
            parts: parts
                .iter()
                .map(|&(role, done, bytes)| DeathPart {
                    role,
                    done,
                    bytes: Bytes::copy_from_slice(bytes),
                })
                .collect(),
        }
    }

    fn take(pending: &mut Pending, death: Death, context: &Context<'_>, now: Instant) -> Vec<Finished> {
        pending.take(vec![death], context, now, Timestamp::UNIX_EPOCH)
    }

    #[test]
    fn a_recording_waits_for_every_part_of_a_marked_player_then_comes_whole() {
        let buffered = [party(3, "Kaito"), party(12, "Mira")];
        let context = Context {
            buffered: &buffered,
            connected: &buffered,
            killer: true,
        };
        let now = Instant::now();
        let mut pending = Pending::default();

        let first = take(
            &mut pending,
            death("r1", 3, Some(12), &[(VICTIM, false, b"ab")]),
            &context,
            now,
        );
        assert_eq!(first, []);
        let parts: &[(RecordingRole, bool, &[u8])] = &[(VICTIM, true, b"c"), (KILLER, true, b"xy")];
        let second = take(&mut pending, death("r1", 3, Some(12), parts), &context, now);

        assert_eq!(second.len(), 1);
        let finished = &second[0];
        assert!(finished.complete);
        assert_eq!(finished.victim.name.as_deref(), Some("Kaito"));
        assert_eq!(
            finished.killer.as_ref().and_then(|killer| killer.name.as_deref()),
            Some("Mira")
        );
        assert_eq!(
            finished.parts,
            [(VICTIM, b"abc".to_vec()), (KILLER, b"xy".to_vec())]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn late_parts_of_a_written_recording_are_left_aside() {
        let buffered = [party(3, "Kaito")];
        let context = Context {
            buffered: &buffered,
            connected: &buffered,
            killer: true,
        };
        let now = Instant::now();
        let mut pending = Pending::default();
        let done = take(
            &mut pending,
            death("r1", 3, None, &[(VICTIM, true, b"a")]),
            &context,
            now,
        );
        assert_eq!(done.len(), 1);

        let late = take(
            &mut pending,
            death("r1", 3, None, &[(VICTIM, true, b"b")]),
            &context,
            now,
        );
        assert_eq!(late, []);
        assert!(pending.is_empty());
    }

    #[test]
    fn a_marked_killer_s_view_waits_unless_the_settings_leave_it_out() {
        let buffered = [party(12, "Mira")];
        let connected = [party(3, "Kaito"), party(12, "Mira")];
        let now = Instant::now();
        let mut pending = Pending::default();
        let without = Context {
            buffered: &buffered,
            connected: &connected,
            killer: false,
        };
        let parts: &[(RecordingRole, bool, &[u8])] = &[(KILLER, true, b"xy")];
        assert_eq!(
            take(&mut pending, death("r1", 3, Some(12), parts), &without, now),
            []
        );
        let timed_out = pending.tick(now + WAIT);
        assert_eq!(timed_out.len(), 1);
        assert_eq!(timed_out[0].parts, []);
        assert!(!timed_out[0].complete);

        let with = Context {
            killer: true,
            ..without
        };
        let finished = take(&mut pending, death("r2", 3, Some(12), parts), &with, now);
        assert_eq!(finished.len(), 1);
        assert_eq!(finished[0].victim.name.as_deref(), Some("Kaito"));
        assert_eq!(finished[0].parts, [(KILLER, b"xy".to_vec())]);
        assert!(finished[0].complete);
    }

    #[test]
    fn a_part_that_never_ends_is_written_as_it_came_once_the_wait_is_over() {
        let buffered = [party(3, "Kaito"), party(12, "Mira")];
        let context = Context {
            buffered: &buffered,
            connected: &buffered,
            killer: true,
        };
        let now = Instant::now();
        let mut pending = Pending::default();
        take(
            &mut pending,
            death("r1", 3, Some(12), &[(VICTIM, true, b"ab")]),
            &context,
            now,
        );

        assert_eq!(pending.tick(now + WAIT - Duration::from_secs(1)), []);
        let finished = pending.tick(now + WAIT);
        assert_eq!(finished.len(), 1);
        assert!(!finished[0].complete);
        assert_eq!(finished[0].parts, [(VICTIM, b"ab".to_vec())]);
    }

    #[test]
    fn a_player_gone_before_the_death_was_heard_of_keeps_what_the_ask_knew() {
        let buffered = [party(3, "Kaito")];
        let context = Context {
            buffered: &buffered,
            connected: &[],
            killer: true,
        };
        let mut pending = Pending::default();
        let parts: &[(RecordingRole, bool, &[u8])] = &[(VICTIM, true, b"a")];
        let finished = take(
            &mut pending,
            death("r1", 3, Some(40), parts),
            &context,
            Instant::now(),
        );
        assert_eq!(finished[0].victim, party(3, "Kaito"));
        assert_eq!(finished[0].killer, Some(Party::unknown(40)));
    }
}
