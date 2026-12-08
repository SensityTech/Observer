//! This Observer as a node: the link it keeps open to its hub, and what it answers there. A request
//! of the hub goes through the API's own router, behind the route's own gate, so the hub reaches
//! nothing the route table does not serve; a subscription opens the topic as the panel's websocket
//! would.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use observer_app::nodes::{HubUpdate, Node, Opened};
use observer_app::{Caller, Client};
use observer_domain::bans::HubBan;
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::live::{ServerMessage, Topic, UnsubscribeReason};
use observer_domain::nodes::{HubLinkState, NodeServer};
use observer_domain::permissions::Permissions;
use observer_domain::updates::{InstallUpdate, UpdateWhen};
use observer_link::wire::{
    AUDIT_BATCH, CHUNK_BYTES, Request as Relayed_, Response as Answer, ToHub, ToNode, Who,
};
use observer_link::{decode_vec, encode};
use serde_json::json;
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinSet};
use tokio::time::{Instant, interval, interval_at, sleep, timeout};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use tracing::{debug, info, warn};

use crate::AppState;
use crate::error::Failure;
use crate::live::topics::{self, Delivery};
use crate::proxy::Remote;

/// A request the hub relays, in its extensions: only this module puts it there.
#[derive(Clone)]
pub(crate) struct Relayed {
    pub who: Who,
    /// Whether this node lets its hub use the routes only an owner may.
    pub host_code: bool,
    pub client: Client,
}

const OUTGOING_FRAMES: usize = 256;
const PING_EVERY: Duration = Duration::from_secs(20);
const SILENCE_LIMIT: Duration = Duration::from_secs(60);
/// The hub's requests answered at once; more wait for their turn by being refused as busy.
const REQUESTS_AT_ONCE: usize = 64;
/// The topics the hub's users follow at once on this node.
const TOPICS_AT_ONCE: usize = 64;
/// How long a piece of a request's body waits for the route to take the one before.
const HANDOFF_LIMIT: Duration = Duration::from_secs(5);
/// How often the inventory is read again, and sent when it changed.
const INVENTORY_EVERY: Duration = Duration::from_secs(5);
/// How often new entries of the audit log go to the hub.
const AUDIT_EVERY: Duration = Duration::from_secs(2);
/// Waits between attempts double from one second up to this, plus up to a second at random.
const RETRY_CAP: Duration = Duration::from_secs(60);
/// How long a node waits before it tries again an update its hub still asks for.
const UPDATE_AGAIN: Duration = Duration::from_mins(10);
/// The most of its hub's bans a node keeps: past them, the hub's are not taken.
const MAX_HUB_BANS: usize = 100_000;
/// How often an unpaired node looks whether the command line paired it.
const UNPAIRED_CHECK: Duration = Duration::from_secs(30);

/// Keeps the link to the hub open while the node feature runs, and opens it again when it drops.
pub async fn run(state: AppState, node: Node, stop: CancellationToken) {
    let mut pairings = node.pairings();
    let mut attempt = 0_u32;
    // The version the hub last asked for, whether the hub could run code here then, and when:
    // asked again, it is tried again once the node's owner lets the hub do so, or a while later.
    let mut asked: Option<(String, bool, Instant)> = None;
    loop {
        if stop.is_cancelled() {
            return;
        }
        pairings.borrow_and_update();
        let wait = match node.open().await {
            Ok(Some(opened)) => {
                attempt = 0;
                info!(hub = %opened.hub, "linked to the hub");
                session(&state, &node, opened, &stop).await;
                node.set_link(HubLinkState::Offline, None);
                retry(0)
            }
            // Not paired, or paired with a key this node lost: nothing to try until that changes,
            // here or from the command line, which another process runs.
            Ok(None) => UNPAIRED_CHECK,
            Err(error) => {
                debug!(%error, "the hub could not be reached");
                if let Some(update) = node.take_update() {
                    let host_code = node.settings().borrow().host_code;
                    let seen = asked.as_ref().is_some_and(|(version, could, at)| {
                        *version == update.version && (*could || !host_code) && at.elapsed() < UPDATE_AGAIN
                    });
                    if !seen {
                        asked = Some((update.version.clone(), host_code, Instant::now()));
                        update_for_hub(&state, &node, &update, host_code).await;
                    }
                }
                let state_now = node
                    .view()
                    .await
                    .ok()
                    .and_then(|link| link.hub)
                    .map(|hub| hub.link);
                if !matches!(state_now, Some(HubLinkState::Outdated | HubLinkState::Revoked)) {
                    node.set_link(HubLinkState::Offline, error.code());
                }
                attempt = attempt.saturating_add(1);
                retry(attempt)
            }
        };
        tokio::select! {
            () = stop.cancelled() => return,
            () = sleep(wait) => {}
            Ok(()) = pairings.changed() => {}
        }
    }
}

/// Takes the hub's bans, then drops the players of each server a ban added or brought back
/// refuses, as a ban made on another server of this node would.
async fn take_bans(state: &AppState, node: &Node, bans: Vec<HubBan>) {
    let codes = match node.take_bans(bans).await {
        Ok(codes) => codes,
        Err(error) => {
            warn!(%error, "the hub's bans could not be taken");
            return;
        }
    };
    for server in state.running_servers() {
        for code in &codes {
            if let Err(error) = server.bans.enforce(code).await {
                warn!(%error, server = %server.id, "a ban of the hub could not drop its players");
            }
        }
    }
}

/// Runs the version the hub asked for, when the node's owner lets the hub run code on this host,
/// updates may run here, and that version is the latest release; audits why not otherwise.
async fn update_for_hub(state: &AppState, node: &Node, update: &HubUpdate, host_code: bool) {
    if !host_code {
        return node
            .refuse_update(update, json!({ "updateRefusal": "hostCode" }))
            .await;
    }
    let Some(updates) = state
        .updates
        .as_ref()
        .filter(|_| state.features.runs(Feature::Updates))
    else {
        return node
            .refuse_update(update, json!({ "updateRefusal": "updatesOff" }))
            .await;
    };
    let view = updates.check().await;
    if let Some(blocked) = view.blocked {
        return node
            .refuse_update(update, json!({ "updateRefusal": "blocked", "block": blocked }))
            .await;
    }
    if view
        .available
        .as_ref()
        .is_none_or(|release| release.version != update.version)
    {
        let latest = view.available.map(|release| release.version);
        return node
            .refuse_update(
                update,
                json!({ "updateRefusal": "notAvailable", "latest": latest }),
            )
            .await;
    }
    let request = InstallUpdate {
        version: update.version.clone(),
        when: UpdateWhen::Now,
    };
    match updates.install(&Node::hub_caller(update), request).await {
        Ok(_) => info!(version = %update.version, "updating to the hub's version, as it asked"),
        Err(error) => {
            let code = error.code().map(|code| json!(code));
            node.refuse_update(update, json!({ "updateRefusal": "failed", "code": code }))
                .await;
        }
    }
}

/// From one second, doubling, up to a minute, plus up to a second drawn at random, so that nodes
/// cut off together do not come back together.
fn retry(attempt: u32) -> Duration {
    let base = Duration::from_secs(1_u64 << attempt.min(6)).min(RETRY_CAP);
    let mut jitter = [0_u8; 2];
    let _ = getrandom::fill(&mut jitter);
    base + Duration::from_millis(u64::from(u16::from_le_bytes(jitter)) % 1000)
}

/// One connection to the hub, until it drops, the node unpairs or Observer stops.
async fn session(state: &AppState, node: &Node, opened: Opened, stop: &CancellationToken) {
    let Opened {
        mut sender,
        mut receiver,
        hub,
    } = opened;
    let closed = CancellationToken::new();
    let (outgoing, mut queue) = mpsc::channel::<ToHub>(OUTGOING_FRAMES);
    let writer = {
        let closed = closed.clone();
        tokio::spawn(async move {
            let mut ping = interval_at(Instant::now() + PING_EVERY, PING_EVERY);
            loop {
                let sent = tokio::select! {
                    () = closed.cancelled() => break,
                    message = queue.recv() => match message {
                        Some(message) => sender.send(message).await,
                        None => break,
                    },
                    _ = ping.tick() => sender.ping().await,
                };
                if sent.is_err() {
                    closed.cancel();
                    break;
                }
            }
            sender.close().await;
        })
    };

    let router = crate::router(state.clone());
    let mut work = Work {
        state: state.clone(),
        node: node.clone(),
        router,
        hub,
        outgoing: outgoing.clone(),
        tasks: JoinSet::new(),
        requests: HashMap::new(),
        bodies: HashMap::new(),
        subs: HashMap::new(),
        bans: HubBans::default(),
    };
    let mut pairings = node.pairings();
    pairings.borrow_and_update();
    let paired = node.paired_key().await.ok().flatten();
    let mut pairing_check = interval_at(Instant::now() + UNPAIRED_CHECK, UNPAIRED_CHECK);
    let mut inventory = interval(INVENTORY_EVERY);
    let mut audit = interval(AUDIT_EVERY);
    let mut sent_inventory: Option<Vec<NodeServer>> = None;
    let mut sent_audit = node.acknowledged().await.unwrap_or(0);

    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            () = closed.cancelled() => break,
            Ok(()) = pairings.changed() => break,
            // Unpaired, or paired again, from the command line: the link this key opened ends.
            _ = pairing_check.tick() => {
                if node.paired_key().await.ok().flatten() != paired {
                    break;
                }
            }
            _ = inventory.tick() => {
                let servers = inventory_of(state).await;
                if sent_inventory.as_ref() != Some(&servers) {
                    let message = ToHub::Inventory { version: node.version().to_owned(), servers: servers.clone() };
                    if outgoing.send(message).await.is_err() { break; }
                    sent_inventory = Some(servers);
                }
            }
            _ = audit.tick() => {
                match node.audit_after(sent_audit, u32::try_from(AUDIT_BATCH).unwrap_or(200)).await {
                    Ok(entries) if !entries.is_empty() => {
                        sent_audit = entries.last().map_or(sent_audit, |entry| entry.seq);
                        if outgoing.send(ToHub::Audit { entries }).await.is_err() { break; }
                    }
                    Ok(_) => {}
                    Err(error) => warn!(%error, "the audit log could not be read for the hub"),
                }
            }
            Some(_) = work.tasks.join_next(), if !work.tasks.is_empty() => {}
            frame = timeout(SILENCE_LIMIT, receiver.next()) => match frame {
                Ok(Ok(Some(message))) => work.take(message).await,
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    debug!(%error, "the link to the hub ended");
                    break;
                }
                Err(_) => {
                    debug!("the hub went silent");
                    break;
                }
            },
        }
    }
    closed.cancel();
    work.tasks.shutdown().await;
    drop(work);
    let _ = writer.await;
}

struct Work {
    state: AppState,
    node: Node,
    router: Router,
    hub: SocketAddr,
    outgoing: mpsc::Sender<ToHub>,
    tasks: JoinSet<()>,
    requests: HashMap<u64, AbortHandle>,
    bodies: HashMap<u64, mpsc::Sender<Bytes>>,
    subs: HashMap<u64, AbortHandle>,
    bans: HubBans,
}

/// The hub's bans as their batches come, until the last, which makes them whole.
#[derive(Default)]
struct HubBans {
    held: Vec<HubBan>,
    /// More than a node keeps came: this sending is left out whole, since a part of it taken as
    /// the whole would lift the rest.
    too_many: bool,
}

impl HubBans {
    /// Every ban the hub holds, once the last batch came and none was left out.
    fn add(&mut self, batch: Vec<HubBan>, last: bool) -> Option<Vec<HubBan>> {
        if !self.too_many && self.held.len() + batch.len() > MAX_HUB_BANS {
            warn!("the hub sends more bans than a node keeps: they are left out");
            self.too_many = true;
            self.held.clear();
        }
        if !self.too_many {
            self.held.extend(batch);
        }
        if !last {
            return None;
        }
        let held = std::mem::take(&mut self.held);
        (!std::mem::take(&mut self.too_many)).then_some(held)
    }
}

impl Work {
    async fn take(&mut self, message: ToNode) {
        self.requests.retain(|_, task| !task.is_finished());
        self.subs.retain(|_, task| !task.is_finished());
        match message {
            ToNode::Request(request) => self.request(request),
            ToNode::Body { id, data, last } => {
                let Some(body) = self.bodies.get(&id) else {
                    return;
                };
                // A route that stops reading its body holds the link up for this long at most.
                let taken = match decode_vec(&data) {
                    Some(piece) => timeout(HANDOFF_LIMIT, body.send(Bytes::from(piece)))
                        .await
                        .is_ok_and(|sent| sent.is_ok()),
                    None => false,
                };
                if !taken || last {
                    self.bodies.remove(&id);
                }
            }
            ToNode::Cancel { id } => {
                self.bodies.remove(&id);
                if let Some(task) = self.requests.remove(&id) {
                    task.abort();
                }
            }
            ToNode::Subscribe {
                id,
                topic,
                server,
                since,
                who,
            } => {
                if self.subs.len() >= TOPICS_AT_ONCE {
                    let refused = serde_json::to_value(ServerMessage::Error {
                        code: ErrorCode::TooManySockets,
                    })
                    .unwrap_or_default();
                    let _ = self.outgoing.try_send(ToHub::Live {
                        sub: id,
                        message: refused,
                    });
                    return;
                }
                let task = self.tasks.spawn(follow(
                    self.state.clone(),
                    self.relayed(who),
                    id,
                    topic,
                    server,
                    since,
                    self.outgoing.clone(),
                ));
                self.subs.insert(id, task);
            }
            ToNode::Unsubscribe { id } => {
                if let Some(task) = self.subs.remove(&id) {
                    task.abort();
                }
            }
            ToNode::AuditAck { seq } => {
                if let Err(error) = self.node.acknowledge(seq).await {
                    warn!(%error, "the hub's acknowledgement could not be kept");
                }
            }
            ToNode::Bans { bans, last } => {
                if let Some(bans) = self.bans.add(bans, last) {
                    let (state, node) = (self.state.clone(), self.node.clone());
                    self.tasks
                        .spawn(async move { take_bans(&state, &node, bans).await });
                }
            }
        }
    }

    fn relayed(&self, who: Who) -> Relayed {
        Relayed {
            who,
            host_code: self.node.settings().borrow().host_code,
            client: Client::new(self.hub.ip(), Some("observer-hub")),
        }
    }

    fn request(&mut self, request: Relayed_) {
        let id = request.id;
        if self.requests.len() >= REQUESTS_AT_ONCE {
            let answer = Failure::from(ErrorCode::Busy).into_response();
            let outgoing = self.outgoing.clone();
            self.tasks
                .spawn(async move { answer_with(id, answer, &outgoing).await });
            return;
        }
        let body = if request.more {
            let (pieces, receiver) = mpsc::channel::<Bytes>(8);
            self.bodies.insert(id, pieces);
            let first = request.body.as_deref().and_then(decode_vec).unwrap_or_default();
            let rest = stream::unfold(receiver, |mut receiver| async move {
                receiver
                    .recv()
                    .await
                    .map(|piece| (Ok::<_, Infallible>(piece), receiver))
            });
            Body::from_stream(
                stream::once(async move { Ok::<_, Infallible>(Bytes::from(first)) }).chain(rest),
            )
        } else {
            Body::from(request.body.as_deref().and_then(decode_vec).unwrap_or_default())
        };
        let relayed = self.relayed(request.who.clone());
        let task = self.tasks.spawn(answer(
            self.router.clone(),
            self.hub,
            relayed,
            request,
            body,
            self.outgoing.clone(),
        ));
        self.requests.insert(id, task);
    }
}

/// Runs one of the hub's requests through the API's own router and sends back its answer.
async fn answer(
    router: Router,
    hub: SocketAddr,
    relayed: Relayed,
    request: Relayed_,
    body: Body,
    outgoing: mpsc::Sender<ToHub>,
) {
    let id = request.id;
    let response = match build(&request, body) {
        Some(mut built) => {
            built.extensions_mut().insert(ConnectInfo(hub));
            built.extensions_mut().insert(relayed);
            match router.oneshot(built).await {
                Ok(response) => response,
                Err(never) => match never {},
            }
        }
        None => Failure::from(ErrorCode::NotFound).into_response(),
    };
    answer_with(id, response, &outgoing).await;
}

/// The request as the router takes it: a route of one server, and nothing else.
fn build(request: &Relayed_, body: Body) -> Option<Request> {
    let path = &request.path;
    let plain = path.starts_with("/servers/")
        && path.is_ascii()
        && !path.contains(['?', '#', '\\'])
        && !path.contains("//")
        && !path.split('/').any(|part| part == ".." || part == ".");
    let query = request.query.as_deref().filter(|query| !query.contains('#'));
    if !plain || request.query.is_some() != query.is_some() {
        return None;
    }
    let uri = match query {
        Some(query) => format!("/api{path}?{query}"),
        None => format!("/api{path}"),
    };
    let method = Method::from_bytes(request.method.as_bytes()).ok()?;
    let mut builder = axum::http::Request::builder().method(method).uri(uri);
    if let Some(content_type) = &request.content_type {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    builder.body(body).ok()
}

/// Sends a response to the hub, its body in pieces.
async fn answer_with(id: u64, response: Response, outgoing: &mpsc::Sender<ToHub>) {
    let (parts, body) = response.into_parts();
    let text = |name| {
        parts
            .headers
            .get(name)
            .and_then(|value: &axum::http::HeaderValue| value.to_str().ok())
            .map(str::to_owned)
    };
    let mut pieces = Pieces {
        body,
        held: Vec::new(),
        ended: false,
    };
    let first = pieces.next().await;
    let head = Answer {
        id,
        status: parts.status.as_u16(),
        content_type: text(header::CONTENT_TYPE),
        disposition: text(header::CONTENT_DISPOSITION),
        body: (!first.is_empty()).then(|| encode(&first)),
        more: !pieces.done(),
    };
    if outgoing.send(ToHub::Response(head)).await.is_err() {
        return;
    }
    while !pieces.done() {
        let data = pieces.next().await;
        let piece = ToHub::Body {
            id,
            data: encode(&data),
            last: pieces.done(),
        };
        if outgoing.send(piece).await.is_err() {
            return;
        }
    }
}

/// A response's body, read a piece at a time.
struct Pieces {
    body: Body,
    held: Vec<u8>,
    ended: bool,
}

impl Pieces {
    /// Up to a piece's worth of what is left.
    async fn next(&mut self) -> Vec<u8> {
        while self.held.len() < CHUNK_BYTES && !self.ended {
            match self.body.frame().await {
                Some(Ok(frame)) => {
                    if let Ok(data) = frame.into_data() {
                        self.held.extend_from_slice(&data);
                    }
                }
                Some(Err(_)) | None => self.ended = true,
            }
        }
        let rest = self.held.split_off(self.held.len().min(CHUNK_BYTES));
        std::mem::replace(&mut self.held, rest)
    }

    fn done(&self) -> bool {
        self.ended && self.held.is_empty()
    }
}

/// Follows a topic of one of this node's servers for one of the hub's users, as the panel's
/// websocket would: the topic's permission on that server, its snapshot, then its events.
async fn follow(
    state: AppState,
    relayed: Relayed,
    sub: u64,
    topic: Topic,
    server: String,
    since: Option<u64>,
    outgoing: mpsc::Sender<ToHub>,
) {
    let send = |message: ServerMessage| {
        let outgoing = outgoing.clone();
        async move {
            let message = serde_json::to_value(&message).unwrap_or_default();
            outgoing.send(ToHub::Live { sub, message }).await.is_ok()
        }
    };
    let who = &relayed.who;
    let caller = Caller::relayed(
        who.id,
        &who.name,
        who.owner && relayed.host_code,
        who.permissions,
        Some(&server),
        None,
        relayed.client.clone(),
    )
    .on(&server);
    if !topics::of_server(topic) {
        send(ServerMessage::Error {
            code: ErrorCode::InvalidRequest,
        })
        .await;
        return;
    }
    if !topics::allows(topic, caller.permissions) {
        send(ServerMessage::Unsubscribed {
            topic,
            reason: UnsubscribeReason::Forbidden,
        })
        .await;
        return;
    }
    if !topics::runs(topic, &state.features) {
        send(ServerMessage::Unsubscribed {
            topic,
            reason: UnsubscribeReason::Disabled,
        })
        .await;
        return;
    }
    let Some(scope) = state.server(&server) else {
        send(ServerMessage::Error {
            code: ErrorCode::ServerNotFound,
        })
        .await;
        return;
    };
    let feed = match topics::open(topic, since, &state, Some(&scope), &caller).await {
        Ok(feed) => feed,
        Err(error) => {
            warn!(%error, ?topic, "a topic the hub asked for could not start");
            send(ServerMessage::Error {
                code: ErrorCode::Internal,
            })
            .await;
            return;
        }
    };
    if !send(ServerMessage::Snapshot(feed.snapshot)).await {
        return;
    }
    let Some(mut events) = feed.events else {
        return;
    };
    while let Some(delivery) = events.next().await {
        let message = match delivery {
            Delivery::Event(event) => ServerMessage::Event(*event),
            Delivery::Missed => ServerMessage::Resync { topic },
        };
        let missed = matches!(message, ServerMessage::Resync { .. });
        if !send(message).await || missed {
            return;
        }
    }
}

/// What this node runs, for its hub.
async fn inventory_of(state: &AppState) -> Vec<NodeServer> {
    let several = state.features.runs(Feature::Servers);
    match state.servers.list(several).await {
        Ok(list) => list
            .servers
            .into_iter()
            .map(|entry| NodeServer {
                state: state
                    .server(&entry.id)
                    .map(|server| server.supervision.status().borrow().state),
                id: entry.id,
                name: entry.name,
                permissions: Permissions::NONE,
            })
            .collect(),
        Err(error) => {
            warn!(%error, "the servers could not be listed for the hub");
            Vec::new()
        }
    }
}

/// While the node's owner wants it, its own panel answers loopback peers only: the hub is the way
/// in from elsewhere, and the host's own browser the way in when the hub is gone.
pub(crate) async fn loopback_only(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let loopback_only = state
        .node
        .as_ref()
        .filter(|_| state.features.runs(Feature::Node))
        .is_some_and(|node| node.settings().borrow().loopback_panel);
    let remote = request.extensions().get::<Remote>().copied();
    let relayed = request.extensions().get::<Relayed>().is_some();
    if loopback_only && !relayed && remote.is_some_and(|remote| !remote.ip.is_loopback()) {
        return Failure::from(ErrorCode::Forbidden).into_response();
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_a_minute_with_less_than_a_second_drawn() {
        for (attempt, base) in [(0, 1), (1, 2), (3, 8), (5, 32), (6, 60), (20, 60)] {
            let wait = retry(attempt);
            assert!(wait >= Duration::from_secs(base), "{attempt}: {wait:?}");
            assert!(wait < Duration::from_secs(base + 1), "{attempt}: {wait:?}");
        }
    }

    fn hub_ban(code: &str) -> HubBan {
        HubBan {
            code: code.to_owned(),
            name: None,
            license: None,
            reason: "Aimbot".to_owned(),
            by: "ada".to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
            ends_at: None,
            held: Vec::new(),
        }
    }

    #[test]
    fn the_hub_s_bans_are_taken_whole_at_their_last_batch_or_not_at_all() {
        let mut bans = HubBans::default();

        assert_eq!(bans.add(vec![hub_ban("AAAA-AAAA")], false), None);
        let whole = bans.add(vec![hub_ban("BBBB-BBBB")], true).unwrap();
        assert_eq!(whole.len(), 2);

        let many = vec![hub_ban("CCCC-CCCC"); MAX_HUB_BANS];
        assert_eq!(bans.add(many, false), None);
        assert_eq!(bans.add(vec![hub_ban("DDDD-DDDD")], false), None);
        assert_eq!(bans.add(vec![hub_ban("EEEE-EEEE")], true), None);

        let next = bans.add(vec![hub_ban("FFFF-FFFF")], true).unwrap();
        assert_eq!(next.len(), 1);
    }

    #[test]
    fn only_a_route_of_one_server_is_built() {
        let request = |path: &str, query: Option<&str>| Relayed_ {
            id: 1,
            method: "GET".to_owned(),
            path: path.to_owned(),
            query: query.map(str::to_owned),
            content_type: None,
            body: None,
            more: false,
            deadline_ms: 1000,
            who: Who {
                id: 1,
                name: "ada".to_owned(),
                owner: false,
                permissions: Permissions::NONE,
                reauthenticated: false,
            },
        };
        let built = |path, query| {
            build(&request(path, query), Body::empty()).map(|request| request.uri().to_string())
        };

        assert_eq!(
            built("/servers/default/console", None).as_deref(),
            Some("/api/servers/default/console")
        );
        assert_eq!(
            built("/servers/default/logs", Some("limit=5")).as_deref(),
            Some("/api/servers/default/logs?limit=5")
        );
        for refused in [
            "/users",
            "/servers/../users",
            "/servers/default/../../users",
            "/servers//x",
            "/servers/default/x?y",
            "/servers/défaut/x",
        ] {
            assert_eq!(built(refused, None), None, "{refused}");
        }
        assert_eq!(built("/servers/default/x", Some("a#b")), None);
    }
}
