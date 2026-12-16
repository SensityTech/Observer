//! What the panel sends and receives for setup, sign-in, the user's own account and user
//! management. Requests that carry a password do not derive `Debug`, so it never reaches a log.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::permissions::Permissions;

/// `GET /api/setup`: whether the owner still has to be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SetupStatus {
    pub required: bool,
}

/// `POST /api/setup`. The token comes from the setup link's fragment.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SetupRequest {
    pub token: String,
    pub username: String,
    pub password: String,
    /// See `LoginRequest::remember`.
    #[serde(default)]
    pub remember: bool,
}

/// `POST /api/auth/login`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    /// Keep the session cookie after the browser closes. Without it the cookie lasts as long as the
    /// browser does, so a sign-in on a shared computer ends with it. The session's own lifetimes
    /// are the same either way.
    #[serde(default)]
    pub remember: bool,
    /// The code of the account's authenticator app, or one of its recovery codes, for an account
    /// with two-factor authentication on. Without it, the right password gets `two_factor_required`.
    #[serde(default)]
    #[ts(optional)]
    pub code: Option<String>,
}

/// The answer to a login or a completed setup, next to the session cookie.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoginResponse {
    /// The second half of the session, shown once. The panel keeps it in `localStorage` and sends
    /// it as `X-Observer-Session-Key` on every `/api` request.
    pub session_key: String,
    pub me: Me,
}

/// `GET /api/auth/me`: the signed-in user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts about one account the panel reads apart: no state machine hides in them"
)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Me {
    pub id: i64,
    pub username: String,
    pub is_owner: bool,
    /// What the user holds, implications included: every permission for the owner.
    pub permissions: Permissions,
    /// Until the password is changed, the API refuses everything but `me`, the password change
    /// and logout.
    pub must_change_password: bool,
    /// The account signs in with Discord and has no password: it confirms who it is through
    /// Discord where others enter their password again.
    pub discord: bool,
    /// The account asks for a code from an authenticator app after its password.
    pub two_factor: bool,
    /// The owner asks every account for two-factor authentication and this one has none yet, or
    /// for an account that signs in with Discord, Discord has not said it has: until then, the API
    /// refuses everything but its own pages.
    pub must_set_up_two_factor: bool,
    /// The language the account reads the panel in; `None` until it picks one, when the panel
    /// keeps the browser's choice.
    #[ts(optional = nullable)]
    pub language: Option<Language>,
}

/// A language the panel and the Windows window are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Language {
    En,
    Fr,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::Fr];

    /// Its BCP 47 tag, as the panel and the database name it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.as_str() == name)
    }
}

/// `PUT /api/account/language`.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LanguageRequest {
    pub language: Language,
}

/// `POST /api/auth/reauth`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ReauthRequest {
    pub password: String,
    /// As for `LoginRequest::code`.
    #[serde(default)]
    #[ts(optional)]
    pub code: Option<String>,
}

/// `GET /api/account/two-factor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TwoFactorStatus {
    pub enabled: bool,
    #[ts(as = "Option<String>")]
    pub enabled_at: Option<Timestamp>,
    /// The owner asks every account for it: an account that signs in with Discord, on Discord.
    pub required: bool,
    pub recovery_codes_left: u32,
}

/// `POST /api/account/two-factor/setup`: the password again.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TwoFactorPasswordRequest {
    pub password: String,
}

/// `POST /api/account/two-factor/recovery-codes` and `/disable`: the password again and a code from
/// the app or a recovery code, so that the password alone never stands for the phone.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TwoFactorChangeRequest {
    pub password: String,
    pub code: String,
}

/// The key a new authenticator app takes, shown once: as a QR code and as text. Nothing is on
/// until a first code confirms it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TwoFactorSetup {
    /// The key in base32, as an app asks for it when it is typed.
    pub secret: String,
    /// The `otpauth://` link the QR code holds.
    pub uri: String,
    pub qr: QrCode,
}

/// A QR code as an SVG path over a square of `size` modules, its quiet zone not included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct QrCode {
    pub size: u32,
    pub path: String,
}

/// `POST /api/account/two-factor/confirm`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TwoFactorConfirmRequest {
    pub code: String,
}

/// Recovery codes, shown once: each signs in once in place of the app's code.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecoveryCodes {
    pub codes: Vec<String>,
}

/// `GET` and `PUT /api/settings/two-factor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TwoFactorSettings {
    /// Every account must have two-factor authentication: an account with a password sets it up
    /// here, an account that signs in with Discord turns it on in Discord, which says so at each of
    /// its sign-ins.
    pub required: bool,
}

/// `POST /api/account/password`.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PasswordChangeRequest {
    pub current: String,
    pub next: String,
}

/// One of the signed-in user's sessions, from `GET /api/account/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccountSession {
    pub id: i64,
    #[ts(as = "String")]
    pub created_at: Timestamp,
    #[ts(as = "String")]
    pub last_seen_at: Timestamp,
    /// The earlier of the idle and the absolute expiry.
    #[ts(as = "String")]
    pub expires_at: Timestamp,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// The session making this request.
    pub current: bool,
}

/// An account, as `GET /api/users` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub is_owner: bool,
    /// What the user holds, implications included: every permission for the owner.
    pub permissions: Permissions,
    /// The account's own permissions, without its roles'. What an edit sends back.
    pub own_permissions: Permissions,
    /// The servers its own permissions hold on, `null` for every server.
    pub servers: Option<Vec<String>>,
    /// The roles given by hand, by id.
    pub roles: Vec<i64>,
    /// The roles the account holds through its roles on Discord, by id. Only Discord changes them.
    pub discord_roles: Vec<i64>,
    /// The Discord user an account made by a Discord sign-in belongs to. It has no password.
    pub discord_id: Option<String>,
    pub must_change_password: bool,
    /// The account asks for a code from an authenticator app after its password, or for an account
    /// that signs in with Discord, Discord said at its last sign-in that it asks for one.
    pub two_factor: bool,
    /// Sent back with an edit, which fails with `conflict` if the account changed in between.
    pub version: i64,
    #[ts(as = "String")]
    pub created_at: Timestamp,
    #[ts(as = "Option<String>")]
    pub last_login_at: Option<Timestamp>,
}

/// `POST /api/users`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateUserRequest {
    pub username: String,
    pub permissions: Permissions,
    /// The servers its own permissions hold on; left out or `null` for every server.
    #[serde(default)]
    pub servers: Option<Vec<String>>,
    /// Roles to give by hand, by id.
    #[serde(default)]
    pub roles: Vec<i64>,
}

/// `PATCH /api/users/{id}`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UpdateUserRequest {
    /// The account's own permissions.
    pub permissions: Permissions,
    /// The servers its own permissions hold on; left out or `null` for every server.
    #[serde(default)]
    pub servers: Option<Vec<String>>,
    /// Every role it holds by hand, by id: those left out are taken away.
    pub roles: Vec<i64>,
    pub version: i64,
}

/// A named set of permissions, as `GET /api/roles` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Role {
    pub id: i64,
    pub name: String,
    /// Implications included.
    pub permissions: Permissions,
    /// How many accounts hold it, by hand or through Discord.
    pub holders: i64,
    /// The roles of the community's Discord server that give it, by id.
    pub discord_links: Vec<String>,
    /// The servers it holds on, `null` for every server.
    pub servers: Option<Vec<String>>,
    /// Sent back with an edit, which fails with `conflict` if the role changed in between.
    pub version: i64,
    #[ts(as = "String")]
    pub created_at: Timestamp,
}

/// `POST /api/roles`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CreateRoleRequest {
    pub name: String,
    pub permissions: Permissions,
    /// The servers it holds on; left out or `null` for every server.
    #[serde(default)]
    pub servers: Option<Vec<String>>,
}

/// `PATCH /api/roles/{id}`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UpdateRoleRequest {
    pub name: String,
    pub permissions: Permissions,
    /// The servers it holds on; left out or `null` for every server.
    #[serde(default)]
    pub servers: Option<Vec<String>>,
    pub version: i64,
}

/// A new account and its temporary password, which is shown once and never again.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedUser {
    pub user: User,
    pub temporary_password: String,
}

/// `POST /api/users/{id}/reset-password`: the new temporary password, shown once.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TemporaryPassword {
    pub temporary_password: String,
}

/// How long the password entered again keeps sensitive actions open, as the owner chooses. What
/// gives or takes a way in that outlives a session asks for it after ten minutes whatever the choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReauthWindow {
    #[default]
    TenMinutes,
    OneHour,
    EightHours,
    /// Signing in is enough for as long as the session lives.
    SignIn,
}

impl ReauthWindow {
    pub const ALL: [Self; 4] = [Self::TenMinutes, Self::OneHour, Self::EightHours, Self::SignIn];

    /// `None` when signing in is enough.
    pub const fn duration(self) -> Option<SignedDuration> {
        match self {
            Self::TenMinutes => Some(SignedDuration::from_mins(10)),
            Self::OneHour => Some(SignedDuration::from_hours(1)),
            Self::EightHours => Some(SignedDuration::from_hours(8)),
            Self::SignIn => None,
        }
    }

    /// As the panel and the database name it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TenMinutes => "tenMinutes",
            Self::OneHour => "oneHour",
            Self::EightHours => "eightHours",
            Self::SignIn => "signIn",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|window| window.as_str() == name)
    }
}

/// `GET` and `PUT /api/settings/reauthentication`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ReauthSettings {
    pub window: ReauthWindow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_reads_back_from_the_name_it_is_stored_under() {
        for language in Language::ALL {
            assert_eq!(Language::from_name(language.as_str()), Some(language));
            assert_eq!(
                serde_json::to_value(language).unwrap(),
                serde_json::Value::from(language.as_str())
            );
        }
        assert_eq!(Language::from_name("de"), None);
    }

    #[test]
    fn a_reauthentication_window_reads_back_from_the_name_it_is_stored_under() {
        for window in ReauthWindow::ALL {
            assert_eq!(ReauthWindow::from_name(window.as_str()), Some(window));
            assert_eq!(
                serde_json::to_value(window).unwrap(),
                serde_json::Value::from(window.as_str())
            );
        }
        assert_eq!(ReauthWindow::from_name("forever"), None);
        assert_eq!(
            ReauthWindow::default().duration(),
            Some(SignedDuration::from_mins(10))
        );
    }
}
