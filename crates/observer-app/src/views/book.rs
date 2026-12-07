//! The views under way and who watches them, without a clock or a network of their own: the
//! service hands the instant to every call, and what FXServer answered to [`Book::apply`].

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::views::{
    LINGER_SECONDS, MAX_MINUTES, MAX_VIEWERS, MAX_WATCHED, PlayerViewEnd, PlayerViewMessage, PlayerViewState,
    WatchedPlayer,
};
use observer_fxserver::views::{Bytes, Feed, FeedEnd, FeedState, QUALITY, RecordKind, ViewAsk};
use tokio::sync::broadcast;
use tokio::time::Instant;

use crate::Caller;

/// Live without a record for this long, a view is stalled.
pub(crate) const STALL_AFTER: Duration = Duration::from_secs(5);
/// Asked without a record for this long, the player's game is taken as never answering.
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(20);
pub(crate) const LINGER: Duration = Duration::from_secs(LINGER_SECONDS as u64);
pub(crate) const LENGTH: Duration = Duration::from_secs(MAX_MINUTES as u64 * 60);
/// What a view keeps since its last key frame for who joins: a key frame every two seconds keeps
/// it near a quarter of a mebibyte.
const BACKLOG_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Packets waiting for one viewer; a viewer further behind skips to the next key frame.
const FEED: usize = 512;

/// What a viewer's socket sends: a record as the game uploaded it, or a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    Record(Bytes),
    Message(PlayerViewMessage),
}

impl Packet {
    /// Whether the record is a frame that needs those before it, which a viewer that fell behind
    /// skips until the next key frame.
    pub fn is_frame(&self) -> bool {
        matches!(self, Self::Record(bytes) if bytes.first() == Some(&0))
    }

    pub fn is_key_frame(&self) -> bool {
        matches!(self, Self::Record(bytes) if bytes.first() == Some(&1))
    }
}

/// The player of a view, as the server reported them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Player {
    pub net_id: u32,
    pub name: Option<String>,
    pub license: Option<String>,
}

struct Watcher {
    id: u64,
    caller: Caller,
    since: Instant,
}

struct View {
    id: String,
    token: String,
    player: Player,
    since: Timestamp,
    until: Timestamp,
    started: Instant,
    /// The start of FXServer it was asked of, once asked: another start knows nothing of it.
    generation: Option<u32>,
    watchers: Vec<Watcher>,
    alone_since: Option<Instant>,
    state: PlayerViewState,
    last_record: Option<Instant>,
    settings: Option<Bytes>,
    /// The records since the last key frame, for who joins; empty while waiting for one.
    since_key: Vec<Bytes>,
    since_key_bytes: usize,
    /// FXServer dropped records: frames go nowhere until the next key frame.
    waiting_key: bool,
    feed: broadcast::Sender<Packet>,
    ended: Option<PlayerViewEnd>,
}

impl View {
    fn send(&self, message: PlayerViewMessage) {
        let _ = self.feed.send(Packet::Message(message));
    }

    fn viewers(&self) -> u32 {
        u32::try_from(self.watchers.len()).unwrap_or(u32::MAX)
    }

    fn set_state(&mut self, state: PlayerViewState) {
        if self.state != state {
            self.state = state;
            self.send(PlayerViewMessage::State { state });
        }
    }

    fn end(&mut self, reason: PlayerViewEnd) {
        if self.ended.is_none() {
            self.ended = Some(reason);
            self.send(PlayerViewMessage::Ended { reason });
        }
    }

    fn keep(&mut self, bytes: &Bytes) {
        if self.since_key_bytes + bytes.len() > BACKLOG_MAX_BYTES {
            self.since_key.clear();
            self.since_key_bytes = 0;
            return;
        }
        self.since_key.push(bytes.clone());
        self.since_key_bytes += bytes.len();
    }

    fn take(&mut self, feed: Feed, now: Instant) {
        if feed.gap {
            self.waiting_key = true;
            self.since_key.clear();
            self.since_key_bytes = 0;
        }
        for record in feed.records {
            match record.kind {
                RecordKind::Settings => {
                    self.settings = Some(record.bytes.clone());
                    self.waiting_key = true;
                    self.since_key.clear();
                    self.since_key_bytes = 0;
                }
                RecordKind::KeyFrame => {
                    self.waiting_key = false;
                    self.since_key.clear();
                    self.since_key_bytes = 0;
                    self.keep(&record.bytes);
                }
                RecordKind::Frame if self.waiting_key => continue,
                RecordKind::Frame => self.keep(&record.bytes),
                RecordKind::Report => continue,
            }
            self.last_record = Some(now);
            let _ = self.feed.send(Packet::Record(record.bytes));
        }
        match feed.state {
            FeedState::Ended => self.end(match feed.reason {
                Some(FeedEnd::Left) => PlayerViewEnd::Left,
                Some(FeedEnd::Unsupported) => PlayerViewEnd::Unsupported,
                Some(FeedEnd::Failed) => PlayerViewEnd::CaptureFailed,
                Some(FeedEnd::TimeUp) => PlayerViewEnd::TimeUp,
                // The script stops a view Observer stopped asking for, or every view once Observer
                // stops asking at all: it came back from a start that had forgotten it.
                Some(FeedEnd::Stopped) | None => PlayerViewEnd::ServerStopped,
            }),
            FeedState::Live if self.last_record == Some(now) => self.set_state(PlayerViewState::Live),
            FeedState::Live | FeedState::Asking => {}
        }
    }
}

/// A viewer just registered: what its socket sends first, then the view's feed.
pub(crate) struct Joined {
    pub viewer: u64,
    pub hello: PlayerViewMessage,
    pub backlog: Vec<Packet>,
    pub feed: broadcast::Receiver<Packet>,
}

/// A viewer gone, for the audit log.
#[derive(Debug)]
pub(crate) struct Left {
    pub caller: Caller,
    pub player: Player,
    pub seconds: u64,
    /// Why the view ended for them, or `None` when they closed it.
    pub reason: Option<PlayerViewEnd>,
}

#[derive(Default)]
pub(crate) struct Book {
    views: Vec<View>,
    next_viewer: u64,
}

impl Book {
    pub(crate) fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// Registers `caller` as a viewer of `player`: in the view under way, or in a new one drawn
    /// with `ids` (its id and the token the game uploads under).
    pub(crate) fn join(
        &mut self,
        player: Player,
        caller: Caller,
        ids: (String, String),
        now: Instant,
        wall: Timestamp,
    ) -> Result<Joined, ApiError> {
        // A server id another player holds now: the view of the one before is over.
        for view in &mut self.views {
            if view.player.net_id == player.net_id
                && view.ended.is_none()
                && view.player.license != player.license
            {
                view.end(PlayerViewEnd::Left);
            }
        }
        let under_way = self
            .views
            .iter()
            .position(|view| view.player.net_id == player.net_id && view.ended.is_none());
        let at = if let Some(at) = under_way {
            if self.views[at].watchers.len() >= MAX_VIEWERS {
                return Err(ApiError::new(ErrorCode::TooManyViewers).with("max", MAX_VIEWERS));
            }
            at
        } else {
            let live = self.views.iter().filter(|view| view.ended.is_none()).count();
            if live >= MAX_WATCHED {
                return Err(ApiError::new(ErrorCode::TooManyViews).with("max", MAX_WATCHED));
            }
            let (id, token) = ids;
            let length = SignedDuration::try_from(LENGTH).unwrap_or(SignedDuration::MAX);
            self.views.push(View {
                id,
                token,
                player,
                since: wall,
                until: wall.checked_add(length).unwrap_or(wall),
                started: now,
                generation: None,
                watchers: Vec::new(),
                alone_since: None,
                state: PlayerViewState::Asking,
                last_record: None,
                settings: None,
                since_key: Vec::new(),
                since_key_bytes: 0,
                waiting_key: true,
                feed: broadcast::channel(FEED).0,
                ended: None,
            });
            self.views.len() - 1
        };
        self.next_viewer += 1;
        let viewer = self.next_viewer;
        let view = &mut self.views[at];
        let feed = view.feed.subscribe();
        view.watchers.push(Watcher {
            id: viewer,
            caller,
            since: now,
        });
        view.alone_since = None;
        let count = view.viewers();
        view.send(PlayerViewMessage::Viewers { count });
        let mut backlog = vec![
            Packet::Message(PlayerViewMessage::State { state: view.state }),
            Packet::Message(PlayerViewMessage::Viewers { count }),
        ];
        backlog.extend(view.settings.iter().cloned().map(Packet::Record));
        backlog.extend(view.since_key.iter().cloned().map(Packet::Record));
        Ok(Joined {
            viewer,
            hello: PlayerViewMessage::Hello {
                net_id: view.player.net_id,
                name: view.player.name.clone(),
                until: view.until,
            },
            backlog,
            feed,
        })
    }

    /// Takes a viewer out of its view; the view lingers for whoever comes next.
    pub(crate) fn leave(&mut self, viewer: u64, now: Instant) -> Option<Left> {
        let view = self
            .views
            .iter_mut()
            .find(|view| view.watchers.iter().any(|watcher| watcher.id == viewer))?;
        let at = view.watchers.iter().position(|watcher| watcher.id == viewer)?;
        let watcher = view.watchers.remove(at);
        if view.watchers.is_empty() {
            view.alone_since = Some(now);
        } else {
            view.send(PlayerViewMessage::Viewers {
                count: view.viewers(),
            });
        }
        Some(Left {
            caller: watcher.caller,
            player: view.player.clone(),
            seconds: now.saturating_duration_since(watcher.since).as_secs(),
            reason: view.ended,
        })
    }

    /// Takes every viewer out, as Observer stops.
    pub(crate) fn leave_all(&mut self, now: Instant) -> Vec<Left> {
        let viewers: Vec<u64> = self
            .views
            .iter()
            .flat_map(|view| view.watchers.iter().map(|watcher| watcher.id))
            .collect();
        viewers
            .into_iter()
            .filter_map(|viewer| self.leave(viewer, now))
            .collect()
    }

    /// Ends every view under way, for `reason`.
    pub(crate) fn end_all(&mut self, reason: PlayerViewEnd) {
        for view in &mut self.views {
            view.end(reason);
        }
    }

    /// What FXServer's resource is asked for, in the start `generation`: the views of an earlier
    /// start end, since that one is gone.
    pub(crate) fn asks(&mut self, generation: u32, now: Instant) -> Vec<ViewAsk> {
        let mut asks = Vec::new();
        for view in &mut self.views {
            if view.generation.is_some_and(|asked| asked != generation) {
                view.end(PlayerViewEnd::ServerStopped);
            }
            if view.ended.is_some() {
                continue;
            }
            view.generation = Some(generation);
            let left = LENGTH.saturating_sub(now.saturating_duration_since(view.started));
            asks.push(ViewAsk {
                view: view.id.clone(),
                player: view.player.net_id,
                license: view.player.license.clone(),
                token: view.token.clone(),
                width: QUALITY.width,
                height: QUALITY.height,
                fps: QUALITY.fps,
                kbps: QUALITY.kbps,
                for_ms: u64::try_from(left.as_millis()).unwrap_or(u64::MAX),
            });
        }
        asks
    }

    pub(crate) fn apply(&mut self, feeds: Vec<Feed>, now: Instant) {
        for feed in feeds {
            if let Some(view) = self
                .views
                .iter_mut()
                .find(|view| view.id == feed.view && view.ended.is_none())
            {
                view.take(feed, now);
            }
        }
    }

    /// Ends what waited too long, marks what stalls, and forgets the views nobody watches any
    /// more once they lingered, or at once once ended.
    pub(crate) fn tick(&mut self, now: Instant) {
        for view in &mut self.views {
            if view.ended.is_some() {
                continue;
            }
            let age = now.saturating_duration_since(view.started);
            if age >= LENGTH {
                view.end(PlayerViewEnd::TimeUp);
            } else if view.last_record.is_none() && age >= ANSWER_WITHIN {
                view.end(PlayerViewEnd::NoAnswer);
            } else if view
                .last_record
                .is_some_and(|last| now.saturating_duration_since(last) >= STALL_AFTER)
            {
                view.set_state(PlayerViewState::Stalled);
            }
        }
        self.views.retain(|view| match view.alone_since {
            Some(alone) if view.watchers.is_empty() => {
                view.ended.is_none() && now.saturating_duration_since(alone) < LINGER
            }
            _ => true,
        });
    }

    /// The views under way, for the panel.
    pub(crate) fn list(&self) -> Vec<WatchedPlayer> {
        self.views
            .iter()
            .filter(|view| view.ended.is_none())
            .map(|view| {
                let mut viewers: Vec<String> = view
                    .watchers
                    .iter()
                    .map(|watcher| watcher.caller.username.clone())
                    .collect();
                viewers.sort();
                viewers.dedup();
                WatchedPlayer {
                    net_id: view.player.net_id,
                    name: view.player.name.clone(),
                    since: view.since,
                    viewers,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
