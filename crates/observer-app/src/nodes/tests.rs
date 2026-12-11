//! A hub and a node, each over its own database, talking over a real socket on loopback.

use std::time::Duration;

use jiff::SignedDuration;
use observer_domain::audit::AuditAction;
use observer_domain::bans::HubBan;
use observer_domain::error::ErrorCode;
use observer_domain::nodes::{HubLinkState, NodeAdd, NodePair, NodeState};
use observer_link::handshake::{Challenge, Exchange, LIMIT, Opening, Outcome, Proof, Purpose, Refusal, Side};
use observer_link::keys::Identity;
use observer_link::pairing::{HubUrl, Pairing};
use observer_link::{decode, encode, socket};
use tokio::net::TcpListener;

use super::*;
use crate::Caller;
use crate::tests::Lab;

const VERSION: &str = "1.0.0";

struct Hubside {
    lab: Lab,
    owner: Caller,
    hub: Hub,
    url: HubUrl,
}

async fn hubside(tls: bool) -> Hubside {
    let lab = Lab::new().await;
    let owner = lab.caller(&lab.owner().await).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let scheme = if tls { "wss" } else { "ws" };
    let url = format!("{scheme}://127.0.0.1:{port}");
    let hub = Hub::start(HubSetup {
        db: lab.db.clone(),
        clock: lab.clock.clone(),
        data_dir: lab.dir.path().to_path_buf(),
        url: Some(url.clone()),
        port,
        tls,
        version: VERSION.to_owned(),
    })
    .unwrap();
    let acceptor = hub.acceptor().unwrap();
    let serving = hub.clone();
    tokio::spawn(async move {
        loop {
            let (tcp, _) = listener.accept().await.unwrap();
            let (hub, acceptor) = (serving.clone(), acceptor.clone());
            tokio::spawn(async move {
                if let Ok(socket) = acceptor.accept(tcp).await {
                    hub.serve(socket, ()).await;
                }
            });
        }
    });
    Hubside {
        lab,
        owner,
        hub,
        url: HubUrl::parse(&url).unwrap(),
    }
}

struct Nodeside {
    lab: Lab,
    owner: Caller,
    node: Node,
}

async fn new_node(version: &str) -> Nodeside {
    let lab = Lab::new().await;
    let owner = lab.caller(&lab.owner().await).await;
    let node = Node::load(NodeSetup {
        db: lab.db.clone(),
        clock: lab.clock.clone(),
        data_dir: lab.dir.path().to_path_buf(),
        version: version.to_owned(),
    })
    .await
    .unwrap();
    Nodeside { lab, owner, node }
}

impl Hubside {
    async fn pairing(&self, id: &str) -> String {
        let new = NodeAdd {
            id: id.to_owned(),
            name: id.to_uppercase(),
        };
        self.hub.add(&self.owner, new, None).await.unwrap().pairing
    }

    async fn state(&self, id: &str) -> NodeState {
        let list = self.hub.list(&self.owner).await.unwrap();
        list.nodes
            .into_iter()
            .find(|node| node.id == id)
            .map(|node| node.state)
            .unwrap()
    }

    async fn becomes(&self, id: &str, state: NodeState) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while self.state(id).await != state {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{id} never became {state:?}"));
    }
}

impl Nodeside {
    async fn pair(&self, pairing: String) -> Result<observer_domain::nodes::NodeLink, crate::Error> {
        self.node.pair(Some(&self.owner), NodePair { pairing }).await
    }

    async fn link(&self) -> HubLinkState {
        self.node.view().await.unwrap().hub.unwrap().link
    }
}

async fn paired(hubside: &Hubside, id: &str) -> Nodeside {
    let nodeside = new_node(VERSION).await;
    nodeside.pair(hubside.pairing(id).await).await.unwrap();
    nodeside
}

async fn audited(lab: &Lab, action: AuditAction) -> bool {
    !lab.entries(action).await.is_empty()
}

#[tokio::test]
async fn a_node_pairs_once_then_proves_its_key_at_every_connection_over_pinned_tls() {
    let hubside = hubside(true).await;
    let nodeside = new_node(VERSION).await;
    let pairing = hubside.pairing("paris").await;

    let link = nodeside.pair(pairing.clone()).await.unwrap();

    let hub = link.hub.unwrap();
    assert_eq!(hub.node, "paris");
    assert!(hub.pinned_certificate);
    assert_eq!(hubside.state("paris").await, NodeState::Offline);
    let other = new_node(VERSION).await;
    let again = other.pair(pairing).await.unwrap_err();
    assert_eq!(
        again.code(),
        Some(ErrorCode::PairingRefused),
        "a code serves once"
    );

    let opened = nodeside.node.open().await.unwrap().unwrap();
    hubside.becomes("paris", NodeState::Online).await;
    assert_eq!(nodeside.link().await, HubLinkState::Online);
    drop(opened);
    hubside.becomes("paris", NodeState::Offline).await;

    assert!(audited(&hubside.lab, AuditAction::NodeAdded).await);
    assert!(audited(&hubside.lab, AuditAction::NodePaired).await);
    assert!(audited(&nodeside.lab, AuditAction::HubPaired).await);
}

#[tokio::test]
async fn a_pairing_string_expires_after_thirty_minutes() {
    let hubside = hubside(false).await;
    let nodeside = new_node(VERSION).await;
    let pairing = hubside.pairing("paris").await;
    hubside.lab.clock.advance(SignedDuration::from_mins(31));

    let refused = nodeside.pair(pairing).await.unwrap_err();

    assert_eq!(refused.code(), Some(ErrorCode::PairingRefused));
    assert_eq!(hubside.state("paris").await, NodeState::Expired);
    assert!(nodeside.node.view().await.unwrap().hub.is_none());
}

#[tokio::test]
async fn a_hub_that_does_not_prove_the_string_s_key_or_certificate_is_refused() {
    let hubside = hubside(true).await;
    let nodeside = new_node(VERSION).await;
    let written = Pairing::decode(&hubside.pairing("paris").await).unwrap();

    let other_certificate = Pairing {
        certificate: Some([0; 32]),
        ..written.clone()
    };
    let refused = nodeside.pair(other_certificate.encode()).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::HubIdentityMismatch));

    let other_key = Pairing {
        hub_key: Identity::generate().unwrap().public(),
        ..written.clone()
    };
    let refused = nodeside.pair(other_key.encode()).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::HubIdentityMismatch));
    assert!(audited(&nodeside.lab, AuditAction::HubSignatureRefused).await);

    // Neither spent the code: the hub never saw a proof it could take.
    nodeside.pair(written.encode()).await.unwrap();
}

/// Opens a connection that names `node` and signs with `key`.
async fn hello(url: &HubUrl, node: &str, nonce: [u8; 32], key: &Identity) -> Outcome {
    let mut socket = socket::connect(url, None).await.unwrap();
    socket
        .send(&Opening::Hello {
            node: node.to_owned(),
            nonce: encode(&nonce),
            version: VERSION.to_owned(),
        })
        .await
        .unwrap();
    let (connection, hub_nonce) = match socket.receive::<Challenge>(LIMIT).await.unwrap() {
        Challenge::Challenge {
            connection, nonce, ..
        } => (connection, nonce),
        Challenge::Refused { reason } => return Outcome::Refused { reason },
    };
    let exchange = Exchange {
        purpose: Purpose::Connect,
        connection: decode(&connection).unwrap(),
        node_nonce: nonce,
        hub_nonce: decode(&hub_nonce).unwrap(),
    };
    socket
        .send(&Proof {
            signature: exchange.sign(key, Side::Node, node.as_bytes()),
        })
        .await
        .unwrap();
    socket.receive(LIMIT).await.unwrap()
}

#[tokio::test]
async fn a_connection_that_signs_with_another_key_is_closed_and_audited() {
    let hubside = hubside(false).await;
    let _nodeside = paired(&hubside, "paris").await;

    let outcome = hello(&hubside.url, "paris", [5; 32], &Identity::generate().unwrap()).await;

    assert_eq!(
        outcome,
        Outcome::Refused {
            reason: Refusal::Signature
        }
    );
    assert!(audited(&hubside.lab, AuditAction::NodeSignatureRefused).await);
    assert_eq!(hubside.state("paris").await, NodeState::Offline);
}

#[tokio::test]
async fn an_opening_whose_nonce_was_seen_is_refused_before_any_challenge() {
    let hubside = hubside(false).await;
    let _nodeside = paired(&hubside, "paris").await;
    hello(&hubside.url, "paris", [6; 32], &Identity::generate().unwrap()).await;

    let mut socket = socket::connect(&hubside.url, None).await.unwrap();
    socket
        .send(&Opening::Hello {
            node: "paris".to_owned(),
            nonce: encode(&[6; 32]),
            version: VERSION.to_owned(),
        })
        .await
        .unwrap();
    let replayed: Outcome = socket.receive(LIMIT).await.unwrap();

    assert_eq!(
        replayed,
        Outcome::Refused {
            reason: Refusal::Signature
        }
    );
}

#[tokio::test]
async fn a_node_the_hub_removed_can_no_longer_connect() {
    let hubside = hubside(false).await;
    let nodeside = paired(&hubside, "paris").await;

    hubside.hub.remove(&hubside.owner, "paris").await.unwrap();
    let refused = nodeside.node.open().await.err().unwrap();

    assert_eq!(refused.code(), Some(ErrorCode::NodeNotPaired));
    assert_eq!(nodeside.link().await, HubLinkState::Revoked);
    assert!(audited(&hubside.lab, AuditAction::NodeRemoved).await);
}

#[tokio::test]
async fn a_node_of_another_version_is_kept_out_and_shown_outdated() {
    let hubside = hubside(false).await;
    let nodeside = new_node("1.1.0").await;
    nodeside.pair(hubside.pairing("paris").await).await.unwrap();

    let refused = nodeside.node.open().await.err().unwrap();

    assert_eq!(refused.code(), Some(ErrorCode::NodeOutdated));
    assert_eq!(nodeside.link().await, HubLinkState::Outdated);
    assert_eq!(hubside.state("paris").await, NodeState::Outdated);
}

#[tokio::test]
async fn a_node_restored_without_its_key_file_reads_as_lost() {
    let hubside = hubside(false).await;
    let nodeside = paired(&hubside, "paris").await;
    let key = nodeside.lab.dir.path().join(NODE_FOLDER).join(NODE_KEY_FILE);
    std::fs::remove_file(key).unwrap();

    assert!(nodeside.node.open().await.unwrap().is_none());
    assert_eq!(nodeside.link().await, HubLinkState::Revoked);
}

#[tokio::test]
async fn unpairing_forgets_the_hub_and_the_key() {
    let hubside = hubside(false).await;
    let nodeside = paired(&hubside, "paris").await;
    let key = nodeside.lab.dir.path().join(NODE_FOLDER).join(NODE_KEY_FILE);
    assert!(key.exists());

    let link = nodeside.node.unpair(Some(&nodeside.owner)).await.unwrap();

    assert!(link.hub.is_none());
    assert!(!key.exists());
    assert!(nodeside.node.open().await.unwrap().is_none());
    assert!(audited(&nodeside.lab, AuditAction::HubUnpaired).await);
}

#[tokio::test]
async fn an_outdated_node_hears_the_hub_ask_for_its_version_once_the_hub_proved_its_key() {
    let hubside = hubside(false).await;
    let nodeside = new_node("0.9.0").await;
    nodeside.pair(hubside.pairing("paris").await).await.unwrap();
    assert!(nodeside.node.open().await.is_err());
    assert!(nodeside.node.take_update().is_none());

    let asked = hubside.hub.request_update(&hubside.owner, "paris").await.unwrap();
    let refused = nodeside.node.open().await.err().unwrap();

    assert!(asked.update_requested_at.is_some());
    assert_eq!(refused.code(), Some(ErrorCode::NodeOutdated));
    let update = nodeside.node.take_update().unwrap();
    assert_eq!(update.version, VERSION);
    assert_eq!(update.by, hubside.owner.username);
    assert!(nodeside.node.take_update().is_none());
    assert!(audited(&hubside.lab, AuditAction::NodeUpdateRequested).await);
}

#[tokio::test]
async fn the_request_holds_until_the_node_connects_with_the_hub_s_version() {
    let hubside = hubside(false).await;
    let nodeside = new_node("0.9.0").await;
    nodeside.pair(hubside.pairing("paris").await).await.unwrap();
    assert!(nodeside.node.open().await.is_err());
    hubside.hub.request_update(&hubside.owner, "paris").await.unwrap();

    let updated = Node::load(NodeSetup {
        db: nodeside.lab.db.clone(),
        clock: nodeside.lab.clock.clone(),
        data_dir: nodeside.lab.dir.path().to_path_buf(),
        version: VERSION.to_owned(),
    })
    .await
    .unwrap();
    let opened = updated.open().await.unwrap();

    assert!(opened.is_some());
    let list = hubside.hub.list(&hubside.owner).await.unwrap();
    assert_eq!(list.nodes[0].update_requested_at, None);
}

#[tokio::test]
async fn only_a_node_behind_the_hub_can_be_asked_to_update() {
    let hubside = hubside(false).await;
    let newer = new_node("1.1.0").await;
    newer.pair(hubside.pairing("paris").await).await.unwrap();
    assert!(newer.node.open().await.is_err());
    let current = paired(&hubside, "lyon").await;
    drop(current.node.open().await.unwrap());

    for node in ["paris", "lyon"] {
        let refused = hubside
            .hub
            .request_update(&hubside.owner, node)
            .await
            .err()
            .unwrap();
        assert_eq!(refused.code(), Some(ErrorCode::NodeUpToDate), "{node}");
    }
    let unknown = hubside
        .hub
        .request_update(&hubside.owner, "nowhere")
        .await
        .err()
        .unwrap();
    assert_eq!(unknown.code(), Some(ErrorCode::NodeNotFound));
}

#[tokio::test]
async fn the_list_names_the_hub_s_version_only_for_a_node_behind_it() {
    let hubside = hubside(false).await;
    let older = new_node("0.9.0").await;
    older.pair(hubside.pairing("paris").await).await.unwrap();
    assert!(older.node.open().await.is_err());
    let newer = new_node("1.1.0").await;
    newer.pair(hubside.pairing("nice").await).await.unwrap();
    assert!(newer.node.open().await.is_err());
    let current = paired(&hubside, "lyon").await;
    let _link = current.node.open().await.unwrap();
    hubside.pairing("brest").await;

    let list = hubside.hub.list(&hubside.owner).await.unwrap();

    let update_to = |id: &str| {
        list.nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.update_to.clone())
            .unwrap()
    };
    assert_eq!(update_to("paris").as_deref(), Some(VERSION));
    assert_eq!(update_to("nice"), None);
    assert_eq!(update_to("lyon"), None);
    assert_eq!(update_to("brest"), None);
}

fn hub_ban(code: &str, license: &str, ends_at: Option<jiff::Timestamp>) -> HubBan {
    HubBan {
        code: code.to_owned(),
        name: Some("kaito".to_owned()),
        license: Some(format!("license:{license}")),
        reason: "Aimbot".to_owned(),
        by: "ada".to_owned(),
        created_at: "2026-12-08T01:00:00Z".parse().unwrap(),
        ends_at,
        held: vec![("license".to_owned(), license.to_owned())],
    }
}

async fn ban_at(lab: &Lab, code: &'static str, server: Option<&'static str>) {
    let at = lab.clock.now();
    lab.db
        .write(move |tx| {
            observer_store::bans::insert(
                tx,
                &observer_store::bans::NewBan {
                    code,
                    server,
                    player: None,
                    name: None,
                    license: None,
                    reason: "Aimbot",
                    by_user: None,
                    by_name: "ada",
                    at,
                    ends_at: None,
                    held: &[("license".to_owned(), "a".repeat(40))],
                    txadmin_id: None,
                    lifted: None,
                },
            )
        })
        .await
        .unwrap();
}

async fn node_ban(lab: &Lab, code: &'static str) -> Option<observer_domain::bans::Ban> {
    let now = lab.clock.now();
    lab.db
        .read(move |conn| observer_store::bans::by_code(conn, "default", code, now))
        .await
        .unwrap()
}

#[tokio::test]
async fn the_hub_sends_the_bans_it_holds_on_every_server_and_none_of_another_hub_s() {
    let hubside = hubside(false).await;
    ban_at(&hubside.lab, "AAAA-AAAA", None).await;
    ban_at(&hubside.lab, "BBBB-BBBB", Some("default")).await;
    let taken = Node::load(NodeSetup {
        db: hubside.lab.db.clone(),
        clock: hubside.lab.clock.clone(),
        data_dir: hubside.lab.dir.path().to_path_buf(),
        version: VERSION.to_owned(),
    })
    .await
    .unwrap();
    taken
        .take_bans(vec![hub_ban("CCCC-CCCC", &"c".repeat(40), None)])
        .await
        .unwrap();

    let (_, sent) = hubside.hub.bans_for_nodes().await.unwrap();

    let codes: Vec<&str> = sent.iter().map(|ban| ban.code.as_str()).collect();
    assert_eq!(codes, ["AAAA-AAAA"]);
    assert_eq!(sent[0].held, [("license".to_owned(), "a".repeat(40))]);
}

#[tokio::test]
async fn a_node_takes_the_hub_s_bans_whole_and_lifts_those_the_hub_no_longer_holds() {
    let nodeside = new_node(VERSION).await;
    let lab = &nodeside.lab;
    ban_at(lab, "LLLL-LLLL", None).await;
    let later: jiff::Timestamp = "2027-01-01T00:00:00Z".parse().unwrap();

    let added = nodeside
        .node
        .take_bans(vec![
            hub_ban("AAAA-AAAA", &"a".repeat(40), None),
            hub_ban("LLLL-LLLL", &"b".repeat(40), None),
            hub_ban("not a code", &"c".repeat(40), None),
        ])
        .await
        .unwrap();
    assert_eq!(added, ["AAAA-AAAA"]);
    let kept = node_ban(lab, "AAAA-AAAA").await.unwrap();
    assert!(kept.from_hub);
    assert_eq!(kept.server, None);
    assert_eq!(kept.by, "hub:ada");
    assert!(!node_ban(lab, "LLLL-LLLL").await.unwrap().from_hub);
    assert!(audited(lab, AuditAction::HubBansReceived).await);

    let again = nodeside
        .node
        .take_bans(vec![hub_ban("AAAA-AAAA", &"a".repeat(40), None)])
        .await
        .unwrap();
    assert_eq!(again, Vec::<String>::new());
    let changed = nodeside
        .node
        .take_bans(vec![hub_ban("AAAA-AAAA", &"a".repeat(40), Some(later))])
        .await
        .unwrap();
    assert_eq!(changed, ["AAAA-AAAA"]);
    assert_eq!(node_ban(lab, "AAAA-AAAA").await.unwrap().ends_at, Some(later));

    nodeside.node.take_bans(Vec::new()).await.unwrap();

    let lifted = node_ban(lab, "AAAA-AAAA").await.unwrap();
    assert_eq!(lifted.lifted.map(|lift| lift.by).as_deref(), Some("hub"));
    assert!(node_ban(lab, "LLLL-LLLL").await.unwrap().lifted.is_none());

    let back = nodeside
        .node
        .take_bans(vec![hub_ban("AAAA-AAAA", &"a".repeat(40), Some(later))])
        .await
        .unwrap();
    assert_eq!(back, ["AAAA-AAAA"]);
    assert!(node_ban(lab, "AAAA-AAAA").await.unwrap().lifted.is_none());
}

#[tokio::test]
async fn a_node_that_leaves_its_hub_keeps_the_hub_s_bans_as_its_own() {
    let hubside = hubside(false).await;
    let nodeside = paired(&hubside, "paris").await;
    nodeside
        .node
        .take_bans(vec![hub_ban("AAAA-AAAA", &"a".repeat(40), None)])
        .await
        .unwrap();
    assert!(node_ban(&nodeside.lab, "AAAA-AAAA").await.unwrap().from_hub);

    nodeside.node.unpair(Some(&nodeside.owner)).await.unwrap();

    let kept = node_ban(&nodeside.lab, "AAAA-AAAA").await.unwrap();
    assert!(!kept.from_hub);
    assert!(kept.lifted.is_none());
    let unpaired = nodeside.lab.entries(AuditAction::HubUnpaired).await;
    assert_eq!(unpaired[0].details["bansKept"], serde_json::json!(1));
}

#[tokio::test]
async fn a_ban_of_one_of_the_hub_s_own_servers_sends_its_nodes_nothing_again() {
    let hubside = hubside(false).await;
    ban_at(&hubside.lab, "AAAA-AAAA", None).await;
    let (before, _) = hubside.hub.bans_for_nodes().await.unwrap();

    ban_at(&hubside.lab, "BBBB-BBBB", Some("default")).await;
    let (local, _) = hubside.hub.bans_for_nodes().await.unwrap();
    ban_at(&hubside.lab, "CCCC-CCCC", None).await;
    let (everywhere, sent) = hubside.hub.bans_for_nodes().await.unwrap();

    assert_eq!(local, before);
    assert_ne!(everywhere, before);
    assert_eq!(sent.len(), 2);
}
