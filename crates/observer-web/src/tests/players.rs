//! The players over HTTP: who may read them, what a search may ask for, and the erasures and
//! retentions only the owner may change, with the password again.

use axum::http::{Method, StatusCode};
use jiff::SignedDuration;
use observer_domain::players::IdentifierKind;
use observer_store::players::{self, Seen};
use serde_json::{Value, json};

use super::{OWNER_PASSWORD, Server, Session};

const DASHBOARD_VIEW: &str = "1";
const PLAYERS_VIEW: &str = "4000";
const PLAYER_IDENTIFIERS_VIEW: &str = "8000";
const LICENSE: &str = "license:0123456789abcdef0123456789abcdef01234567";
const DISCORD: &str = "123456789012345678";

impl Server {
    /// A player Observer saw, as a confirmed join writes them.
    async fn seen_player(&self) -> i64 {
        let at = self.clock.now();
        self.db
            .write(move |tx| {
                players::record_seen(
                    tx,
                    &Seen {
                        server: "default",
                        license: LICENSE,
                        name: Some("Ada"),
                        others: &[(IdentifierKind::Discord, DISCORD.to_owned())],
                        at,
                        pseudonym: [7; 16],
                    },
                )
            })
            .await
            .unwrap()
            .0
    }

    async fn reauthenticate_owner(&self, session: &Session) {
        let reply = self
            .call(
                Method::POST,
                "/api/auth/reauth",
                Some(session),
                Some(json!({ "password": OWNER_PASSWORD })),
            )
            .await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);
    }
}

fn search(text: &str) -> String {
    format!("/api/servers/default/players?search={text}")
}

#[tokio::test]
async fn players_open_to_their_own_permission() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.seen_player().await;
    let dashboard = server.member(&owner, "grace", DASHBOARD_VIEW).await;
    let moderator = server.member(&owner, "hopper", PLAYERS_VIEW).await;

    let refused = server
        .call(
            Method::GET,
            "/api/servers/default/players",
            Some(&dashboard),
            None,
        )
        .await;
    let listed = server
        .call(
            Method::GET,
            "/api/servers/default/players",
            Some(&moderator),
            None,
        )
        .await;
    let online = server
        .call(
            Method::GET,
            "/api/servers/default/players/online",
            Some(&moderator),
            None,
        )
        .await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.json()["params"]["permission"], "playersView");
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(listed.json()["players"][0]["license"], LICENSE);
    assert_eq!(listed.json()["players"][0]["online"], false);
    assert_eq!(online.json(), json!({ "players": [] }));
}

#[tokio::test]
async fn a_search_by_another_identifier_than_the_licence_needs_its_own_permission() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.seen_player().await;
    let moderator = server.member(&owner, "hopper", PLAYERS_VIEW).await;
    let investigator = server.member(&owner, "lovelace", PLAYER_IDENTIFIERS_VIEW).await;

    let refused = server
        .call(
            Method::GET,
            &search(&format!("discord:{DISCORD}")),
            Some(&moderator),
            None,
        )
        .await;
    let bare = server
        .call(Method::GET, &search(DISCORD), Some(&moderator), None)
        .await;
    let by_licence = server
        .call(Method::GET, &search(&LICENSE[8..]), Some(&moderator), None)
        .await;
    let found = server
        .call(
            Method::GET,
            &search(&format!("discord:{DISCORD}")),
            Some(&investigator),
            None,
        )
        .await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.json()["params"]["permission"], "playerIdentifiersView");
    assert_eq!(bare.status, StatusCode::OK);
    assert_eq!(bare.json()["players"], json!([]));
    assert_eq!(by_licence.json()["players"][0]["name"], "Ada");
    assert_eq!(found.json()["players"][0]["name"], "Ada");
}

#[tokio::test]
async fn a_search_never_takes_an_address() {
    let server = Server::new().await;
    let owner = server.owner().await;

    for text in ["192.0.2.7", "ip:192.0.2.7"] {
        let refused = server.call(Method::GET, &search(text), Some(&owner), None).await;

        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(refused.json()["code"], "address_search");
    }
}

#[tokio::test]
async fn a_profile_shows_identifiers_and_links_only_to_who_may_see_them() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let id = server.seen_player().await;
    let moderator = server.member(&owner, "hopper", PLAYERS_VIEW).await;
    let investigator = server.member(&owner, "lovelace", PLAYER_IDENTIFIERS_VIEW).await;
    let path = format!("/api/servers/default/players/{id}");

    let plain = server.call(Method::GET, &path, Some(&moderator), None).await;
    let full = server.call(Method::GET, &path, Some(&investigator), None).await;
    let missing = server
        .call(
            Method::GET,
            "/api/servers/default/players/999",
            Some(&owner),
            None,
        )
        .await;

    assert_eq!(plain.status, StatusCode::OK, "{}", plain.text);
    assert_eq!(plain.json()["name"], "Ada");
    assert_eq!(plain.json()["identifiers"], Value::Null);
    assert_eq!(plain.json()["linked"], Value::Null);
    assert!(!plain.text.contains(DISCORD));
    assert_eq!(full.json()["identifiers"][0]["value"], DISCORD);
    assert_eq!(full.json()["linked"], json!([]));
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.json()["code"], "player_not_found");
}

#[tokio::test]
async fn forgetting_a_player_is_the_owners_with_the_password_again_and_the_audit_keeps_no_licence() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let id = server.seen_player().await;
    let investigator = server.member(&owner, "lovelace", PLAYER_IDENTIFIERS_VIEW).await;
    let path = format!("/api/servers/default/players/{id}");

    let by_staff = server
        .call(Method::DELETE, &path, Some(&investigator), None)
        .await;
    server.clock.advance(SignedDuration::from_mins(11));
    let without_password = server.call(Method::DELETE, &path, Some(&owner), None).await;
    server.reauthenticate_owner(&owner).await;
    let forgotten = server.call(Method::DELETE, &path, Some(&owner), None).await;
    let again = server.call(Method::DELETE, &path, Some(&owner), None).await;
    let profile = server.call(Method::GET, &path, Some(&owner), None).await;

    assert_eq!(by_staff.status, StatusCode::FORBIDDEN);
    assert_eq!(without_password.json()["code"], "reauth_required");
    assert_eq!(forgotten.status, StatusCode::NO_CONTENT, "{}", forgotten.text);
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(profile.status, StatusCode::NOT_FOUND);
    let entries = server.audited("player_forgotten").await;
    assert_eq!(entries.len(), 1);
    let target = entries[0]["target"].as_str().unwrap();
    assert_eq!(target.len(), 32);
    assert!(!entries[0].to_string().contains(&LICENSE[8..]));
    let file = std::fs::read_to_string(server.dir.path().join("data/players-forgotten")).unwrap();
    assert!(file.starts_with(target));
}

#[tokio::test]
async fn the_owner_changes_the_retentions_within_their_ranges() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let path = "/api/servers/default/players/settings";
    server.reauthenticate_owner(&owner).await;

    let defaults = server.call(Method::GET, path, Some(&owner), None).await;
    let refused = server
        .call(
            Method::PUT,
            path,
            Some(&owner),
            Some(json!({ "linkDays": 365, "addressDays": 400, "dayDays": 400, "profileDays": 730 })),
        )
        .await;
    let changed = server
        .call(
            Method::PUT,
            path,
            Some(&owner),
            Some(json!({ "linkDays": 180, "addressDays": 30, "dayDays": 400, "profileDays": null })),
        )
        .await;

    assert_eq!(
        defaults.json(),
        json!({ "linkDays": 365, "addressDays": 90, "dayDays": 400, "profileDays": 730 })
    );
    assert_eq!(refused.json()["code"], "invalid_players_settings");
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text);
    assert_eq!(changed.json()["profileDays"], Value::Null);
    let entries = server.audited("players_retention_changed").await;
    assert_eq!(entries[0]["details"]["to"]["linkDays"], 180);
}

/// A players database as txAdmin writes it: Ada, whom Observer already saw, and Grace.
fn players_database(version: u64) -> Value {
    json!({
        "version": version,
        "players": [
            {
                "license": &LICENSE[8..],
                "ids": [LICENSE, format!("discord:{DISCORD}"), "steam:110000112345678"],
                "hwids": [],
                "displayName": "Ada (old)",
                "pureName": "ada",
                "playTime": 600,
                "tsJoined": 1_600_000_000,
                "tsLastConnection": 1_730_000_000,
            },
            {
                "license": "ffffffffffffffffffffffffffffffffffffffff",
                "ids": ["discord:999999999999999999"],
                "hwids": [],
                "displayName": "Grace",
                "pureName": "grace",
                "playTime": 60,
                "tsJoined": 1_730_000_000,
                "tsLastConnection": 1_735_000_000,
                "notes": { "text": "never read", "lastAdmin": "x", "tsLastEdit": 1 },
            },
            { "license": "nope", "ids": [], "hwids": [] },
        ],
        "actions": [{ "type": "ban", "reason": "never read" }],
    })
}

impl Server {
    async fn import_finished(&self, owner: &Session, path: &std::path::Path) -> Value {
        self.import_asked(owner, json!({ "path": path })).await
    }

    async fn import_asked(&self, owner: &Session, request: Value) -> Value {
        let started = self
            .call(
                Method::POST,
                "/api/servers/default/players/import",
                Some(owner),
                Some(request),
            )
            .await;
        assert_eq!(started.status, StatusCode::ACCEPTED, "{}", started.text);
        for _ in 0..200 {
            let status = self
                .call(
                    Method::GET,
                    "/api/servers/default/players/import",
                    Some(owner),
                    None,
                )
                .await
                .json();
            if status["state"] != "writing" {
                return status;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("the import did not finish");
    }
}

#[tokio::test]
async fn txadmins_players_come_in_apart_and_twice_changes_nothing() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let ada = server.seen_player().await;
    let file = server.dir.path().join("playersDB.json");
    std::fs::write(&file, players_database(5).to_string()).unwrap();
    server.reauthenticate_owner(&owner).await;

    let first = server.import_finished(&owner, &file).await;
    let second = server.import_finished(&owner, &file).await;

    assert_eq!(first["state"], "finished");
    assert_eq!(
        (
            &first["read"],
            &first["imported"],
            &first["updated"],
            &first["invalid"]
        ),
        (&json!(3), &json!(1), &json!(1), &json!(1))
    );
    assert_eq!((&second["imported"], &second["updated"]), (&json!(0), &json!(2)));
    let profile = server
        .call(
            Method::GET,
            &format!("/api/servers/default/players/{ada}"),
            Some(&owner),
            None,
        )
        .await
        .json();
    assert_eq!(profile["name"], "Ada");
    assert_eq!(profile["importedMs"], 600 * 60_000);
    assert_eq!(profile["playMs"], 0);
    assert_eq!(profile["firstSeen"], "2020-09-13T12:26:40Z");
    let steam = profile["identifiers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|identifier| identifier["kind"] == "steam")
        .unwrap()
        .clone();
    assert_eq!(steam["imported"], true);
    let discord = profile["identifiers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|identifier| identifier["kind"] == "discord")
        .unwrap()
        .clone();
    assert_eq!(discord["imported"], false);
    let entries = server.audited("players_imported").await;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["details"]["bytes"], first["bytes"]);
    assert!(!entries[0].to_string().contains("playersDB"));
}

#[tokio::test]
async fn a_forgotten_player_stays_forgotten_through_an_import() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let ada = server.seen_player().await;
    let file = server.dir.path().join("playersDB.json");
    std::fs::write(&file, players_database(5).to_string()).unwrap();
    server.reauthenticate_owner(&owner).await;
    let forgotten = server
        .call(
            Method::DELETE,
            &format!("/api/servers/default/players/{ada}"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(forgotten.status, StatusCode::NO_CONTENT);

    let import = server.import_finished(&owner, &file).await;

    assert_eq!(
        (&import["forgotten"], &import["imported"]),
        (&json!(1), &json!(1))
    );
    let found = server
        .call(Method::GET, &search(&LICENSE[8..]), Some(&owner), None)
        .await
        .json();
    assert_eq!(found["players"], json!([]));
}

#[tokio::test]
async fn an_unreadable_players_database_is_refused_whole_and_only_the_owner_imports() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let investigator = server.member(&owner, "lovelace", PLAYER_IDENTIFIERS_VIEW).await;
    let old = server.dir.path().join("old.json");
    std::fs::write(&old, players_database(3).to_string()).unwrap();
    server.reauthenticate_owner(&owner).await;
    let import = |session, path: &std::path::Path| {
        server.call(
            Method::POST,
            "/api/servers/default/players/import",
            Some(session),
            Some(json!({ "path": path })),
        )
    };

    let by_staff = import(&investigator, &old).await;
    let refused = import(&owner, &old).await;
    let missing = import(&owner, &server.dir.path().join("none.json")).await;

    assert_eq!(by_staff.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json()["params"]["problem"], "unsupportedVersion");
    assert_eq!(missing.json()["params"]["problem"], "missing");
    assert_eq!(
        server
            .call(Method::GET, "/api/servers/default/players", Some(&owner), None)
            .await
            .json()["players"],
        json!([])
    );
}

/// txAdmin's players database as its version 8 writes it: actions first, bans of each kind, a
/// warning, and two bans it never writes.
const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../observer-app/src/players/testdata/playersDB.json"
);

#[tokio::test]
async fn txadmins_bans_come_in_after_its_players_once_and_show_their_profiles() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let file = server.dir.path().join("playersDB.json");
    std::fs::copy(SAMPLE, &file).unwrap();
    server.reauthenticate_owner(&owner).await;
    let request = json!({ "path": file, "bans": "everyServer" });

    let first = server.import_asked(&owner, request.clone()).await;
    let second = server.import_asked(&owner, request).await;
    let without = server.import_finished(&owner, &file).await;

    assert_eq!(first["state"], "finished", "{first}");
    assert_eq!(
        first["bans"],
        json!({ "scope": "everyServer", "read": 7, "written": 5, "imported": 5, "known": 0, "invalid": 2 })
    );
    assert_eq!(
        (&second["bans"]["imported"], &second["bans"]["known"]),
        (&json!(0), &json!(5))
    );
    assert_eq!(without["bans"], Value::Null);
    let bans = server
        .call(
            Method::GET,
            "/api/servers/default/bans?filter=all",
            Some(&owner),
            None,
        )
        .await
        .json();
    let all = bans["bans"].as_array().unwrap();
    assert_eq!(all.len(), 5);
    let ban = |code: &str| all.iter().find(|ban| ban["code"] == code).unwrap().clone();
    let kaito = ban("BXQ2-7KAD");
    assert_eq!(
        (
            &kaito["name"],
            &kaito["by"],
            &kaito["state"],
            &kaito["fromTxadmin"]
        ),
        (&json!("Kaito"), &json!("maxime"), &json!("active"), &json!(true))
    );
    assert_eq!(
        (&kaito["identifiers"], &kaito["tokens"], &kaito["server"]),
        (&json!(3), &json!(2), &Value::Null)
    );
    assert_eq!(kaito["createdAt"], "2024-07-03T09:46:40Z");
    assert_eq!(ban("B4M9-PL2E")["endsAt"], "2030-03-17T17:46:40Z");
    assert_eq!(ban("B7C3-1Z9Q")["state"], "ended");
    let revoked = ban("BR8T-W3NE");
    assert_eq!(
        (&revoked["state"], &revoked["lifted"]["by"]),
        (&json!("lifted"), &json!("sarah"))
    );
    let typed = ban("BL5G-Q7YV");
    assert_eq!((&typed["player"], &typed["name"]), (&Value::Null, &Value::Null));
    let profile = kaito["player"].as_i64().unwrap();
    let shown = server
        .call(
            Method::GET,
            &format!("/api/servers/default/players/{profile}"),
            Some(&owner),
            None,
        )
        .await
        .json();
    assert_eq!(shown["name"], "Kaito");
    let profile_bans = server
        .call(
            Method::GET,
            &format!("/api/servers/default/players/{profile}/bans"),
            Some(&owner),
            None,
        )
        .await
        .json();
    let codes: Vec<&str> = profile_bans
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|ban| ban["code"].as_str())
        .collect();
    assert_eq!(codes, ["BXQ2-7KAD"]);
    let searched = server
        .call(
            Method::GET,
            "/api/servers/default/bans?filter=all&search=b7c31z9q",
            Some(&owner),
            None,
        )
        .await
        .json();
    assert_eq!(searched["bans"][0]["code"], "B7C3-1Z9Q");
    let entries = server.audited("bans_imported").await;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1]["details"]["imported"], 5);
    assert_eq!(entries[1]["details"]["holdsOn"], Value::Null);
    assert_eq!(entries[0]["details"]["known"], 5);
}

#[tokio::test]
async fn bans_imported_for_this_server_alone_hold_there_alone() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let file = server.dir.path().join("playersDB.json");
    std::fs::copy(SAMPLE, &file).unwrap();
    server.reauthenticate_owner(&owner).await;

    let import = server
        .import_asked(&owner, json!({ "path": file, "bans": "thisServer" }))
        .await;

    assert_eq!(import["bans"]["scope"], "thisServer");
    let bans = server
        .call(
            Method::GET,
            "/api/servers/default/bans?filter=all",
            Some(&owner),
            None,
        )
        .await
        .json();
    assert!(
        bans["bans"]
            .as_array()
            .unwrap()
            .iter()
            .all(|ban| ban["server"] == "default")
    );
    let entries = server.audited("bans_imported").await;
    assert_eq!(entries[0]["details"]["holdsOn"], "default");
}
