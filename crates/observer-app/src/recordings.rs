//! Death recordings: the players the staff mark keep the last minutes of their view in their game,
//! through the player views' resource, and a death where one of them is the victim or the killer
//! sends Observer those minutes. The views' relay asks the resource and hands this service what
//! came; this service keeps the marks, writes each recording's parts under the server's data
//! folder, `recordings/<id>/<role>.pov`, and applies the retention as each one is written.

mod pending;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use observer_domain::audit::{ActorKind, AuditAction};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::features::Feature;
use observer_domain::recordings::{
    self as domain, KEEP, MAX_NOTE, MINUTES, Recording, RecordingList, RecordingMark, RecordingRole,
    RecordingsLive, RecordingsSettings,
};
use observer_fxserver::views::{BUFFER_QUALITY, BufferAsk, Death, is_recording_id, whole_records};
use observer_store::recordings::{self as stored, NewMark, NewRecording};
use observer_store::{Database, StoreError};
use serde_json::json;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;
use tokio_util::task::TaskTracker;
use tracing::{info, warn};

use self::pending::{Context, Finished, Party, Pending};
use crate::audit::Record;
use crate::bans::ConnectedPlayer;
use crate::{Caller, Clock, Error, Features};

pub struct RecordingsSetup {
    pub db: Database,
    pub clock: Clock,
    pub server: Arc<str>,
    /// The server's data folder: Observer's own for the default server.
    pub data_dir: PathBuf,
    pub features: Features,
}

/// The death recordings of one server. Clones share it.
#[derive(Clone)]
pub struct Recordings {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    server: Arc<str>,
    dir: PathBuf,
    features: Features,
    state: Mutex<State>,
    live: watch::Sender<RecordingsLive>,
    /// Told when a mark changes, for the relay to ask the marked players' games at once.
    marked: Notify,
    tasks: TaskTracker,
}

#[derive(Default)]
struct State {
    marks: HashSet<String>,
    settings: RecordingsSettings,
    /// The players whose game was asked to keep its view at the last ask.
    buffered: Vec<Party>,
    pending: Pending,
}

impl Recordings {
    pub async fn new(setup: RecordingsSetup) -> Result<Self, Error> {
        let server = Arc::clone(&setup.server);
        let (marks, settings) = setup
            .db
            .read(move |conn| -> Result<_, StoreError> {
                Ok((stored::marks(conn, &server)?, stored::settings(conn, &server)?))
            })
            .await?;
        Ok(Self {
            inner: Arc::new(Inner {
                db: setup.db,
                clock: setup.clock,
                server: setup.server,
                dir: setup.data_dir.join("recordings"),
                features: setup.features,
                state: Mutex::new(State {
                    marks: marks.into_iter().map(|mark| mark.license).collect(),
                    settings,
                    ..State::default()
                }),
                live: watch::Sender::new(RecordingsLive::default()),
                marked: Notify::new(),
                tasks: TaskTracker::new(),
            }),
        })
    }

    fn server(&self) -> Arc<str> {
        Arc::clone(&self.inner.server)
    }

    /// A number that moves whenever the recordings or the marks change.
    pub fn live(&self) -> watch::Receiver<RecordingsLive> {
        self.inner.live.subscribe()
    }

    /// The server's recordings, newest first.
    pub async fn list(&self) -> Result<RecordingList, Error> {
        let server = self.server();
        let keep = self.inner.state().settings.keep;
        let (recordings, used_bytes) = self
            .inner
            .db
            .read(move |conn| -> Result<_, StoreError> {
                Ok((stored::list(conn, &server)?, stored::used_bytes(conn, &server)?))
            })
            .await?;
        Ok(RecordingList {
            recordings,
            keep,
            used_bytes,
        })
    }

    pub async fn get(&self, id: &str) -> Result<Recording, Error> {
        let server = self.server();
        let id = id.to_owned();
        self.inner
            .db
            .read(move |conn| stored::get(conn, &server, &id))
            .await?
            .ok_or_else(|| ErrorCode::RecordingNotFound.into())
    }

    /// The records of one part of a recording, as the player's game sent them. Each read is in the
    /// audit log.
    pub async fn part(&self, caller: &Caller, id: &str, role: &str) -> Result<Vec<u8>, Error> {
        let role = RecordingRole::from_name(role).ok_or(ErrorCode::RecordingNotFound)?;
        let recording = self.get(id).await?;
        if !recording.parts.contains(&role) {
            return Err(ErrorCode::RecordingNotFound.into());
        }
        let path = self
            .inner
            .dir
            .join(&recording.id)
            .join(format!("{}.pov", role.as_str()));
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(ErrorCode::RecordingNotFound.into());
            }
            Err(error) => return Err(error.into()),
        };
        let record = Record::by(caller, AuditAction::RecordingViewed)
            .target(&recording.id)
            .details(json!({ "role": role.as_str() }));
        let now = self.inner.clock.now();
        self.inner.db.write(move |tx| record.write(tx, now)).await?;
        Ok(bytes)
    }

    /// Keeps a recording from the retention, or gives it back to it.
    pub async fn set_kept(&self, caller: &Caller, id: &str, kept: bool) -> Result<Recording, Error> {
        let before = self.get(id).await?;
        if before.kept != kept {
            let record = Record::by(caller, AuditAction::RecordingKept)
                .target(&before.id)
                .details(json!({ "kept": kept }));
            let now = self.inner.clock.now();
            let server = self.server();
            let id = before.id.clone();
            let changed = self
                .inner
                .db
                .write(move |tx| -> Result<bool, Error> {
                    let changed = stored::set_kept(tx, &server, &id, kept)?;
                    if changed {
                        record.write(tx, now)?;
                    }
                    Ok(changed)
                })
                .await?;
            if !changed {
                return Err(ErrorCode::RecordingNotFound.into());
            }
            self.inner.changed();
        }
        self.get(id).await
    }

    pub async fn delete(&self, caller: &Caller, id: &str) -> Result<(), Error> {
        let recording = self.get(id).await?;
        let record = Record::by(caller, AuditAction::RecordingDeleted).target(&recording.id);
        let now = self.inner.clock.now();
        let server = self.server();
        let id = recording.id.clone();
        let deleted = self
            .inner
            .db
            .write(move |tx| -> Result<bool, Error> {
                let deleted = stored::delete(tx, &server, &id)?;
                if deleted {
                    record.write(tx, now)?;
                }
                Ok(deleted)
            })
            .await?;
        if !deleted {
            return Err(ErrorCode::RecordingNotFound.into());
        }
        self.inner.remove_files(vec![recording.id]).await;
        self.inner.changed();
        Ok(())
    }

    /// The server's marked players, latest marked first.
    pub async fn marks(&self) -> Result<Vec<RecordingMark>, Error> {
        let server = self.server();
        Ok(self
            .inner
            .db
            .read(move |conn| stored::marks(conn, &server))
            .await?)
    }

    /// Marks the player of `license`, or changes the note of their mark.
    pub async fn mark(
        &self,
        caller: &Caller,
        license: &str,
        note: Option<String>,
    ) -> Result<RecordingMark, Error> {
        let license = domain::license(license).ok_or(ErrorCode::InvalidRequest)?;
        let note = note
            .map(|note| note.trim().to_owned())
            .filter(|note| !note.is_empty());
        if note.as_ref().is_some_and(|note| note.chars().count() > MAX_NOTE) {
            return Err(ApiError::new(ErrorCode::InvalidRequest)
                .with("max", MAX_NOTE)
                .into());
        }
        let record = Record::by(caller, AuditAction::RecordingMarkSet)
            .target(&license)
            .details(json!({ "note": note }));
        let now = self.inner.clock.now();
        let server = self.server();
        let by_user = (!caller.hub).then_some(caller.user_id);
        let by_name = caller.username.clone();
        let written = license.clone();
        let mark = self
            .inner
            .db
            .write(move |tx| -> Result<Option<RecordingMark>, Error> {
                stored::set_mark(
                    tx,
                    &NewMark {
                        server: &server,
                        license: &written,
                        by_user,
                        by_name: &by_name,
                        at: now,
                        note: note.as_deref(),
                    },
                )?;
                record.write(tx, now)?;
                Ok(stored::mark_of(tx, &server, &written)?)
            })
            .await?
            .ok_or(ErrorCode::NotFound)?;
        self.inner.state().marks.insert(license);
        self.inner.changed();
        self.inner.marked.notify_one();
        Ok(mark)
    }

    /// Takes the mark off the player of `license`: their game stops keeping its view.
    pub async fn unmark(&self, caller: &Caller, license: &str) -> Result<(), Error> {
        let license = domain::license(license).ok_or(ErrorCode::NotFound)?;
        let record = Record::by(caller, AuditAction::RecordingMarkRemoved).target(&license);
        let now = self.inner.clock.now();
        let server = self.server();
        let removed = license.clone();
        let found = self
            .inner
            .db
            .write(move |tx| -> Result<bool, Error> {
                let found = stored::remove_mark(tx, &server, &removed)?;
                if found {
                    record.write(tx, now)?;
                }
                Ok(found)
            })
            .await?;
        if !found {
            return Err(ErrorCode::NotFound.into());
        }
        self.inner.state().marks.remove(&license);
        self.inner.changed();
        self.inner.marked.notify_one();
        Ok(())
    }

    pub fn settings(&self) -> RecordingsSettings {
        self.inner.state().settings
    }

    /// Changes the minutes the games keep, from the next ask, and how many recordings the server
    /// keeps, from the next recording.
    pub async fn change_settings(&self, caller: &Caller, settings: RecordingsSettings) -> Result<(), Error> {
        if !settings.is_valid() {
            return Err(ApiError::new(ErrorCode::InvalidRecordingsSettings)
                .with("minutes", [*MINUTES.start(), *MINUTES.end()])
                .with("keep", [*KEEP.start(), *KEEP.end()])
                .into());
        }
        let before = self.settings();
        if before == settings {
            return Ok(());
        }
        let record = Record::by(caller, AuditAction::RecordingsSettingsChanged)
            .details(json!({ "from": before, "to": settings }));
        let now = self.inner.clock.now();
        let server = self.server();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                stored::save_settings(tx, &server, &settings)?;
                Ok(record.write(tx, now)?)
            })
            .await?;
        self.inner.state().settings = settings;
        Ok(())
    }

    /// Waits for a mark to change.
    pub(crate) async fn marks_changed(&self) {
        self.inner.marked.notified().await;
    }

    /// Whether the relay has work for the recordings: a marked player connected while the feature
    /// runs, or a recording still waiting for its parts.
    pub(crate) fn wants_relay(&self, connected: &[ConnectedPlayer]) -> bool {
        let state = self.inner.state();
        !state.pending.is_empty()
            || !state.buffered.is_empty()
            || (self.inner.features.runs(Feature::Recordings)
                && connected.iter().any(|player| state.is_marked(player)))
    }

    /// The marked players among those connected, whose games keep their view: `None` when there
    /// are none, or the feature does not run, which has every game stop.
    pub(crate) fn buffer(&self, connected: &[ConnectedPlayer]) -> Option<BufferAsk> {
        let mut state = self.inner.state();
        state.buffered = if self.inner.features.runs(Feature::Recordings) {
            connected
                .iter()
                .filter(|player| state.is_marked(player))
                .map(party)
                .collect()
        } else {
            Vec::new()
        };
        if state.buffered.is_empty() {
            return None;
        }
        Some(BufferAsk {
            players: state.buffered.iter().map(|party| party.net_id).collect(),
            minutes: state.settings.minutes,
            killer: state.settings.killer,
            width: BUFFER_QUALITY.width,
            height: BUFFER_QUALITY.height,
            fps: BUFFER_QUALITY.fps,
            kbps: BUFFER_QUALITY.kbps,
        })
    }

    /// Takes what the games sent of deaths since the last ask, and writes the recordings now
    /// done or done waiting.
    pub(crate) fn take(&self, deaths: Vec<Death>, connected: &[ConnectedPlayer], now: Instant) {
        let finished = {
            let mut state = self.inner.state();
            let connected: Vec<Party> = connected.iter().map(party).collect();
            let State {
                buffered,
                settings,
                pending,
                ..
            } = &mut *state;
            let context = Context {
                buffered,
                connected: &connected,
                killer: settings.killer,
            };
            let mut finished = if deaths.is_empty() {
                Vec::new()
            } else {
                pending.take(deaths, &context, now, self.inner.clock.now())
            };
            finished.extend(pending.tick(now));
            finished
        };
        for recording in finished {
            let inner = Arc::clone(&self.inner);
            self.inner
                .tasks
                .spawn(async move { inner.write(recording).await });
        }
    }

    /// Writes what came of the recordings still waiting, as Observer stops, and waits for every
    /// recording to be written.
    pub async fn close(&self) {
        let finished = self.inner.state().pending.drain();
        for recording in finished {
            self.inner.write(recording).await;
        }
        self.inner.tasks.close();
        self.inner.tasks.wait().await;
    }
}

fn party(player: &ConnectedPlayer) -> Party {
    Party {
        net_id: player.net_id,
        license: player.license.clone(),
        name: player.name.clone(),
    }
}

/// The parts of a recording, each cut to its whole records, and what they last and weigh.
struct Whole {
    parts: Vec<(RecordingRole, Vec<u8>)>,
    seconds: u32,
    bytes: u64,
}

/// `None` when no part holds a whole record.
fn whole(parts: Vec<(RecordingRole, Vec<u8>)>) -> Option<Whole> {
    let mut kept = Whole {
        parts: Vec::new(),
        seconds: 0,
        bytes: 0,
    };
    for (role, mut records) in parts {
        let (length, span) = whole_records(&records);
        records.truncate(length);
        if records.is_empty() {
            continue;
        }
        let seconds = span.map_or(0, |(first, last)| {
            u64::try_from(last.saturating_sub(first))
                .unwrap_or(0)
                .div_ceil(1_000_000)
        });
        kept.seconds = kept.seconds.max(u32::try_from(seconds).unwrap_or(u32::MAX));
        kept.bytes += u64::try_from(records.len()).unwrap_or(u64::MAX);
        kept.parts.push((role, records));
    }
    (!kept.parts.is_empty()).then_some(kept)
}

impl State {
    fn is_marked(&self, player: &ConnectedPlayer) -> bool {
        player
            .license
            .as_deref()
            .and_then(domain::license)
            .is_some_and(|license| self.marks.contains(&license))
    }
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.live.send_modify(|live| live.revision += 1);
    }

    /// Writes a recording's parts, its row and the retention's removals, then the files of what
    /// the retention removed. A recording of which nothing came is left out.
    async fn write(self: &Arc<Self>, mut recording: Finished) {
        if !is_recording_id(&recording.id) {
            return;
        }
        let Some(Whole {
            parts,
            seconds,
            bytes,
        }) = whole(std::mem::take(&mut recording.parts))
        else {
            warn!(recording = %recording.id, "a death sent nothing of the marked players' views; no recording is kept");
            return;
        };
        let roles: Vec<RecordingRole> = parts.iter().map(|(role, _)| *role).collect();
        if let Err(error) = self.write_files(&recording.id, parts).await {
            warn!(recording = %recording.id, %error, "a recording could not be written");
            self.remove_files(vec![recording.id]).await;
            return;
        }
        let server = Arc::clone(&self.server);
        let keep = self.state().settings.keep;
        let now = self.clock.now();
        let id = recording.id.clone();
        let made = Record::operator(ActorKind::System, AuditAction::RecordingMade)
            .on(&server)
            .target(recording.victim.name.clone().unwrap_or_else(|| id.clone()))
            .details(json!({
                "id": id,
                "victim": recording.victim.license,
                "killer": recording.killer.as_ref().and_then(|killer| killer.license.clone()),
                "parts": roles.iter().map(|role| role.as_str()).collect::<Vec<_>>(),
            }));
        let removed = self
            .db
            .write(move |tx| -> Result<Vec<String>, Error> {
                stored::insert(
                    tx,
                    &NewRecording {
                        id: &recording.id,
                        server: &server,
                        at: recording.at,
                        victim_license: recording.victim.license.as_deref(),
                        victim_name: recording.victim.name.as_deref(),
                        killer_license: recording
                            .killer
                            .as_ref()
                            .and_then(|killer| killer.license.as_deref()),
                        killer_name: recording
                            .killer
                            .as_ref()
                            .and_then(|killer| killer.name.as_deref()),
                        cause: recording.cause.as_deref(),
                        seconds,
                        bytes,
                        parts: &roles,
                        complete: recording.complete,
                    },
                )?;
                made.write(tx, now)?;
                let beyond = stored::beyond(tx, &server, keep)?;
                for old in &beyond {
                    stored::delete(tx, &server, old)?;
                    Record::operator(ActorKind::System, AuditAction::RecordingDeleted)
                        .on(&server)
                        .target(old)
                        .details(json!({ "retention": true }))
                        .write(tx, now)?;
                }
                Ok(beyond)
            })
            .await;
        match removed {
            Ok(removed) => {
                info!(recording = %id, seconds, bytes, "a death was recorded");
                self.remove_files(removed).await;
                self.changed();
            }
            Err(error) => {
                warn!(recording = %id, %error, "a recording could not be kept");
                self.remove_files(vec![id]).await;
            }
        }
    }

    async fn write_files(&self, id: &str, parts: Vec<(RecordingRole, Vec<u8>)>) -> std::io::Result<()> {
        let folder = self.dir.join(id);
        tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&folder)?;
            for (role, records) in parts {
                std::fs::write(folder.join(format!("{}.pov", role.as_str())), records)?;
            }
            Ok(())
        })
        .await
        .map_err(std::io::Error::other)?
    }

    async fn remove_files(&self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let dir = self.dir.clone();
        let removed = tokio::task::spawn_blocking(move || {
            for id in ids.iter().filter(|id| is_recording_id(id)) {
                match std::fs::remove_dir_all(dir.join(id)) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        warn!(recording = %id, %error, "a recording's files could not be removed");
                    }
                    _ => {}
                }
            }
        })
        .await;
        if let Err(error) = removed {
            warn!(%error, "the removal of recordings' files stopped");
        }
    }
}

#[cfg(test)]
mod tests;
