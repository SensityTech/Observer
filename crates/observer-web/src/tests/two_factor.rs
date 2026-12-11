//! Two-factor authentication from the panel's side: setting it up, signing in and confirming with
//! a code, recovery codes, turning it off, and the owner's requirement.

use axum::http::{Method, StatusCode};
use jiff::SignedDuration;
use observer_app::two_factor_code;
use serde_json::{Value, json};

use super::{OWNER_PASSWORD, Server, Session};

/// The key and the recovery codes of an account that just set two-factor authentication up.
pub(super) struct Enrolled {
    pub(super) secret: String,
    pub(super) recovery: Vec<String>,
}

impl Server {
    /// Sets two-factor authentication up for the account of `session`, as My account does.
    pub(super) async fn enroll(&self, session: &Session, password: &str) -> Enrolled {
        let setup = self
            .call(
                Method::POST,
                "/api/account/two-factor/setup",
                Some(session),
                Some(json!({ "password": password })),
            )
            .await;
        assert_eq!(setup.status, StatusCode::OK, "{}", setup.text);
        let secret = setup.json()["secret"].as_str().unwrap().to_owned();
        assert!(
            setup.json()["uri"]
                .as_str()
                .unwrap()
                .starts_with("otpauth://totp/Observer:")
        );
        assert!(setup.json()["qr"]["path"].as_str().unwrap().starts_with("M0 0h7"));

        let code = two_factor_code(&secret, self.clock.now());
        let confirmed = self
            .call(
                Method::POST,
                "/api/account/two-factor/confirm",
                Some(session),
                Some(json!({ "code": code })),
            )
            .await;
        assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.text);
        let recovery = confirmed.json()["codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|code| code.as_str().unwrap().to_owned())
            .collect();
        // The code that confirmed the key is spent: the next sign-in waits for the next one.
        self.clock.advance(SignedDuration::from_secs(30));
        Enrolled { secret, recovery }
    }

    async fn login_with(&self, username: &str, password: &str, code: &str) -> super::Reply {
        let body = json!({ "username": username, "password": password, "code": code });
        self.call(Method::POST, "/api/auth/login", None, Some(body)).await
    }

    pub(super) async fn actions(&self, session: &Session, action: &str) -> Vec<Value> {
        let page = self
            .call(
                Method::GET,
                &format!("/api/audit?action={action}"),
                Some(session),
                None,
            )
            .await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.text);
        page.json()["entries"].as_array().unwrap().clone()
    }
}

#[tokio::test]
async fn an_account_with_two_factor_signs_in_with_its_code_once_and_never_twice_with_one_code() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;
    let me = server.call(Method::GET, "/api/auth/me", Some(&owner), None).await;
    assert_eq!(me.json()["twoFactor"], true);

    let without = server.login("ada", OWNER_PASSWORD).await;
    assert_eq!(without.status, StatusCode::UNAUTHORIZED, "{}", without.text);
    assert_eq!(without.code(), "two_factor_required");
    let wrong_password = server.login_with("ada", "not the password", "000000").await;
    assert_eq!(wrong_password.code(), "invalid_credentials");
    // A failure has the network wait a second before its next attempt.
    server.clock.advance(SignedDuration::from_secs(2));

    let code = two_factor_code(&enrolled.secret, server.clock.now());
    let signed_in = server.login_with("ada", OWNER_PASSWORD, &code).await;
    assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.text);
    assert_eq!(signed_in.json()["me"]["twoFactor"], true);

    server.clock.advance(SignedDuration::from_secs(2));
    let replayed = server.login_with("ada", OWNER_PASSWORD, &code).await;
    assert_eq!(replayed.status, StatusCode::UNAUTHORIZED, "{}", replayed.text);
    assert_eq!(replayed.code(), "invalid_two_factor_code");

    server.clock.advance(SignedDuration::from_secs(30));
    let next = two_factor_code(&enrolled.secret, server.clock.now());
    let again = server.login_with("ada", OWNER_PASSWORD, &next).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);

    let logins = server.actions(&owner, "login_succeeded").await;
    assert_eq!(logins[0]["details"]["secondFactor"], "app");
}

#[tokio::test]
async fn a_recovery_code_signs_in_once_and_the_codes_left_are_counted() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;
    assert_eq!(enrolled.recovery.len(), 10);

    let code = enrolled.recovery[3].to_uppercase();
    let signed_in = server.login_with("ada", OWNER_PASSWORD, &code).await;
    assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.text);
    let session = signed_in.session();

    server.clock.advance(SignedDuration::from_secs(2));
    let reused = server.login_with("ada", OWNER_PASSWORD, &code).await;
    assert_eq!(reused.code(), "invalid_two_factor_code");
    server.clock.advance(SignedDuration::from_secs(2));

    let status = server
        .call(Method::GET, "/api/account/two-factor", Some(&session), None)
        .await;
    assert_eq!(status.json()["enabled"], true);
    assert_eq!(status.json()["recoveryCodesLeft"], 9);
    let used = server.actions(&session, "recovery_code_used").await;
    assert_eq!(used.len(), 1);
    assert_eq!(used[0]["details"]["left"], 9);

    let renew = json!({ "password": OWNER_PASSWORD, "code": enrolled.recovery[5] });
    let renewed = server
        .call(
            Method::POST,
            "/api/account/two-factor/recovery-codes",
            Some(&session),
            Some(renew),
        )
        .await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.text);
    server.clock.advance(SignedDuration::from_secs(2));
    let old = server
        .login_with("ada", OWNER_PASSWORD, &enrolled.recovery[4])
        .await;
    assert_eq!(old.code(), "invalid_two_factor_code");
    let new = renewed.json()["codes"][0].as_str().unwrap().to_owned();
    server.clock.advance(SignedDuration::from_secs(2));
    assert_eq!(
        server.login_with("ada", OWNER_PASSWORD, &new).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn wrong_codes_lock_the_name_on_that_network_as_wrong_passwords_do() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;

    for _ in 0..5 {
        let wrong = server.login_with("ada", OWNER_PASSWORD, "000000").await;
        assert_eq!(wrong.code(), "invalid_two_factor_code", "{}", wrong.text);
        server.clock.advance(SignedDuration::from_secs(2));
    }
    let code = two_factor_code(&enrolled.secret, server.clock.now());
    let locked = server.login_with("ada", OWNER_PASSWORD, &code).await;
    assert_eq!(locked.code(), "too_many_attempts", "{}", locked.text);
}

#[tokio::test]
async fn confirming_who_one_is_takes_the_code_too() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;

    let reauth = |body: Value| server.call(Method::POST, "/api/auth/reauth", Some(&owner), Some(body));
    let without = reauth(json!({ "password": OWNER_PASSWORD })).await;
    assert_eq!(without.code(), "two_factor_required");
    let wrong = reauth(json!({ "password": OWNER_PASSWORD, "code": "000000" })).await;
    assert_eq!(wrong.code(), "invalid_two_factor_code");
    server.clock.advance(SignedDuration::from_secs(2));

    let code = two_factor_code(&enrolled.secret, server.clock.now());
    let confirmed = reauth(json!({ "password": OWNER_PASSWORD, "code": code })).await;
    assert_eq!(confirmed.status, StatusCode::NO_CONTENT, "{}", confirmed.text);
    let failed = server.actions(&owner, "reauthenticated").await;
    assert!(
        failed.iter().any(|entry| entry["outcome"] == "failure"),
        "{failed:?}"
    );
}

#[tokio::test]
async fn an_open_session_and_the_password_never_stand_for_the_phone() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;
    server.clock.advance(SignedDuration::from_mins(11));

    let renew = |body: Value| {
        server.call(
            Method::POST,
            "/api/account/two-factor/recovery-codes",
            Some(&owner),
            Some(body),
        )
    };
    let wrong = renew(json!({ "password": OWNER_PASSWORD, "code": "000000" })).await;
    assert_eq!(wrong.code(), "invalid_two_factor_code", "{}", wrong.text);
    server.clock.advance(SignedDuration::from_secs(2));
    let without = renew(json!({ "password": OWNER_PASSWORD })).await;
    assert!(without.status.is_client_error(), "{}", without.text);
    let status = server
        .call(Method::GET, "/api/account/two-factor", Some(&owner), None)
        .await;
    assert_eq!(status.json()["recoveryCodesLeft"], 10);

    let change = json!({ "current": OWNER_PASSWORD, "next": "a new passphrase for ada" });
    let changed = server
        .call(Method::POST, "/api/account/password", Some(&owner), Some(change))
        .await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.text);
    let after_the_change = require(&server, &owner, true).await;
    assert_eq!(
        after_the_change.code(),
        "reauth_required",
        "{}",
        after_the_change.text
    );

    let reauth = json!({ "password": "a new passphrase for ada", "code": enrolled.recovery[0] });
    let confirmed = server
        .call(Method::POST, "/api/auth/reauth", Some(&owner), Some(reauth))
        .await;
    assert_eq!(confirmed.status, StatusCode::NO_CONTENT, "{}", confirmed.text);
    assert_eq!(
        require(&server, &owner, true).await.status,
        StatusCode::NO_CONTENT
    );
}

async fn require(server: &Server, owner: &Session, required: bool) -> super::Reply {
    server
        .call(
            Method::PUT,
            "/api/settings/two-factor",
            Some(owner),
            Some(json!({ "required": required })),
        )
        .await
}

#[tokio::test]
async fn turning_it_off_asks_for_the_password_and_the_owner_can_require_it_of_everyone() {
    let server = Server::new().await;
    let owner = server.owner().await;
    let (grace, temporary) = server.user(&owner, "grace", "100").await;
    let change = json!({ "current": temporary, "next": "grace chose this one" });
    server
        .call(Method::POST, "/api/account/password", Some(&grace), Some(change))
        .await;

    let owner_first = require(&server, &owner, true).await;
    assert_eq!(
        owner_first.code(),
        "two_factor_not_enabled",
        "{}",
        owner_first.text
    );
    let enrolled = server.enroll(&owner, OWNER_PASSWORD).await;
    let code = two_factor_code(&enrolled.secret, server.clock.now());
    let reauth = json!({ "password": OWNER_PASSWORD, "code": code });
    server
        .call(Method::POST, "/api/auth/reauth", Some(&owner), Some(reauth))
        .await;
    let required = require(&server, &owner, true).await;
    assert_eq!(required.status, StatusCode::NO_CONTENT, "{}", required.text);

    let me = server.call(Method::GET, "/api/auth/me", Some(&grace), None).await;
    assert_eq!(me.json()["mustSetUpTwoFactor"], true);
    let refused = server
        .call(Method::GET, "/api/account/sessions", Some(&grace), None)
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.code(), "two_factor_setup_required");
    let status = server
        .call(Method::GET, "/api/account/two-factor", Some(&grace), None)
        .await;
    assert_eq!(status.json()["required"], true);

    let graces = server.enroll(&grace, "grace chose this one").await;
    let opened = server
        .call(Method::GET, "/api/account/sessions", Some(&grace), None)
        .await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.text);

    let disable = |password: &str, code: &str| {
        server.call(
            Method::POST,
            "/api/account/two-factor/disable",
            Some(&grace),
            Some(json!({ "password": password, "code": code })),
        )
    };
    assert_eq!(
        disable("grace chose this one", &graces.recovery[0]).await.code(),
        "two_factor_enforced"
    );

    let code = two_factor_code(
        &enrolled.secret,
        server.clock.now() + SignedDuration::from_secs(30),
    );
    server.clock.advance(SignedDuration::from_secs(30));
    let reauth = json!({ "password": OWNER_PASSWORD, "code": code });
    server
        .call(Method::POST, "/api/auth/reauth", Some(&owner), Some(reauth))
        .await;
    assert_eq!(
        require(&server, &owner, false).await.status,
        StatusCode::NO_CONTENT
    );
    let wrong = disable("not the password", &graces.recovery[0]).await;
    assert_eq!(wrong.code(), "wrong_password");
    server.clock.advance(SignedDuration::from_secs(2));
    let without_the_phone = disable("grace chose this one", "000000").await;
    assert_eq!(without_the_phone.code(), "invalid_two_factor_code");
    server.clock.advance(SignedDuration::from_secs(2));
    let off = disable("grace chose this one", &graces.recovery[0]).await;
    assert_eq!(off.status, StatusCode::NO_CONTENT, "{}", off.text);
    let signed_in = server.login("grace", "grace chose this one").await;
    assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.text);

    let changed = server.actions(&owner, "two_factor_requirement_changed").await;
    assert_eq!(changed.len(), 2);
    let disabled = server.actions(&owner, "two_factor_disabled").await;
    assert_eq!(disabled.len(), 3, "{disabled:?}");
    assert!(
        !disabled
            .iter()
            .any(|entry| entry.to_string().contains(&enrolled.secret)),
        "{disabled:?}"
    );
}

#[tokio::test]
async fn the_key_is_never_shown_again_once_it_is_on() {
    let server = Server::new().await;
    let owner = server.owner().await;
    server.enroll(&owner, OWNER_PASSWORD).await;

    let again = server
        .call(
            Method::POST,
            "/api/account/two-factor/setup",
            Some(&owner),
            Some(json!({ "password": OWNER_PASSWORD })),
        )
        .await;
    assert_eq!(again.code(), "two_factor_already_enabled", "{}", again.text);
    let status = server
        .call(Method::GET, "/api/account/two-factor", Some(&owner), None)
        .await;
    assert!(status.json().get("secret").is_none());
}
