//! Discord's API, as far as signing in needs it: the token exchange, who the user is, and through
//! the bot, the server's roles and one member's roles. Nothing else is ever called.

use std::time::Duration;

use observer_domain::backups::Secret;
use observer_domain::discord::DiscordRole;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Method, RequestBuilder, Response, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;

/// Where Discord's API lives, and the page that asks the user's consent.
const API: &str = "https://discord.com/api/v10/";
const AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
/// The `iss` of every redirect from Discord (RFC 9207).
pub(crate) const ISSUER: &str = "https://discord.com";
/// `identify` alone: the bot reads the member's roles, so the user's token is used once and revoked.
const SCOPE: &str = "identify";
const MAX_BODY: usize = 1024 * 1024;
/// The longest a rate limit is waited out before the call is given up.
const MAX_WAIT: Duration = Duration::from_secs(10);

/// Why a call to Discord failed. Its name is the `reason` of `discord_unavailable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Unreachable,
    /// Discord refused the application's id or secret, or the code.
    ClientSecret,
    BotToken,
    /// The bot cannot see the server.
    Guild,
    RateLimited,
    Unexpected,
}

impl Failure {
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::ClientSecret => "clientSecret",
            Self::BotToken => "botToken",
            Self::Guild => "guild",
            Self::RateLimited => "rateLimited",
            Self::Unexpected => "unexpected",
        }
    }
}

/// The Discord user behind a sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct DiscordUser {
    pub id: String,
    pub username: String,
    /// The user has two-factor authentication on for their Discord account. Discord may leave it
    /// out, which proves nothing.
    #[serde(default)]
    pub mfa_enabled: bool,
}

/// The application's credentials for one call.
pub(crate) struct App<'a> {
    pub client_id: &'a str,
    pub client_secret: &'a Secret,
}

#[derive(Debug, Clone)]
pub(crate) struct DiscordApi {
    client: reqwest::Client,
    api: Url,
    authorize: Url,
}

impl DiscordApi {
    pub(crate) fn new() -> Result<Self, reqwest::Error> {
        Self::at(
            Url::parse(API).expect("Discord's API address parses"),
            Url::parse(AUTHORIZE).expect("Discord's consent page parses"),
        )
    }

    /// A client of a fake Discord on this host. Only tests use it.
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn local(port: u16) -> Self {
        let base = format!("http://127.0.0.1:{port}/");
        Self::at(
            Url::parse(&format!("{base}api/")).expect("a local address parses"),
            Url::parse(&format!("{base}oauth2/authorize")).expect("a local address parses"),
        )
        .expect("the HTTP client starts in tests")
    }

    fn at(api: Url, authorize: Url) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent(concat!(
                "DiscordBot (https://github.com/SensityTech/Observer, ",
                env!("CARGO_PKG_VERSION"),
                ")"
            ))
            .build()?;
        Ok(Self {
            client,
            api,
            authorize,
        })
    }

    /// The consent page for `state`, with the PKCE challenge of the flow's verifier.
    pub(crate) fn authorize_url(
        &self,
        client_id: &str,
        redirect_uri: &str,
        state: &str,
        challenge: &str,
    ) -> String {
        let mut url = self.authorize.clone();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", client_id)
            .append_pair("scope", SCOPE)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("state", state)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256");
        url.into()
    }

    /// Trades the redirect's code for the user's access token.
    pub(crate) async fn exchange(
        &self,
        app: &App<'_>,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> Result<Secret, Failure> {
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ]);
        let request = self
            .request(Method::POST, "oauth2/token")
            .basic_auth(app.client_id, Some(app.client_secret.expose()))
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body);
        let answer = self.json(request, Failure::ClientSecret).await?;
        answer
            .get("access_token")
            .and_then(Value::as_str)
            .map(Secret::new)
            .ok_or(Failure::Unexpected)
    }

    /// Revokes the user's token: Observer keeps nothing of it.
    pub(crate) async fn revoke(&self, app: &App<'_>, token: &Secret) {
        let body = form(&[("token", token.expose()), ("token_type_hint", "access_token")]);
        let request = self
            .request(Method::POST, "oauth2/token/revoke")
            .basic_auth(app.client_id, Some(app.client_secret.expose()))
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body);
        if let Err(failure) = self.send(request, Failure::ClientSecret).await {
            tracing::warn!(
                reason = failure.reason(),
                "Discord did not revoke a sign-in's token"
            );
        }
    }

    pub(crate) async fn me(&self, token: &Secret) -> Result<DiscordUser, Failure> {
        let request = self
            .request(Method::GET, "users/@me")
            .header(AUTHORIZATION, sensitive(&format!("Bearer {}", token.expose()))?);
        let answer = self.json(request, Failure::ClientSecret).await?;
        serde_json::from_value(answer).map_err(|_| Failure::Unexpected)
    }

    /// The roles of `user` on the server, or `None` when they are not a member.
    pub(crate) async fn member_roles(
        &self,
        bot_token: &Secret,
        guild: &str,
        user: &str,
    ) -> Result<Option<Vec<String>>, Failure> {
        #[derive(Deserialize)]
        struct Member {
            roles: Vec<String>,
        }
        let path = format!("guilds/{}/members/{}", segment(guild)?, segment(user)?);
        let request = self.bot(Method::GET, &path, bot_token)?;
        match self.json(request, Failure::BotToken).await {
            Ok(answer) => serde_json::from_value::<Member>(answer)
                .map(|member| Some(member.roles))
                .map_err(|_| Failure::Unexpected),
            Err(Failure::Guild) => self.guild_reachable(bot_token, guild).await.map(|()| None),
            Err(failure) => Err(failure),
        }
    }

    /// The server's roles, from the top of its list.
    pub(crate) async fn roles(&self, bot_token: &Secret, guild: &str) -> Result<Vec<DiscordRole>, Failure> {
        #[derive(Deserialize)]
        struct Role {
            id: String,
            name: String,
            #[serde(default)]
            color: u32,
            #[serde(default)]
            position: i64,
            #[serde(default)]
            managed: bool,
        }
        let path = format!("guilds/{}/roles", segment(guild)?);
        let request = self.bot(Method::GET, &path, bot_token)?;
        let answer = self.json(request, Failure::BotToken).await?;
        let roles: Vec<Role> = serde_json::from_value(answer).map_err(|_| Failure::Unexpected)?;
        let mut roles: Vec<DiscordRole> = roles
            .into_iter()
            .map(|role| DiscordRole {
                everyone: role.id == guild,
                id: role.id,
                name: role.name,
                color: role.color,
                position: role.position,
                managed: role.managed,
            })
            .collect();
        roles.sort_by(|a, b| b.position.cmp(&a.position).then_with(|| a.id.cmp(&b.id)));
        Ok(roles)
    }

    /// Tells a member Discord does not know from a server the bot cannot see: both answer 404.
    async fn guild_reachable(&self, bot_token: &Secret, guild: &str) -> Result<(), Failure> {
        let path = format!("guilds/{}/roles", segment(guild)?);
        let request = self.bot(Method::GET, &path, bot_token)?;
        self.json(request, Failure::BotToken).await.map(|_| ())
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = self.api.join(path).expect("API paths are relative");
        self.client.request(method, url)
    }

    fn bot(&self, method: Method, path: &str, bot_token: &Secret) -> Result<RequestBuilder, Failure> {
        Ok(self
            .request(method, path)
            .header(AUTHORIZATION, sensitive(&format!("Bot {}", bot_token.expose()))?))
    }

    async fn json(&self, request: RequestBuilder, refused: Failure) -> Result<Value, Failure> {
        let response = self.send(request, refused).await?;
        let body = read(response).await?;
        serde_json::from_slice(&body).map_err(|_| Failure::Unexpected)
    }

    /// Sends the request, waiting out one rate limit of at most ten seconds.
    async fn send(&self, request: RequestBuilder, refused: Failure) -> Result<Response, Failure> {
        let retry = request.try_clone();
        let response = request.send().await.map_err(|_| Failure::Unreachable)?;
        let response = match (response.status(), retry) {
            (StatusCode::TOO_MANY_REQUESTS, Some(retry)) => {
                let wait = retry_after(&response).ok_or(Failure::RateLimited)?;
                tokio::time::sleep(wait).await;
                retry.send().await.map_err(|_| Failure::Unreachable)?
            }
            (_, _) => response,
        };
        match response.status() {
            status if status.is_success() => Ok(response),
            StatusCode::TOO_MANY_REQUESTS => Err(Failure::RateLimited),
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED => Err(refused),
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => Err(Failure::Guild),
            _ => Err(Failure::Unexpected),
        }
    }
}

/// How long Discord asks to wait, when it is short enough to wait here.
fn retry_after(response: &Response) -> Option<Duration> {
    let seconds: f64 = response.headers().get(RETRY_AFTER)?.to_str().ok()?.parse().ok()?;
    let wait = Duration::try_from_secs_f64(seconds).ok()?;
    (wait <= MAX_WAIT).then_some(wait)
}

/// At most 1 MiB of the body.
async fn read(mut response: Response) -> Result<Vec<u8>, Failure> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Unreachable)? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(Failure::Unexpected);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// A header value marked sensitive, so that no log of the HTTP stack prints it.
fn sensitive(value: &str) -> Result<HeaderValue, Failure> {
    let mut value = HeaderValue::from_str(value).map_err(|_| Failure::Unexpected)?;
    value.set_sensitive(true);
    Ok(value)
}

/// An id as a path segment: digits only, which Discord's snowflakes are.
fn segment(id: &str) -> Result<&str, Failure> {
    if crate::discord::is_snowflake(id) {
        Ok(id)
    } else {
        Err(Failure::Unexpected)
    }
}

/// `application/x-www-form-urlencoded`, which the token endpoints alone accept.
fn form(pairs: &[(&str, &str)]) -> String {
    let mut url = Url::parse("http://form.invalid/").expect("a constant address parses");
    url.query_pairs_mut().extend_pairs(pairs);
    url.query().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_is_url_encoded() {
        assert_eq!(
            form(&[
                ("code", "a b&c"),
                ("redirect_uri", "https://panel.example.com/x?y")
            ]),
            "code=a+b%26c&redirect_uri=https%3A%2F%2Fpanel.example.com%2Fx%3Fy"
        );
    }

    #[test]
    fn the_consent_page_asks_for_identify_with_a_pkce_challenge() {
        let api = DiscordApi::new().unwrap();
        let url = api.authorize_url(
            "11",
            "https://panel.example.com/api/auth/discord/callback",
            "st",
            "ch",
        );
        assert_eq!(
            url,
            "https://discord.com/oauth2/authorize?response_type=code&client_id=11&scope=identify\
             &redirect_uri=https%3A%2F%2Fpanel.example.com%2Fapi%2Fauth%2Fdiscord%2Fcallback&state=st\
             &code_challenge=ch&code_challenge_method=S256"
        );
    }
}
