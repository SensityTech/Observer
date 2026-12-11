use jiff::SignedDuration;
use observer_domain::accounts::TwoFactorSettings;
use observer_domain::audit::AuditAction;
use observer_domain::backups::Secret;
use observer_domain::discord::DiscordSettingsRequest;
use observer_domain::error::ErrorCode;
use observer_domain::permissions::Permissions as P;
use serde_json::json;

use super::fake::{BOT_TOKEN, CLIENT_ID, CLIENT_SECRET, FakeDiscord, FakeUser, GUILD};
use super::*;
use crate::tests::{Browser, Lab, OWNER_PASSWORD, code, home, office};

const PANEL: &str = "https://panel.example.com";
const MODERATOR: &str = "300";
const ADMIN: &str = "400";

struct Bench {
    lab: Lab,
    fake: FakeDiscord,
    discord: Discord,
    owner: Browser,
}

impl Bench {
    /// An Observer whose owner set up the fake Discord, with a role `Moderators` linked to the
    /// server's moderator role.
    async fn new() -> Self {
        let lab = Lab::new().await;
        let fake = FakeDiscord::start().await;
        fake.set_roles(&[(MODERATOR, "Moderator"), (ADMIN, "Admin")]);
        let discord = Discord::local(
            lab.db.clone(),
            lab.clock.clone(),
            lab.accounts.clone(),
            &["panel.example.com".to_owned()],
            fake.port,
        );
        let owner = lab.owner().await;
        let bench = Self {
            lab,
            fake,
            discord,
            owner,
        };
        let admin = bench.owner_caller().await;
        bench.discord.save_settings(&admin, settings(None)).await.unwrap();
        let role = bench
            .lab
            .accounts
            .create_role(&admin, "Moderators", P::PLAYERS_KICK, None)
            .await
            .unwrap();
        bench
            .discord
            .set_links(&admin, role.id, &[MODERATOR.to_owned()], role.version)
            .await
            .unwrap();
        bench
    }

    async fn owner_caller(&self) -> Caller {
        self.lab.caller(&self.owner).await
    }

    /// A browser going through the whole sign-in as `user`: the location the callback sends it
    /// to, and its binding cookie.
    async fn through_discord(&self, user: &FakeUser) -> (String, String) {
        let started = self.discord.start_login(PANEL, &home()).await.unwrap();
        let back = self.fake.consent(&started.redirect.url, user);
        let location = self
            .discord
            .callback(callback(&back), Some(&started.browser), &home())
            .await;
        (location, started.browser)
    }

    async fn sign_in(&self, user: &FakeUser) -> Browser {
        let (location, browser) = self.through_discord(user).await;
        let grant = location
            .strip_prefix(&format!("{PANEL}/login#discord="))
            .unwrap_or_else(|| panic!("{location}"));
        let signed_in = self.discord.finish(grant, Some(&browser), &home()).await.unwrap();
        Browser {
            signed_in,
            client: home(),
        }
    }
}

fn settings(version: Option<i64>) -> DiscordSettingsRequest {
    DiscordSettingsRequest {
        client_id: CLIENT_ID.to_owned(),
        guild_id: GUILD.to_owned(),
        panel_address: format!("{PANEL}/"),
        client_secret: Some(Secret::new(CLIENT_SECRET)),
        bot_token: Some(Secret::new(BOT_TOKEN)),
        version,
    }
}

/// What the browser's request to the callback carries.
fn callback(location: &str) -> Callback {
    let url = Url::parse(location).unwrap();
    let get = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    Callback {
        code: get("code"),
        state: get("state"),
        iss: get("iss"),
        error: get("error"),
    }
}

fn ada() -> FakeUser {
    FakeUser::new("500000000000000001", "ada.lovelace")
}

#[test]
fn the_pkce_challenge_is_rfc_7636s() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn the_panel_address_is_an_origin_the_panel_answers_to() {
    let hosts = ["panel.example.com".to_owned()];
    for (text, expected) in [
        ("https://panel.example.com", Some("https://panel.example.com")),
        (
            "https://PANEL.example.com:8443/",
            Some("https://panel.example.com:8443"),
        ),
        ("http://localhost:40125", Some("http://localhost:40125")),
        ("http://127.0.0.1:40125", Some("http://127.0.0.1:40125")),
        ("https://203.0.113.7", Some("https://203.0.113.7")),
        ("http://panel.example.com", None),
        ("http://203.0.113.7", None),
        ("https://elsewhere.example.com", None),
        ("https://panel.example.com/panel", None),
        ("https://panel.example.com/?x=1", None),
        ("https://ada@panel.example.com", None),
        ("panel.example.com", None),
    ] {
        let found = panel_address(text, &hosts).ok();
        assert_eq!(found.as_deref(), expected, "{text}");
    }
}

#[test]
fn a_confirmation_only_comes_back_to_a_page_of_the_panel() {
    for valid in ["/", "/settings", "/players?search=ada"] {
        check_return(valid).unwrap();
    }
    for invalid in [
        "",
        "settings",
        "//evil.example.com",
        "/\\evil",
        "https://evil.example.com",
        "/a#b",
        "/a b",
    ] {
        assert!(check_return(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn a_discord_name_becomes_the_account_name_when_it_fits() {
    let names = |user: FakeUser| {
        usernames(&DiscordUser {
            id: user.id,
            username: user.username,
            mfa_enabled: false,
        })
        .take(2)
        .collect::<Vec<_>>()
    };
    assert_eq!(names(ada()), ["ada.lovelace", "ada.lovelace-2"]);
    assert_eq!(
        names(FakeUser::new("500000000000123456", "jo")),
        ["discord-123456", "discord-123456-2"]
    );
}

#[tokio::test]
async fn a_member_with_a_linked_role_signs_in_and_holds_its_permissions() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));

    let browser = bench.sign_in(&ada()).await;
    let caller = bench.lab.caller(&browser).await;

    assert!(caller.discord);
    assert_eq!(caller.username, "ada.lovelace");
    assert!(caller.permissions.contains(P::PLAYERS_KICK));
    assert_eq!(bench.fake.revoked().len(), 1);
    let created = &bench.lab.entries(AuditAction::UserCreated).await[0];
    assert_eq!(created.details["discordId"], json!(ada().id));
    let login = &bench.lab.entries(AuditAction::LoginSucceeded).await[0];
    assert_eq!(login.details["method"], json!("discord"));

    let again = bench.sign_in(&ada()).await;
    assert_eq!(bench.lab.caller(&again).await.user_id, caller.user_id);
    assert_eq!(bench.lab.entries(AuditAction::UserCreated).await.len(), 1);
}

#[tokio::test]
async fn a_member_without_a_linked_role_is_turned_away_and_no_account_is_made() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[ADMIN]));
    let grace = FakeUser::new("500000000000000002", "grace");

    let (refused, _) = bench.through_discord(&ada()).await;
    let (stranger, _) = bench.through_discord(&grace).await;

    assert_eq!(refused, format!("{PANEL}/login#discord-error=discord_no_role"));
    assert_eq!(stranger, format!("{PANEL}/login#discord-error=discord_no_role"));
    assert_eq!(bench.lab.accounts.users().await.unwrap().len(), 1);
    let entries = bench.lab.entries(AuditAction::DiscordLoginRefused).await;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].target.as_deref(), Some("ada.lovelace"));
}

#[tokio::test]
async fn a_flow_works_once_and_only_in_the_browser_that_started_it() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let started = bench.discord.start_login(PANEL, &home()).await.unwrap();
    let back = callback(&bench.fake.consent(&started.redirect.url, &ada()));

    let stranger = bench
        .discord
        .callback(back.clone(), Some(&"ab".repeat(32)), &home())
        .await;
    assert_eq!(
        stranger,
        format!("{PANEL}/login#discord-error=discord_flow_expired")
    );
    let replayed = bench
        .discord
        .callback(back, Some(&started.browser), &home())
        .await;
    assert_eq!(
        replayed,
        format!("{PANEL}/login#discord-error=discord_flow_expired")
    );

    let (location, browser) = bench.through_discord(&ada()).await;
    let grant = location.rsplit('=').next().unwrap();
    let elsewhere = bench.discord.finish(grant, Some(&"cd".repeat(32)), &home()).await;
    assert_eq!(code(elsewhere), ErrorCode::DiscordFlowExpired);
    let used = bench.discord.finish(grant, Some(&browser), &home()).await;
    assert_eq!(code(used), ErrorCode::DiscordFlowExpired);

    let (location, browser) = bench.through_discord(&ada()).await;
    let grant = location.rsplit('=').next().unwrap();
    bench.lab.clock.advance(SignedDuration::from_mins(3));
    let late = bench.discord.finish(grant, Some(&browser), &home()).await;
    assert_eq!(code(late), ErrorCode::DiscordFlowExpired);

    let wrong = bench.discord.start_login("https://203.0.113.7", &home()).await;
    assert_eq!(code(wrong), ErrorCode::DiscordWrongAddress);
}

#[tokio::test]
async fn a_cancelled_consent_or_a_mixed_up_issuer_goes_no_further() {
    let bench = Bench::new().await;
    let started = bench.discord.start_login(PANEL, &home()).await.unwrap();
    let mut back = callback(&bench.fake.consent(&started.redirect.url, &ada()));
    back.code = None;
    back.error = Some("access_denied".to_owned());
    let cancelled = bench
        .discord
        .callback(back, Some(&started.browser), &home())
        .await;
    assert_eq!(
        cancelled,
        format!("{PANEL}/login#discord-error=discord_cancelled")
    );

    let started = bench.discord.start_login(PANEL, &home()).await.unwrap();
    let mut back = callback(&bench.fake.consent(&started.redirect.url, &ada()));
    back.iss = Some("https://evil.example.com".to_owned());
    let mixed_up = bench
        .discord
        .callback(back, Some(&started.browser), &home())
        .await;
    assert_eq!(
        mixed_up,
        format!("{PANEL}/login#discord-error=discord_flow_expired")
    );
}

#[tokio::test]
async fn a_role_taken_away_on_discord_signs_the_account_out_at_the_next_read() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let browser = bench.sign_in(&ada()).await;

    bench.discord.sync().await.unwrap();
    assert!(bench.lab.authenticate(&browser).await.is_ok());

    bench.fake.set_member(&ada(), Some(&[]));
    bench.discord.sync().await.unwrap();

    assert_eq!(
        bench.lab.authenticate(&browser).await.err(),
        Some(ErrorCode::Unauthenticated)
    );
    let synced = &bench.lab.entries(AuditAction::DiscordRolesSynced).await[0];
    assert_eq!(synced.target.as_deref(), Some("ada.lovelace"));
    assert_eq!(synced.details["sessionsEnded"], json!(1));
    let (location, _) = bench.through_discord(&ada()).await;
    assert_eq!(location, format!("{PANEL}/login#discord-error=discord_no_role"));
}

#[tokio::test]
async fn discord_falling_over_leaves_the_accounts_as_they_are_and_says_so() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let browser = bench.sign_in(&ada()).await;

    bench.fake.set_down(true);
    bench.discord.sync().await.unwrap();

    assert!(bench.lab.authenticate(&browser).await.is_ok());
    let settings = bench.discord.settings().await.unwrap().unwrap();
    assert_eq!(settings.last_sync.unwrap().failure.as_deref(), Some("unexpected"));
    let owner = bench.lab.sign_in("ada", OWNER_PASSWORD, &office()).await;
    assert!(owner.is_ok(), "the owner keeps their password");

    bench.fake.set_down(false);
    bench.fake.rate_limit(1);
    bench.discord.sync().await.unwrap();
    let settings = bench.discord.settings().await.unwrap().unwrap();
    assert_eq!(settings.last_sync.unwrap().failure, None);
}

#[tokio::test]
async fn a_discord_account_has_no_password_and_confirms_through_discord() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let browser = bench.sign_in(&ada()).await;
    let caller = bench.lab.caller(&browser).await;

    let by_password = bench
        .lab
        .accounts
        .reauthenticate(&caller, String::new(), None)
        .await;
    assert_eq!(code(by_password), ErrorCode::DiscordAccount);
    let login = bench.lab.sign_in("ada.lovelace", "", &office()).await;
    assert_eq!(login.err(), Some(ErrorCode::InvalidCredentials));

    bench.lab.clock.advance(SignedDuration::from_mins(11));
    assert!(
        bench
            .lab
            .accounts
            .require_reauthentication(&bench.lab.caller(&browser).await)
            .is_err()
    );
    let started = bench.discord.start_reauth(&caller, "/settings").await.unwrap();
    let back = bench.fake.consent(&started.redirect.url, &ada());
    let location = bench
        .discord
        .callback(callback(&back), Some(&started.browser), &home())
        .await;

    assert_eq!(location, format!("{PANEL}/settings"));
    bench
        .lab
        .accounts
        .require_reauthentication(&bench.lab.caller(&browser).await)
        .unwrap();

    let grace = FakeUser::new("500000000000000002", "grace");
    bench.fake.set_member(&grace, Some(&[MODERATOR]));
    let started = bench.discord.start_reauth(&caller, "/settings").await.unwrap();
    let back = bench.fake.consent(&started.redirect.url, &grace);
    let location = bench
        .discord
        .callback(callback(&back), Some(&started.browser), &home())
        .await;
    assert_eq!(
        location,
        format!("{PANEL}/settings#discord-error=discord_other_account")
    );

    let owner = bench.owner_caller().await;
    let reset = bench.lab.accounts.reset_password(&owner, caller.user_id).await;
    assert_eq!(code(reset), ErrorCode::DiscordAccount);
}

#[tokio::test]
async fn the_settings_are_checked_with_discord_and_turning_them_off_signs_discord_accounts_out() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let browser = bench.sign_in(&ada()).await;
    let owner = bench.owner_caller().await;
    let version = bench.discord.settings().await.unwrap().unwrap().version;

    let wrong_token = DiscordSettingsRequest {
        bot_token: Some(Secret::new("not-the-bots-token")),
        ..settings(Some(version))
    };
    let refused = bench.discord.save_settings(&owner, wrong_token).await;
    assert_eq!(code(refused), ErrorCode::DiscordUnavailable);
    let kept = DiscordSettingsRequest {
        client_secret: None,
        bot_token: None,
        ..settings(Some(version))
    };
    let saved = bench.discord.save_settings(&owner, kept).await.unwrap();
    assert_eq!(saved.redirect_uri, format!("{PANEL}/api/auth/discord/callback"));
    let stale = bench.discord.save_settings(&owner, settings(Some(version))).await;
    assert_eq!(code(stale), ErrorCode::Conflict);
    let changed = &bench.lab.entries(AuditAction::DiscordSettingsChanged).await[0];
    assert_eq!(changed.details["clientSecretChanged"], json!(false));
    assert!(!changed.details.to_string().contains(CLIENT_SECRET));

    bench.discord.remove_settings(&owner).await.unwrap();

    assert_eq!(
        bench.lab.authenticate(&browser).await.err(),
        Some(ErrorCode::Unauthenticated)
    );
    assert!(!bench.discord.sign_in().await.unwrap().enabled);
    let removed = &bench.lab.entries(AuditAction::DiscordSettingsRemoved).await[0];
    assert_eq!(removed.details["signedOut"], json!(["ada.lovelace"]));
}

#[tokio::test]
async fn the_first_save_needs_both_secrets_and_the_bot_must_see_the_server() {
    let lab = Lab::new().await;
    let fake = FakeDiscord::start().await;
    let discord = Discord::local(
        lab.db.clone(),
        lab.clock.clone(),
        lab.accounts.clone(),
        &[],
        fake.port,
    );
    let owner = lab.owner().await;
    let owner = lab.caller(&owner).await;

    let without = DiscordSettingsRequest {
        bot_token: None,
        panel_address: "http://localhost:40125".to_owned(),
        ..settings(None)
    };
    let missing = discord.save_settings(&owner, without).await;
    let other_guild = DiscordSettingsRequest {
        guild_id: "999".to_owned(),
        panel_address: "http://localhost:40125".to_owned(),
        ..settings(None)
    };
    let unseen = discord.save_settings(&owner, other_guild).await;

    match missing {
        Err(Error::Refused(refusal)) => assert_eq!(refusal.params["field"], json!("botToken")),
        other => panic!("{:?}", other.map(|_| ())),
    }
    match unseen {
        Err(Error::Refused(refusal)) => assert_eq!(refusal.params["reason"], json!("guild")),
        other => panic!("{:?}", other.map(|_| ())),
    }
    assert_eq!(
        code(discord.start_login(PANEL, &home()).await),
        ErrorCode::DiscordNotConfigured
    );
}

impl Bench {
    /// The owner turns their own two-factor authentication on, then asks it of every account.
    async fn require_two_factor(&self) {
        let owner = self.owner_caller().await;
        let accounts = &self.lab.accounts;
        let setup = accounts
            .start_two_factor(&owner, OWNER_PASSWORD.to_owned())
            .await
            .unwrap();
        let first = crate::two_factor::code_at(&setup.secret, self.lab.clock.now());
        accounts.confirm_two_factor(&owner, &first).await.unwrap();
        accounts
            .set_two_factor_settings(&owner, TwoFactorSettings { required: true })
            .await
            .unwrap();
    }

    async fn user(&self, username: &str) -> observer_domain::accounts::User {
        let users = self.lab.accounts.users().await.unwrap();
        users.into_iter().find(|user| user.username == username).unwrap()
    }

    /// Where a confirmation through Discord as `user` sends the browser back to.
    async fn confirm_as(&self, caller: &Caller, user: &FakeUser) -> String {
        let started = self.discord.start_reauth(caller, "/settings").await.unwrap();
        let back = self.fake.consent(&started.redirect.url, user);
        self.discord
            .callback(callback(&back), Some(&started.browser), &home())
            .await
    }
}

#[tokio::test]
async fn while_the_owner_asks_for_two_factor_a_discord_user_without_it_on_discord_is_turned_away() {
    let bench = Bench::new().await;
    bench.require_two_factor().await;
    let grace = FakeUser::new("500000000000000002", "grace").with_two_factor(true);
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    bench.fake.set_member(&grace, Some(&[MODERATOR]));

    let (refused, _) = bench.through_discord(&ada()).await;
    let (said_no, _) = bench.through_discord(&ada().with_two_factor(false)).await;
    let graces = bench.sign_in(&grace).await;

    assert_eq!(
        refused,
        format!("{PANEL}/login#discord-error=discord_two_factor_required")
    );
    assert_eq!(said_no, refused);
    let entries = bench.lab.entries(AuditAction::DiscordLoginRefused).await;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].target.as_deref(), Some("ada.lovelace"));
    assert_eq!(entries[0].details["reason"], json!("discord_two_factor_required"));
    let caller = bench.lab.caller(&graces).await;
    assert!(!caller.must_set_up_two_factor);
    assert!(bench.user("grace").await.two_factor);
    assert!(!bench.lab.accounts.me(&caller).await.unwrap().two_factor);
    assert_eq!(
        bench.lab.accounts.users().await.unwrap().len(),
        2,
        "no account for ada"
    );

    let adas = bench.sign_in(&ada().with_two_factor(true)).await;
    assert!(!bench.lab.caller(&adas).await.must_set_up_two_factor);
}

#[tokio::test]
async fn a_discord_account_signed_in_without_it_keeps_its_own_pages_alone_once_the_owner_asks_for_it() {
    let bench = Bench::new().await;
    let grace = FakeUser::new("500000000000000002", "grace").with_two_factor(true);
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    bench.fake.set_member(&grace, Some(&[MODERATOR]));
    let adas = bench.sign_in(&ada()).await;
    let graces = bench.sign_in(&grace).await;
    let watching = bench.lab.caller(&adas).await;
    assert!(!watching.must_set_up_two_factor);
    assert!(!bench.user("ada.lovelace").await.two_factor);
    let mut changes = bench.lab.accounts.session_changes();
    changes.mark_unchanged();

    bench.require_two_factor().await;

    assert!(changes.has_changed().unwrap());
    assert!(bench.lab.accounts.recheck(&watching).await.unwrap().is_none());
    assert!(bench.lab.caller(&adas).await.must_set_up_two_factor);
    let graces = bench.lab.caller(&graces).await;
    assert!(bench.lab.accounts.recheck(&graces).await.unwrap().is_some());

    bench.sign_in(&ada().with_two_factor(true)).await;
    assert!(bench.lab.accounts.recheck(&watching).await.unwrap().is_some());
}

#[tokio::test]
async fn a_grant_given_before_the_owner_asked_for_two_factor_opens_no_session_without_it() {
    let bench = Bench::new().await;
    bench.fake.set_member(&ada(), Some(&[MODERATOR]));
    let (location, browser) = bench.through_discord(&ada()).await;
    let grant = location
        .strip_prefix(&format!("{PANEL}/login#discord="))
        .unwrap_or_else(|| panic!("{location}"))
        .to_owned();

    bench.require_two_factor().await;

    let finished = bench.discord.finish(&grant, Some(&browser), &home()).await;
    assert_eq!(code(finished), ErrorCode::DiscordTwoFactorRequired);
}

#[tokio::test]
async fn confirming_through_discord_finds_out_that_two_factor_was_turned_off_on_discord() {
    let bench = Bench::new().await;
    bench.require_two_factor().await;
    let ada_with_it = ada().with_two_factor(true);
    bench.fake.set_member(&ada_with_it, Some(&[MODERATOR]));
    let browser = bench.sign_in(&ada_with_it).await;
    let caller = bench.lab.caller(&browser).await;
    bench.lab.clock.advance(SignedDuration::from_mins(11));
    let mut changes = bench.lab.accounts.session_changes();
    changes.mark_unchanged();

    let location = bench.confirm_as(&caller, &ada().with_two_factor(false)).await;

    assert_eq!(
        location,
        format!("{PANEL}/settings#discord-error=discord_two_factor_required")
    );
    assert!(changes.has_changed().unwrap());
    let now = bench.lab.caller(&browser).await;
    assert!(now.must_set_up_two_factor);
    assert!(now.reauthenticated_at < Some(bench.lab.clock.now() - SignedDuration::from_mins(10)));
    assert!(bench.lab.accounts.recheck(&caller).await.unwrap().is_none());
}
