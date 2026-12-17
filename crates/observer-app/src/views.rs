//! The player views: a member of the staff watches a connected player's game, live. The player's
//! game publishes its view to the owner's LiveKit server, in a room drawn for the view, with a
//! token Observer signs; each viewer's panel subscribes there with a token of its own. Observer
//! asks FXServer's view resource for the views the staff watch, on loopback, a few times a second,
//! hears from it how each goes, closes the room of a view that ends and puts out of it a viewer
//! who leaves. Nothing runs while nobody watches: the relay starts with the first view and ends
//! with the last.
//!
//! Every viewer is audited twice: when they begin, and when they stop, with how long they watched
//! and why it ended for them.
//!
//! The same asks carry the death recordings: while a marked player is connected, the relay runs
//! without a viewer, names them for their game to keep its view, and hands what deaths sent to
//! [`Recordings`].

mod book;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use observer_domain::audit::AuditAction;
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::views::{PlayerViewEnd, PlayerViewLimits, PlayerViewMessage, PlayerViews};
use observer_fxserver::health::ProbeError;
use observer_fxserver::supervisor::Supervisor;
use observer_fxserver::views::{self as resource, Publish, ViewEndpoint};
use observer_store::Database;
use serde_json::json;
use tokio::sync::broadcast;
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tracing::warn;

use self::book::{Book, Fresh, Left, Player};
use crate::audit::Record;
use crate::livekit::{LiveKit, Role};
use crate::secrets::{hex, random};
use crate::{Bans, Caller, Clock, Error, Features, Recordings, Supervision};

/// The least time between two asks: FXServer lets one address make 10 requests a second to a
/// resource's handler before it refuses it for 15 seconds.
const ASK_EVERY: Duration = Duration::from_millis(250);
/// After FXServer refused for asking too often, the time it refuses for, and a little more.
const REFUSED_FOR: Duration = Duration::from_secs(16);
/// How often, while the recordings run, Observer looks for a marked player among those connected.
const MARKED_EVERY: Duration = Duration::from_secs(2);

pub struct ViewsSetup {
    pub db: Database,
    pub clock: Clock,
    pub supervision: Supervision,
    pub bans: Bans,
    pub features: Features,
    pub recordings: Recordings,
    pub livekit: LiveKit,
}

/// The player views service. Clones share it.
#[derive(Clone)]
pub struct Views {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
    supervisor: Supervisor,
    bans: Bans,
    features: Features,
    recordings: Recordings,
    livekit: LiveKit,
    shared: Mutex<Shared>,
    stop: CancellationToken,
    tasks: TaskTracker,
}

#[derive(Default)]
struct Shared {
    book: Book,
    relaying: bool,
}

/// A member of the staff watching a player: what their socket sends first, then the view's feed.
/// Dropping it leaves the view, which the audit log records, and puts them out of its room.
pub struct Viewer {
    pub hello: PlayerViewMessage,
    pub backlog: Vec<PlayerViewMessage>,
    pub feed: broadcast::Receiver<PlayerViewMessage>,
    leave: Leave,
}

impl Viewer {
    /// Leaves the view because the viewer's session may no longer watch.
    pub fn forbid(&self) {
        self.leave
            .inner
            .leave(self.leave.viewer, Some(PlayerViewEnd::Forbidden));
    }
}

struct Leave {
    inner: Arc<Inner>,
    viewer: u64,
}

impl Drop for Leave {
    fn drop(&mut self) {
        self.inner.leave(self.viewer, None);
    }
}

impl Views {
    pub fn new(setup: ViewsSetup) -> Self {
        Self {
            inner: Arc::new(Inner {
                db: setup.db,
                clock: setup.clock,
                supervisor: setup.supervision.supervisor().clone(),
                bans: setup.bans,
                features: setup.features,
                recordings: setup.recordings,
                livekit: setup.livekit,
                shared: Mutex::default(),
                stop: CancellationToken::new(),
                tasks: TaskTracker::new(),
            }),
        }
    }

    /// The views under way and their limits.
    pub fn list(&self) -> PlayerViews {
        PlayerViews {
            views: self.inner.shared().book.list(),
            limits: PlayerViewLimits::current(),
        }
    }

    /// Has `caller` watch the player under `net_id`, in the view under way or a new one.
    pub async fn watch(&self, caller: &Caller, net_id: u32) -> Result<Viewer, Error> {
        let inner = &self.inner;
        let connected = inner
            .bans
            .connected_players()
            .ok_or(ErrorCode::ServerNotRunning)?;
        let player = connected
            .into_iter()
            .find(|player| player.net_id == net_id)
            .ok_or(ErrorCode::PlayerNotConnected)?;
        if self.endpoint().is_none() {
            return Err(ErrorCode::ViewsNotStarted.into());
        }
        if !inner.livekit.configured() {
            return Err(ErrorCode::LivekitNotConfigured.into());
        }
        let player = Player {
            net_id: player.net_id,
            name: player.name,
            license: player.license,
        };
        // A room of its own for each view: what was said in one never reaches the next.
        let room = format!("observer-{}", hex(&random::<12>()?));
        let publisher = inner
            .livekit
            .join(
                &room,
                &format!("player-{}", player.net_id),
                player.name.as_deref(),
                Role::Publisher,
            )
            .await?;
        let fresh = Fresh {
            id: room,
            token: hex(&random::<16>()?),
            publish: Publish {
                url: publisher.url,
                token: publisher.token,
            },
        };
        let joined = {
            let mut shared = inner.shared();
            let joined = shared.book.join(
                player.clone(),
                caller.clone(),
                fresh,
                Instant::now(),
                inner.clock.now(),
            )?;
            self.relay_from(&mut shared);
            joined
        };
        let livekit = match inner
            .livekit
            .join(
                &joined.room,
                &joined.identity,
                Some(&caller.username),
                Role::Viewer,
            )
            .await
        {
            Ok(livekit) => livekit,
            Err(error) => {
                // Not yet audited as begun: the viewer goes without a word.
                inner.shared().book.leave(joined.viewer, Instant::now());
                return Err(error);
            }
        };
        let viewer = Viewer {
            hello: PlayerViewMessage::Hello {
                net_id: joined.net_id,
                name: joined.name,
                until: joined.until,
                livekit,
            },
            backlog: joined.backlog,
            feed: joined.feed,
            leave: Leave {
                inner: Arc::clone(inner),
                viewer: joined.viewer,
            },
        };
        let record = of_player(Record::by(caller, AuditAction::PlayerViewStarted), &player).details(json!({
            "serverId": player.net_id,
            "license": player.license,
        }));
        let now = inner.clock.now();
        inner.db.write(move |tx| record.write(tx, now)).await?;
        Ok(viewer)
    }

    /// Ends every view as Observer stops, and audits who still watched.
    pub async fn close(&self) {
        let inner = &self.inner;
        inner.stop.cancel();
        let (left, closing) = {
            let mut shared = inner.shared();
            shared.book.end_all(PlayerViewEnd::ServerStopped);
            (shared.book.leave_all(Instant::now()), shared.book.take_closing())
        };
        for left in &left {
            inner.audit_left(left);
        }
        inner.close_rooms(closing);
        inner.tasks.close();
        inner.tasks.wait().await;
    }

    /// Starts the relay unless it runs.
    fn relay_from(&self, shared: &mut Shared) {
        if !shared.relaying {
            shared.relaying = true;
            let relay = self.clone();
            self.inner.tasks.spawn(async move { relay.relay().await });
        }
    }

    /// Starts the relay whenever a marked player is connected while the recordings run: at once
    /// when a mark changes, otherwise every [`MARKED_EVERY`]. Waits for the feature while it is off.
    pub fn follow_marks(&self) {
        let views = self.clone();
        self.inner.tasks.spawn(async move { views.marks().await });
    }

    async fn marks(self) {
        let inner = &self.inner;
        let mut running = inner.features.running();
        loop {
            let on = inner.features.runs(Feature::Recordings);
            if on && self.endpoint().is_some() {
                let connected = inner.bans.connected_players().unwrap_or_default();
                if inner.recordings.wants_relay(&connected) {
                    self.relay_from(&mut inner.shared());
                }
            }
            tokio::select! {
                () = inner.stop.cancelled() => return,
                changed = running.changed() => if changed.is_err() {
                    return;
                },
                () = inner.recordings.marks_changed(), if on => {}
                () = tokio::time::sleep(MARKED_EVERY), if on => {}
            }
        }
    }

    fn endpoint(&self) -> Option<ViewEndpoint> {
        let readings = self.inner.supervisor.readings();
        let readings = readings.borrow();
        readings.run.as_ref().and_then(|run| run.view.clone())
    }

    /// Asks FXServer for the views under way and the marked players' views as long as there are
    /// any, then once more for none, so that the last player's game stops at once.
    async fn relay(self) {
        let inner = &self.inner;
        let mut failing = false;
        let mut asked: Option<ViewEndpoint> = None;
        loop {
            let began = Instant::now();
            let endpoint = self.endpoint();
            let connected = inner.bans.connected_players().unwrap_or_default();
            let buffer = inner.recordings.buffer(&connected);
            let mut deaths = Vec::new();
            let (asks, closing) = {
                let mut shared = inner.shared();
                if !inner.features.runs(Feature::Views) {
                    shared.book.end_all(PlayerViewEnd::Off);
                }
                let asks = if let Some(endpoint) = &endpoint {
                    shared.book.asks(endpoint.generation, began)
                } else {
                    shared.book.end_all(PlayerViewEnd::ServerStopped);
                    Vec::new()
                };
                (asks, shared.book.take_closing())
            };
            inner.close_rooms(closing);
            let mut next = began + ASK_EVERY;
            if let Some(endpoint) = endpoint {
                let answer = tokio::select! {
                    () = inner.stop.cancelled() => return,
                    answer = resource::pull(&endpoint, &asks, buffer.as_ref()) => answer,
                };
                match answer {
                    Ok(answer) => {
                        failing = false;
                        inner.shared().book.apply(&answer.feeds, Instant::now());
                        if answer.dropped > 0 || answer.refused > 0 {
                            warn!(
                                dropped = answer.dropped,
                                refused = answer.refused,
                                "the player views' resource let recordings go, or sent some Observer could not read"
                            );
                        }
                        deaths = answer.deaths;
                    }
                    Err(ProbeError::Status(429)) => {
                        warn!("FXServer refused the player views for asking too often; they wait");
                        next = began + REFUSED_FOR;
                    }
                    Err(error) => {
                        if !failing {
                            warn!(%error, "the player views could not be asked for");
                        }
                        failing = true;
                    }
                }
                asked = Some(endpoint);
            }
            inner.recordings.take(deaths, &connected, Instant::now());
            let (empty, closing) = {
                let mut shared = inner.shared();
                shared.book.tick(Instant::now());
                (shared.book.is_empty(), shared.book.take_closing())
            };
            inner.close_rooms(closing);
            if empty && !inner.recordings.wants_relay(&connected) {
                if let Some(endpoint) = asked.take() {
                    let _ = resource::pull(&endpoint, &[], None).await;
                }
                // A view that began meanwhile keeps the relay going: it is still the one running.
                let mut shared = inner.shared();
                if shared.book.is_empty() {
                    shared.relaying = false;
                    return;
                }
                continue;
            }
            tokio::select! {
                () = inner.stop.cancelled() => return,
                () = sleep_until(next) => {}
            }
        }
    }
}

impl Inner {
    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn leave(&self, viewer: u64, reason: Option<PlayerViewEnd>) {
        let left = self.shared().book.leave(viewer, Instant::now());
        if let Some(mut left) = left {
            if reason.is_some() {
                left.reason = reason;
            }
            self.audit_left(&left);
            self.livekit.put_out(left.room, left.identity);
        }
    }

    fn close_rooms(&self, rooms: Vec<String>) {
        for room in rooms {
            self.livekit.close(room);
        }
    }

    /// Writes a viewer's end to the audit log, off the caller: a socket drops its viewer as it
    /// closes, which cannot wait.
    fn audit_left(&self, left: &Left) {
        let record = of_player(
            Record::by(&left.caller, AuditAction::PlayerViewEnded),
            &left.player,
        )
        .details(json!({
            "serverId": left.player.net_id,
            "license": left.player.license,
            "seconds": left.seconds,
            "reason": left.reason.map_or("closed", PlayerViewEnd::as_str),
        }));
        let now = self.clock.now();
        let db = self.db.clone();
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.tasks.spawn(async move {
            if let Err(error) = db.write(move |tx| record.write(tx, now)).await {
                warn!(%error, "the end of a player view could not be audited");
            }
        });
    }
}

/// The entry names the player as the server does, when it gave a name.
fn of_player(record: Record, player: &Player) -> Record {
    match &player.name {
        Some(name) => record.target(name),
        None => record,
    }
}
