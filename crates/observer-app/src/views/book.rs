//! The views under way and who watches them, without a clock or a network of their own: the
//! service hands the instant to every call, and what FXServer answered to [`Book::apply`]. Each
//! view is a room on the owner's LiveKit server, named for it: the book says which rooms to close.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::views::{
    LINGER_SECONDS, MAX_MINUTES, MAX_VIEWERS, MAX_WATCHED, PlayerViewEnd, PlayerViewMessage, PlayerViewState,
    WatchedPlayer,
};
use observer_fxserver::views::{Feed, FeedEnd, FeedState, Publish, QUALITY, ViewAsk};
use tokio::sync::broadcast;
use tokio::time::Instant;

use crate::Caller;
use crate::livekit::Room;

/// Live without word from the game for this long, a view is stalled: it says so every two seconds.
pub(crate) const STALL_AFTER: Duration = Duration::from_secs(5);
/// Asked without word from the game for this long, it is taken as never answering.
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(20);
pub(crate) const LINGER: Duration = Duration::from_secs(LINGER_SECONDS as u64);
pub(crate) const LENGTH: Duration = Duration::from_secs(MAX_MINUTES as u64 * 60);
/// Messages waiting for one viewer.
const FEED: usize = 64;

/// The player of a view, as the server reported them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Player {
    pub net_id: u32,
    pub name: Option<String>,
    pub license: Option<String>,
}

/// What a new view is drawn with: its room, whose name is the view's, the token the game reports
/// under, and how the game publishes.
pub(crate) struct Fresh {
    pub room: Room,
    pub token: String,
    pub publish: Publish,
}

struct Watcher {
    id: u64,
    caller: Caller,
    since: Instant,
}

struct View {
    room: Room,
    token: String,
    publish: Publish,
    player: Player,
    since: Timestamp,
    until: Timestamp,
    started: Instant,
    /// The start of FXServer it was asked of, once asked: another start knows nothing of it.
    generation: Option<u32>,
    watchers: Vec<Watcher>,
    alone_since: Option<Instant>,
    state: PlayerViewState,
    last_word: Option<Instant>,
    feed: broadcast::Sender<PlayerViewMessage>,
    ended: Option<PlayerViewEnd>,
    /// Its room was named for closing.
    closed: bool,
}

impl View {
    fn send(&self, message: PlayerViewMessage) {
        let _ = self.feed.send(message);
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

    fn take(&mut self, feed: &Feed, now: Instant) {
        if feed.alive {
            self.last_word = Some(now);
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
            FeedState::Live if feed.alive => self.set_state(PlayerViewState::Live),
            FeedState::Live | FeedState::Asking => {}
        }
    }
}

/// A viewer just registered: who the view shows, its room, what their socket sends first, then
/// the view's feed.
pub(crate) struct Joined {
    pub viewer: u64,
    /// The view's room, and the viewer's name in it.
    pub room: Room,
    pub identity: String,
    pub net_id: u32,
    pub name: Option<String>,
    pub until: Timestamp,
    pub backlog: Vec<PlayerViewMessage>,
    pub feed: broadcast::Receiver<PlayerViewMessage>,
}

/// A viewer gone, for the audit log and the room they leave.
#[derive(Debug)]
pub(crate) struct Left {
    pub caller: Caller,
    pub player: Player,
    pub seconds: u64,
    /// Why the view ended for them, or `None` when they closed it.
    pub reason: Option<PlayerViewEnd>,
    pub room: Room,
    pub identity: String,
}

#[derive(Default)]
pub(crate) struct Book {
    views: Vec<View>,
    next_viewer: u64,
    /// The rooms of the views that ended or went since they were last taken.
    closing: Vec<Room>,
}

/// A viewer's name in the room: no one sees it but LiveKit.
pub(crate) fn identity(viewer: u64) -> String {
    format!("staff-{viewer}")
}

impl Book {
    pub(crate) fn is_empty(&self) -> bool {
        self.views.is_empty()
    }

    /// Registers `caller` as a viewer of `player`: in the view under way, or in a new one drawn
    /// with `fresh`.
    pub(crate) fn join(
        &mut self,
        player: Player,
        caller: Caller,
        fresh: Fresh,
        now: Instant,
        wall: Timestamp,
    ) -> Result<Joined, ApiError> {
        // A server id another player holds now, or a game that sends its view to the LiveKit server
        // of before, where a new viewer would find nobody: that view is over.
        for view in &mut self.views {
            if view.player.net_id != player.net_id {
                continue;
            }
            if view.player.license != player.license {
                view.end(PlayerViewEnd::Left);
            } else if view.publish.url != fresh.publish.url {
                view.end(PlayerViewEnd::LivekitChanged);
            }
        }
        self.note_closed();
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
            let length = SignedDuration::try_from(LENGTH).unwrap_or(SignedDuration::MAX);
            self.views.push(View {
                room: fresh.room,
                token: fresh.token,
                publish: fresh.publish,
                player,
                since: wall,
                until: wall.checked_add(length).unwrap_or(wall),
                started: now,
                generation: None,
                watchers: Vec::new(),
                alone_since: None,
                state: PlayerViewState::Asking,
                last_word: None,
                feed: broadcast::channel(FEED).0,
                ended: None,
                closed: false,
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
        Ok(Joined {
            viewer,
            room: view.room.clone(),
            identity: identity(viewer),
            net_id: view.player.net_id,
            name: view.player.name.clone(),
            until: view.until,
            backlog: vec![
                PlayerViewMessage::State { state: view.state },
                PlayerViewMessage::Viewers { count },
            ],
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
            room: view.room.clone(),
            identity: identity(watcher.id),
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
        self.note_closed();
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
                view: view.room.name.clone(),
                player: view.player.net_id,
                license: view.player.license.clone(),
                token: view.token.clone(),
                publish: view.publish.clone(),
                width: QUALITY.width,
                height: QUALITY.height,
                fps: QUALITY.fps,
                kbps: QUALITY.kbps,
                for_ms: u64::try_from(left.as_millis()).unwrap_or(u64::MAX),
            });
        }
        self.note_closed();
        asks
    }

    pub(crate) fn apply(&mut self, feeds: &[Feed], now: Instant) {
        for feed in feeds {
            if let Some(view) = self
                .views
                .iter_mut()
                .find(|view| view.room.name == feed.view && view.ended.is_none())
            {
                view.take(feed, now);
            }
        }
        self.note_closed();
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
            } else if view.last_word.is_none() && age >= ANSWER_WITHIN {
                view.end(PlayerViewEnd::NoAnswer);
            } else if view
                .last_word
                .is_some_and(|last| now.saturating_duration_since(last) >= STALL_AFTER)
            {
                view.set_state(PlayerViewState::Stalled);
            }
        }
        self.note_closed();
        let closing = &mut self.closing;
        self.views.retain(|view| {
            let kept = match view.alone_since {
                Some(alone) if view.watchers.is_empty() => {
                    view.ended.is_none() && now.saturating_duration_since(alone) < LINGER
                }
                _ => true,
            };
            if !kept && !view.closed {
                closing.push(view.room.clone());
            }
            kept
        });
    }

    /// The rooms to close since the last call: those of the views that ended or went.
    pub(crate) fn take_closing(&mut self) -> Vec<Room> {
        std::mem::take(&mut self.closing)
    }

    fn note_closed(&mut self) {
        for view in &mut self.views {
            if view.ended.is_some() && !view.closed {
                view.closed = true;
                self.closing.push(view.room.clone());
            }
        }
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
