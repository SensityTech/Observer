use std::sync::Arc;

use axum::Extension;
use axum::RequestExt;
use axum::extract::{RawPathParams, Request, State};
use axum::http::{HeaderMap, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use observer_app::{Accounts, Caller, Client};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::permissions::Permissions;

use crate::error::Failure;
use crate::extract::RemoteClient;
use crate::node_link::Relayed;
use crate::proxy::Remote;
use crate::security;
use crate::{AppState, Scope};

/// The second half of a session, which only the panel's origin can read from `localStorage`.
pub const SESSION_KEY_HEADER: &str = "x-observer-session-key";

/// Where the routes of one server begin, relative to `/api`.
pub(crate) const SERVER_ROUTES: &str = "/servers/{server}/";

/// What a route requires before its handler runs. Every route declares one in the route table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    /// Open to anyone. Only the routes of the public allow-list may use it.
    Public,
    /// Any session, even one whose user must change their password or set up two-factor
    /// authentication before anything else.
    Account,
    /// Any session whose user has a password of their own, and two-factor authentication when
    /// the owner asks for it.
    Session,
    Permission(Permissions),
    /// The permission, and a refused read is audited as a refused change would be: the server's
    /// code is read behind it.
    PermissionReadsAudited(Permissions),
    /// The permission, and the password entered within the time the owner chose: ten minutes
    /// unless they changed it.
    Reauthenticated(Permissions),
    /// The permission, and the password entered within the last ten minutes whatever the owner
    /// chose: for what gives or takes a way in that outlives the session, which a session left
    /// open must never be enough for.
    StrictlyReauthenticated(Permissions),
    /// The owner, whatever anyone else holds: launch configuration amounts to running code on the
    /// host, which no permission grants.
    Owner,
    /// The owner, with the password entered within the time they chose. A refusal is audited, a
    /// read's too: a crash's dumps are read behind it.
    ReauthenticatedOwner,
    /// The owner, with the password entered within the last ten minutes whatever they chose, as
    /// [`Gate::StrictlyReauthenticated`].
    StrictlyReauthenticatedOwner,
    /// A websocket ticket in the query, with the cookie of the session it was issued to, from the
    /// panel's own origin. A browser sends no header of its choosing with a websocket request, so
    /// the ticket stands in for the session key.
    Ticket,
    /// A websocket ticket, as [`Gate::Ticket`], and the permission.
    TicketPermission(Permissions),
}

#[derive(Clone)]
pub(crate) struct Guard {
    pub state: AppState,
    pub gate: Gate,
    /// The route as the table declares it, relative to `/api`.
    pub path: &'static str,
    /// The optional feature the route belongs to, refused while it does not run.
    pub feature: Option<Feature>,
}

/// Runs a route's gate, then hands the handler the caller it found.
pub(crate) async fn enforce(
    State(guard): State<Guard>,
    Extension(remote): Extension<Remote>,
    RemoteClient(client): RemoteClient,
    mut request: Request,
    next: Next,
) -> Response {
    if guard.gate == Gate::Public {
        return next.run(request).await;
    }
    let method = request.method().to_string();
    let server = server_of(&guard, &mut request).await;
    // The route rather than the path asked for: a refusal is audited, and the audit log must not
    // take whatever a client puts in a URL. A server it runs is named, which no client chooses.
    let path = format!(
        "/api{}",
        route_of(guard.path, server.as_ref().and_then(Served::known))
    );
    let named = server.as_ref().and_then(Served::known);
    let relayed = request.extensions().get::<Relayed>().cloned();
    let admitted = if let Some(relayed) = relayed {
        admit_relayed(&guard, relayed, &method, &path, named).await
    } else if let Gate::Ticket | Gate::TicketPermission(_) = guard.gate {
        let admitted = admit_ticket(&guard, remote, client, request.uri(), request.headers())
            .await
            .map(|caller| on_server(caller, named));
        match (admitted, guard.gate) {
            (Ok(caller), Gate::TicketPermission(permission)) => guard
                .state
                .accounts
                .authorize(&caller, permission, &method, &path)
                .await
                .map(|()| caller)
                .map_err(Failure::from),
            (admitted, _) => admitted,
        }
    } else {
        admit(&guard, client, request.headers(), &method, &path, named).await
    };
    // After the caller's own gate too, so that only who may use the route learns which servers
    // exist.
    let admitted = admitted.and_then(|caller| match server {
        Some(Served::Unknown) => Err(ErrorCode::ServerNotFound.into()),
        Some(Served::Known(server)) => {
            request.extensions_mut().insert(server);
            Ok(caller)
        }
        None => Ok(caller),
    });
    // After the caller's own gate, so that only who may use the route learns that it is off.
    let admitted = admitted.and_then(|caller| match guard.feature {
        Some(feature) if !guard.state.features.runs(feature) => {
            Err(guard.state.features.refusal(feature).into())
        }
        _ => Ok(caller),
    });
    match admitted {
        Ok(caller) => {
            request.extensions_mut().insert(caller);
            next.run(request).await
        }
        Err(failure) => failure.into_response(),
    }
}

/// The server a route of one server names.
enum Served {
    Known(Arc<Scope>),
    /// One this Observer does not run, or no server at all.
    Unknown,
}

impl Served {
    fn known(&self) -> Option<&str> {
        match self {
            Self::Known(server) => Some(&server.id),
            Self::Unknown => None,
        }
    }
}

/// `None` for a route outside the servers'.
async fn server_of(guard: &Guard, request: &mut Request) -> Option<Served> {
    if !guard.path.starts_with(SERVER_ROUTES) {
        return None;
    }
    let Ok(params) = request.extract_parts::<RawPathParams>().await else {
        return Some(Served::Unknown);
    };
    let server = params
        .iter()
        .find_map(|(key, value)| (key == "server").then_some(value));
    Some(
        server
            .and_then(|server| guard.state.server(server))
            .map_or(Served::Unknown, Served::Known),
    )
}

/// The route a refusal in a handler is audited as, as the gate audits its own.
pub(crate) fn audited(route: &str, server: &str) -> String {
    format!("/api{}", route_of(route, Some(server)))
}

/// The route as the table declares it, with the server it names when Observer runs it.
fn route_of(route: &str, server: Option<&str>) -> String {
    match (route.strip_prefix(SERVER_ROUTES), server) {
        (Some(rest), Some(server)) => format!("/servers/{server}/{rest}"),
        _ => route.to_owned(),
    }
}

/// The caller acting on `server`, with what they hold there; on Observer's own routes, with what
/// they hold everywhere.
fn on_server(caller: Caller, server: Option<&str>) -> Caller {
    match server {
        Some(server) => caller.on(server),
        None => caller,
    }
}

async fn admit(
    guard: &Guard,
    client: Client,
    headers: &HeaderMap,
    method: &str,
    path: &str,
    server: Option<&str>,
) -> Result<Caller, Failure> {
    let accounts = &guard.state.accounts;
    let token = cookie(headers, &guard.state.cookie);
    let key = headers
        .get(SESSION_KEY_HEADER)
        .and_then(|value| value.to_str().ok());
    let (Some(token), Some(key)) = (token, key) else {
        return Err(ErrorCode::Unauthenticated.into());
    };
    let caller = on_server(accounts.authenticate(token, key, client).await?, server);

    if caller.must_change_password && guard.gate != Gate::Account {
        return Err(ErrorCode::PasswordChangeRequired.into());
    }
    if caller.must_set_up_two_factor && guard.gate != Gate::Account {
        return Err(ErrorCode::TwoFactorSetupRequired.into());
    }
    match guard.gate {
        Gate::Permission(permission)
        | Gate::Reauthenticated(permission)
        | Gate::StrictlyReauthenticated(permission) => {
            accounts.authorize(&caller, permission, method, path).await?;
        }
        Gate::PermissionReadsAudited(permission) => {
            accounts
                .authorize_audited(&caller, permission, method, path, true)
                .await?;
        }
        Gate::Owner => accounts.authorize_owner(&caller, method, path, false).await?,
        Gate::ReauthenticatedOwner | Gate::StrictlyReauthenticatedOwner => {
            accounts.authorize_owner(&caller, method, path, true).await?;
        }
        Gate::Public | Gate::Account | Gate::Session | Gate::Ticket | Gate::TicketPermission(_) => {}
    }
    require_reauthentication(accounts, guard.gate, &caller)?;
    Ok(caller)
}

fn require_reauthentication(accounts: &Accounts, gate: Gate, caller: &Caller) -> Result<(), Failure> {
    match gate {
        Gate::Reauthenticated(_) | Gate::ReauthenticatedOwner => accounts.require_reauthentication(caller)?,
        Gate::StrictlyReauthenticated(_) | Gate::StrictlyReauthenticatedOwner => {
            accounts.require_recent_reauthentication(caller)?;
        }
        _ => {}
    }
    Ok(())
}

/// A request a hub relays for one of its users: the gate runs as for this Observer's own users,
/// with what the hub vouches they hold, and the owner's rights only within what this node lets its
/// hub do. Nothing but the routes of one server goes through.
async fn admit_relayed(
    guard: &Guard,
    relayed: Relayed,
    method: &str,
    path: &str,
    server: Option<&str>,
) -> Result<Caller, Failure> {
    if !guard.path.starts_with(SERVER_ROUTES)
        || matches!(guard.gate, Gate::Ticket | Gate::TicketPermission(_))
    {
        return Err(ErrorCode::NotFound.into());
    }
    let accounts = &guard.state.accounts;
    let who = &relayed.who;
    let caller = Caller::relayed(
        who.id,
        &who.name,
        who.owner && relayed.host_code,
        who.permissions,
        server,
        who.reauthenticated.then(|| accounts.now()),
        relayed.client,
    );
    let caller = on_server(caller, server);
    match guard.gate {
        Gate::Owner | Gate::ReauthenticatedOwner | Gate::StrictlyReauthenticatedOwner
            if who.owner && !relayed.host_code =>
        {
            accounts.refuse_capped(&caller, method, path).await?;
        }
        Gate::Permission(permission)
        | Gate::Reauthenticated(permission)
        | Gate::StrictlyReauthenticated(permission) => {
            accounts.authorize(&caller, permission, method, path).await?;
        }
        Gate::PermissionReadsAudited(permission) => {
            accounts
                .authorize_audited(&caller, permission, method, path, true)
                .await?;
        }
        Gate::Owner => accounts.authorize_owner(&caller, method, path, false).await?,
        Gate::ReauthenticatedOwner | Gate::StrictlyReauthenticatedOwner => {
            accounts.authorize_owner(&caller, method, path, true).await?;
        }
        Gate::Public | Gate::Account | Gate::Session | Gate::Ticket | Gate::TicketPermission(_) => {}
    }
    require_reauthentication(accounts, guard.gate, &caller)?;
    Ok(caller)
}

async fn admit_ticket(
    guard: &Guard,
    remote: Remote,
    client: Client,
    uri: &Uri,
    headers: &HeaderMap,
) -> Result<Caller, Failure> {
    security::own_origin(headers, remote)?;
    let ticket = uri
        .query()
        .into_iter()
        .flat_map(|query| query.split('&'))
        .find_map(|pair| pair.strip_prefix("ticket="));
    let (Some(ticket), Some(token)) = (ticket, cookie(headers, &guard.state.cookie)) else {
        return Err(ErrorCode::Unauthenticated.into());
    };
    Ok(guard.state.accounts.redeem_ticket(ticket, token, client).await?)
}

/// The value of the cookie called `name`, among every `Cookie` header.
pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then_some(value)
        })
}

/// The session cookie. It is `HttpOnly` so scripts never see it, and `SameSite=Strict` so other
/// sites never send it. Behind an HTTPS proxy it is also `Secure`, so the browser never sends it
/// over plain HTTP, to FXServer's port on the same host included. Without a `Max-Age`, the browser
/// drops it when it closes.
pub(crate) fn session_cookie(
    name: &str,
    token: &str,
    max_age_seconds: Option<i64>,
    remote: Remote,
) -> String {
    let mut cookie = format!("{name}={token}; Path=/; HttpOnly; SameSite=Strict");
    if remote.https {
        cookie.push_str("; Secure");
    }
    match max_age_seconds {
        Some(seconds) => format!("{cookie}; Max-Age={seconds}"),
        None => cookie,
    }
}

pub(crate) fn expired_cookie(name: &str, remote: Remote) -> String {
    session_cookie(name, "", Some(0), remote)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn the_session_cookie_is_found_among_others_by_its_exact_name() {
        let mut headers = HeaderMap::new();
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; observer_session_ab=1"),
        );
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("observer_session_abcd=2f; lang=en"),
        );

        assert_eq!(cookie(&headers, "observer_session_abcd"), Some("2f"));
        assert_eq!(cookie(&headers, "observer_session_ab"), Some("1"));
        assert_eq!(cookie(&headers, "observer_session_abc"), None);
    }
}
