//! The player views' resource, played. A started folder of `system_resources` whose `server.js`
//! reads `observer_view_key` is it; Observer asks it on `/<resource>/pull` for the views it wants,
//! as it asks the real one. No game captures anything here: each watched player plays
//! `fixtures/view.bin`, four seconds of a test card that Chromium encoded to VP8 through `WebCodecs`
//! from `fixtures/view.html`, in a loop and at its own pace.
//!
//! `fake_view` says what the watched games do: `live` (the default), `silent` (they never upload),
//! `unsupported` (they report they cannot encode), `stalls` (they upload three seconds, then
//! nothing). Nothing here was measured on a real FXServer with a real player.
//!
//! The players an ask's `buffer` names keep their view, which the script says on the console
//! (`buffering <id>`, `unbuffered <id>`); `fake_die <victim> [killer]` is a death, which the next
//! answer reports with the clip, whole, as the view of each of the two that keeps one.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

const CLIP: &[u8] = include_bytes!("../fixtures/view.bin");
const RECORD_HEAD: usize = 13;
const SETTINGS: u8 = 2;
const STALLS_AFTER_MS: u128 = 3000;

/// The script's convar and header, as `resource/observer_view/server.js` reads them.
pub const KEY_CONVAR: &str = "observer_view_key";
pub const KEY_HEADER: &str = "x-observer-key";

struct Clip {
    settings: Vec<u8>,
    /// Each frame's kind, timestamp in microseconds and bytes.
    frames: Vec<(u8, i64, Vec<u8>)>,
    /// What one loop lasts, in microseconds.
    length_us: i64,
}

fn load() -> Clip {
    let mut settings = Vec::new();
    let mut frames = Vec::new();
    let mut at = 0;
    while at + RECORD_HEAD <= CLIP.len() {
        let kind = CLIP[at];
        let timestamp = i64::from_le_bytes(CLIP[at + 1..at + 9].try_into().unwrap_or_default());
        let length = u32::from_le_bytes(CLIP[at + 9..at + 13].try_into().unwrap_or_default()) as usize;
        let end = (at + RECORD_HEAD + length).min(CLIP.len());
        if kind == SETTINGS {
            settings = CLIP[at..end].to_vec();
        } else {
            frames.push((kind, timestamp, CLIP[at + RECORD_HEAD..end].to_vec()));
        }
        at = end;
    }
    let step = frames.get(1).map_or(100_000, |frame| frame.1);
    let length_us = frames.last().map_or(0, |frame| frame.1) + step;
    Clip {
        settings,
        frames,
        length_us,
    }
}

struct Running {
    player: u32,
    started: Instant,
    /// Frames sent, every loop counted.
    sent: usize,
    ended: Option<&'static str>,
}

/// A death the next answer reports.
struct Death {
    id: String,
    victim: u32,
    killer: Option<u32>,
    at_ms: u128,
    roles: Vec<&'static str>,
}

#[derive(Default)]
pub struct Views {
    resource: Mutex<Option<String>>,
    running: Mutex<HashMap<String, Running>>,
    clip: Mutex<Option<Clip>>,
    buffered: Mutex<BTreeSet<u32>>,
    deaths: Mutex<Vec<Death>>,
    recorded: Mutex<u32>,
}

impl Views {
    pub fn started(&self, resource: &str) {
        *self.resource.lock().unwrap_or_else(PoisonError::into_inner) = Some(resource.to_owned());
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.buffered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.deaths.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// A death the script hears of from the victim's game: a recording of the views kept, or
    /// none when neither of the two keeps one. Says which on the console.
    pub fn die(&self, victim: u32, killer: Option<u32>) {
        let buffered = self.buffered.lock().unwrap_or_else(PoisonError::into_inner);
        let mut roles = Vec::new();
        if buffered.contains(&victim) {
            roles.push("victim");
        }
        if killer.is_some_and(|killer| buffered.contains(&killer)) {
            roles.push("killer");
        }
        drop(buffered);
        if roles.is_empty() {
            crate::console::script("observer_view", &format!("no recording of {victim}"));
            return;
        }
        let id = {
            let mut recorded = self.recorded.lock().unwrap_or_else(PoisonError::into_inner);
            *recorded += 1;
            format!("fake{}", *recorded)
        };
        crate::console::script("observer_view", &format!("recording {id}"));
        let at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        self.deaths
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Death {
                id,
                victim,
                killer,
                at_ms,
                roles,
            });
    }

    /// Follows the players the ask names, those connected, and says who begins or stops.
    fn buffer(&self, asked: &Value, holds: &dyn Fn(u32, Option<&str>) -> bool) {
        let named: BTreeSet<u32> = asked["buffer"]["players"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|player| u32::try_from(player.as_u64()?).ok())
            .filter(|&player| holds(player, None))
            .collect();
        let mut buffered = self.buffered.lock().unwrap_or_else(PoisonError::into_inner);
        for player in named.difference(&buffered) {
            crate::console::script("observer_view", &format!("buffering {player}"));
        }
        for player in buffered.difference(&named) {
            crate::console::script("observer_view", &format!("unbuffered {player}"));
        }
        *buffered = named;
    }

    /// The deaths heard of since the last ask, each view kept a part sent whole.
    fn recordings(&self, clip: &Clip) -> Vec<Value> {
        let mut records = clip.settings.clone();
        for (kind, timestamp, bytes) in &clip.frames {
            records.push(*kind);
            records.extend_from_slice(&timestamp.to_le_bytes());
            records.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
            records.extend_from_slice(bytes);
        }
        let encoded = crate::http::base64(&records);
        std::mem::take(&mut *self.deaths.lock().unwrap_or_else(PoisonError::into_inner))
            .into_iter()
            .map(|death| {
                let parts: Vec<Value> = death
                    .roles
                    .iter()
                    .map(|role| json!({ "role": role, "done": true, "records": encoded }))
                    .collect();
                json!({
                    "id": death.id,
                    "victim": death.victim,
                    "killer": death.killer,
                    "cause": -1_569_615_261,
                    "at": u64::try_from(death.at_ms).unwrap_or(u64::MAX),
                    "parts": parts,
                })
            })
            .collect()
    }

    pub fn stopped(&self, resource: &str) {
        let mut held = self.resource.lock().unwrap_or_else(PoisonError::into_inner);
        if held.as_deref() == Some(resource) {
            *held = None;
        }
    }

    /// Whether `path` is the pull of the resource started now.
    pub fn is_pull(&self, path: &str) -> bool {
        self.resource
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref()
            .is_some_and(|resource| path == format!("/{resource}/pull"))
    }

    /// The script's answer to Observer's ask: `holds` says whether a player is connected under an
    /// id, with a licence when one is asked for.
    pub fn pull(
        &self,
        key: Option<&str>,
        set: Option<&str>,
        body: &[u8],
        holds: &dyn Fn(u32, Option<&str>) -> bool,
        mode: &str,
    ) -> (u16, String) {
        if set.is_none_or(str::is_empty) || key != set {
            return (404, "{}".to_owned());
        }
        let Ok(asked) = serde_json::from_slice::<Value>(body) else {
            return (400, "{}".to_owned());
        };
        let asks = asked["views"].as_array().cloned().unwrap_or_default();
        self.buffer(&asked, holds);
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.retain(|view, _| asks.iter().any(|ask| ask["view"] == view.as_str()));
        for ask in &asks {
            let (Some(view), Some(player)) = (ask["view"].as_str(), ask["player"].as_u64()) else {
                continue;
            };
            let player = u32::try_from(player).unwrap_or(0);
            running.entry(view.to_owned()).or_insert_with(|| Running {
                player,
                started: Instant::now(),
                sent: 0,
                ended: (!holds(player, ask["license"].as_str())).then_some("left"),
            });
        }
        let mut loaded = self.clip.lock().unwrap_or_else(PoisonError::into_inner);
        let clip = loaded.get_or_insert_with(load);
        let views: Vec<Value> = running
            .iter_mut()
            .map(|(view, running)| {
                if running.ended.is_none() && !holds(running.player, None) {
                    running.ended = Some("left");
                }
                if running.ended.is_none() && mode == "unsupported" {
                    running.ended = Some("unsupported");
                }
                let records = match running.ended {
                    Some(_) => Vec::new(),
                    None => due(running, clip, mode),
                };
                let state = match running.ended {
                    Some(_) => "ended",
                    None if running.sent == 0 => "asking",
                    None => "live",
                };
                json!({
                    "view": view,
                    "state": state,
                    "reason": running.ended,
                    "gap": false,
                    "records": crate::http::base64(&records),
                })
            })
            .collect();
        let recordings = self.recordings(clip);
        (
            200,
            json!({ "views": views, "recordings": recordings }).to_string(),
        )
    }
}

/// The records a view owes since the last ask, at the clip's pace, every loop after the first
/// starting from a key frame with its timestamps carried on.
fn due(running: &mut Running, clip: &Clip, mode: &str) -> Vec<u8> {
    let elapsed = running.started.elapsed();
    if mode == "silent" || clip.frames.is_empty() {
        return Vec::new();
    }
    if mode == "stalls" && elapsed.as_millis() > STALLS_AFTER_MS {
        return Vec::new();
    }
    let elapsed_us = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX);
    let mut records = Vec::new();
    if running.sent == 0 {
        records.extend_from_slice(&clip.settings);
    }
    loop {
        let round = running.sent / clip.frames.len();
        let (kind, timestamp, bytes) = &clip.frames[running.sent % clip.frames.len()];
        let at = i64::try_from(round).unwrap_or(0) * clip.length_us + timestamp;
        if at > elapsed_us {
            break;
        }
        records.push(*kind);
        records.extend_from_slice(&at.to_le_bytes());
        records.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
        records.extend_from_slice(bytes);
        running.sent += 1;
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clip_starts_with_its_settings_then_a_key_frame() {
        let clip = load();
        assert_eq!(clip.settings[0], SETTINGS);
        assert_eq!(clip.frames[0].0, 1);
        assert_eq!(clip.frames.len(), 40);
        assert_eq!(clip.length_us, 4_000_000);
        assert!(clip.frames[20].0 == 1, "a key frame every two seconds");
    }
}
