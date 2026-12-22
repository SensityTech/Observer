//! Bans: what the staff decides, kept in the state database, and what the bridge enforces. The
//! admission asks them about each player the bridge holds at `playerConnecting`; their own task
//! checks every player once they joined, and keeps who is connected, so that a ban made while its
//! player plays drops them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use observer_domain::accounts::Language;
use observer_domain::audit::AuditAction;
use observer_domain::bans::{
    self as rules, Ban, BanEditRequest, BanEnd, BanFilter, BanPage, BanRequest, BanScope, BanSearch,
    BanTemplate, BansSettings, LiftRequest, MAX_BAN_TEMPLATES, MAX_BANNED_IDENTIFIERS, MAX_LIFT_REASON_CHARS,
    MAX_MESSAGE_CHARS, MAX_REASON_CHARS, MAX_TOKEN_MATCHES, RefusalValues,
};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::Permissions;
use observer_domain::players::{Identifiers, Search, SearchRefusal, clean_name};
use observer_domain::schedule::ScheduleStatus;
use observer_fxserver::bridge::{BanEvent, BridgeAction, TxAdminAction, TxAdminBan, TxAdminRevocation};
use observer_fxserver::players::{PlayerReport, PlayerReportKind, Shown};
use observer_fxserver::supervisor::Supervisor;
use observer_store::bans::{self as stored, BanMatch, BanQuery, Candidate, Lifted, NewBan, NewEdit};
use observer_store::{Connection, Database, StoreError, Transaction, launch};
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::audit::Record;
use crate::players::import::BanRecord;
use crate::secrets::random;
use crate::{Caller, Clock, Error, Supervision};

const PAGE: u32 = 50;

pub struct BansSetup {
    pub db: Database,
    pub clock: Clock,
    pub supervision: Supervision,
    /// The schedule's status, whose time zone the refusal message writes dates in.
    pub schedule: watch::Receiver<ScheduleStatus>,
}

/// The bans service. Clones share it.
#[derive(Clone)]
pub struct Bans {
    inner: Arc<Inner>,
}

struct Inner {
    server: Arc<str>,
    db: Database,
    clock: Clock,
    supervisor: Supervisor,
    schedule: watch::Receiver<ScheduleStatus>,
    connected: Mutex<Connected>,
}

/// The players of the run under way, as the bridge reported them.
#[derive(Default)]
struct Connected {
    generation: u32,
    players: HashMap<u32, Seen>,
}

/// What a player showed, in the form bans hold it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    held: Vec<(String, String)>,
    pub(crate) name: Option<String>,
    pub(crate) license: Option<String>,
}

impl Seen {
    pub(crate) fn of(shown: &Shown) -> Self {
        let identifiers = Identifiers::parse(
            shown.identifiers.iter().map(String::as_str),
            shown.tokens.iter().map(String::as_str),
        );
        Self {
            held: held(&identifiers),
            name: shown.name.as_deref().and_then(clean_name),
            license: identifiers.license,
        }
    }
}

/// A player of the run under way, as the bridge reported them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConnectedPlayer {
    pub net_id: u32,
    pub name: Option<String>,
    pub license: Option<String>,
}

/// The identifiers as a ban stores them: the licence without its prefix, the others as the
/// players keep them.
fn held(identifiers: &Identifiers) -> Vec<(String, String)> {
    let license = identifiers
        .license
        .as_deref()
        .and_then(|license| license.strip_prefix("license:"));
    license
        .map(|hex| (stored::LICENSE.to_owned(), hex.to_owned()))
        .into_iter()
        .chain(
            identifiers
                .others
                .iter()
                .map(|other| (other.kind.as_str().to_owned(), other.value.clone())),
        )
        .collect()
}

/// The bans' task; [`BansTask::close`] ends it.
pub struct BansTask {
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl BansTask {
    pub async fn close(self) {
        self.stop.cancel();
        if let Err(error) = self.task.await {
            warn!(%error, "the bans' task failed");
        }
    }
}

impl Bans {
    /// The id of the server it works for.
    pub(crate) fn server(&self) -> Arc<str> {
        Arc::clone(&self.inner.server)
    }

    /// Opens the service and starts its task, before FXServer boots so that no player gets past
    /// it.
    pub fn start(setup: BansSetup) -> (Self, BansTask) {
        let supervisor = setup.supervision.supervisor().clone();
        let reports = supervisor.player_reports();
        let bans = Self {
            inner: Arc::new(Inner {
                server: setup.supervision.server_id(),
                db: setup.db,
                clock: setup.clock,
                supervisor,
                schedule: setup.schedule,
                connected: Mutex::new(Connected::default()),
            }),
        };
        let stop = CancellationToken::new();
        let task = tokio::spawn(bans.clone().run(stop.clone(), reports));
        (bans, BansTask { stop, task })
    }

    async fn run(self, stop: CancellationToken, mut reports: broadcast::Receiver<PlayerReport>) {
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                report = reports.recv() => match report {
                    Ok(report) => self.on_report(report).await,
                    Err(RecvError::Lagged(missed)) => {
                        warn!(missed, "the bans fell behind the bridge's reports; joined players are checked again");
                    }
                    Err(RecvError::Closed) => return,
                },
            }
        }
    }

    async fn on_report(&self, report: PlayerReport) {
        {
            let mut connected = self.connected();
            if connected.generation != report.generation {
                connected.generation = report.generation;
                connected.players.clear();
            }
        }
        match report.kind {
            PlayerReportKind::Join(joined) => self.joined(joined.net_id, &joined.shown).await,
            PlayerReportKind::Roster(page) => {
                for (net_id, shown) in &page.players {
                    self.joined(*net_id, shown).await;
                }
            }
            PlayerReportKind::Drop(dropped) => {
                self.connected().players.remove(&dropped.net_id);
            }
            // The admission answers a connecting player, after asking the bans.
            PlayerReportKind::Connecting(_)
            | PlayerReportKind::Labels(_)
            | PlayerReportKind::Positions(_) => {}
        }
    }

    /// A player who got in, checked again: the verdict may not have come in time, or a ban was
    /// made since.
    async fn joined(&self, net_id: u32, shown: &Shown) {
        let seen = Seen::of(shown);
        self.connected().players.insert(net_id, seen.clone());
        self.check(net_id, &seen).await;
    }

    /// Checks every player connected here again, once bans came in by an import, and drops those
    /// they refuse. A stopped server has no one to check: its list is the last run's.
    pub(crate) async fn recheck(&self) {
        for (net_id, seen) in self.live().unwrap_or_default() {
            self.check(net_id, &seen).await;
        }
    }

    async fn check(&self, net_id: u32, seen: &Seen) {
        if let Some((message, event)) = self.refusal(seen, Some(net_id)).await {
            self.act(BridgeAction::Drop {
                player: net_id,
                license: seen.license.clone(),
                message,
                event,
            })
            .await;
        }
    }

    /// The message and the event for a player a ban refuses, counted on the ban; `None` when no
    /// ban does, or when the database cannot tell, so that a failing disk never locks everyone out.
    pub(crate) async fn refusal(&self, seen: &Seen, player: Option<u32>) -> Option<(String, BanEvent)> {
        let shown = seen.held.clone();
        let now = self.inner.clock.now();
        let server = self.server();
        let found = self
            .inner
            .db
            .read(move |conn| -> Result<_, Error> {
                let settings = stored::settings(conn)?;
                let refusing =
                    stored::candidates(conn, &server, &shown, now)?
                        .into_iter()
                        .find(|candidate| {
                            rules::refuses(candidate.identifiers, candidate.tokens, settings.token_matches)
                        });
                Ok(refusing.map(|candidate| (candidate, settings)))
            })
            .await;
        let (candidate, settings) = match found {
            Ok(found) => found?,
            Err(error) => {
                warn!(%error, "a player could not be checked against the bans and gets in");
                return None;
            }
        };
        let id = candidate.id;
        if let Err(error) = self.inner.db.write(move |tx| stored::count_refusal(tx, id)).await {
            warn!(%error, "a refusal could not be counted on its ban");
        }
        Some(self.refused(&candidate, &settings, seen, player))
    }

    fn refused(
        &self,
        candidate: &Candidate,
        settings: &BansSettings,
        seen: &Seen,
        player: Option<u32>,
    ) -> (String, BanEvent) {
        let ends = self.ends_text(candidate.ends_at, settings.language);
        let message = rules::refusal(
            &settings.message,
            &RefusalValues {
                reason: &candidate.reason,
                ends: &ends,
                code: &candidate.code,
                name: seen.name.as_deref().unwrap_or_default(),
                by: &candidate.by,
            },
        );
        let event = BanEvent {
            ban: candidate.code.clone(),
            reason: candidate.reason.clone(),
            ends_at: candidate.ends_at.map(Timestamp::as_millisecond),
            by: candidate.by.clone(),
            name: seen.name.clone(),
            license: seen.license.clone(),
            player,
        };
        (message, event)
    }

    /// When a ban ends, as the refusal message writes it: in the schedule's zone.
    fn ends_text(&self, ends_at: Option<Timestamp>, language: Language) -> String {
        let zone = self.inner.schedule.borrow().zone.clone();
        let local = ends_at.map(|at| at.to_zoned_datetime(TimeZone::get(&zone).unwrap_or(TimeZone::UTC)));
        rules::ends_text(local.as_ref(), &zone, language)
    }

    async fn act(&self, action: BridgeAction) {
        // A server that stopped meanwhile has no one left to answer or drop.
        let _ = self.inner.supervisor.act(action.fitted()).await;
    }

    fn connected(&self) -> std::sync::MutexGuard<'_, Connected> {
        self.inner
            .connected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The players of the run under way, by server id, once its bridge has listed them: `None`
    /// for a server that is stopped or whose bridge has not started yet.
    pub(crate) fn connected_players(&self) -> Option<Vec<ConnectedPlayer>> {
        let mut players: Vec<ConnectedPlayer> = self
            .live()?
            .into_iter()
            .map(|(net_id, seen)| ConnectedPlayer {
                net_id,
                name: seen.name,
                license: seen.license,
            })
            .collect();
        players.sort_by_key(|player| player.net_id);
        Some(players)
    }

    /// The players of the run under way as bans hold them, once its bridge has listed them: `None`
    /// for a server that is stopped or whose bridge has not started yet, whose list is the last
    /// run's.
    fn live(&self) -> Option<Vec<(u32, Seen)>> {
        let (running, generation) = {
            let status = self.inner.supervisor.status();
            let status = status.borrow();
            (status.pid.is_some(), status.generation)
        };
        let connected = self.connected();
        if !running || connected.generation != generation {
            return None;
        }
        Some(
            connected
                .players
                .iter()
                .map(|(net_id, seen)| (*net_id, seen.clone()))
                .collect(),
        )
    }

    /// Bans a player of the server, with every identifier and token their profile links to, or
    /// identifiers typed by hand, or both, on every server or on this one; drops the players of
    /// this server it refuses. [`Bans::enforce`] drops those of the others.
    pub async fn ban(&self, caller: &Caller, request: BanRequest) -> Result<Ban, Error> {
        let invalid = |field: &str| Error::from(ApiError::new(ErrorCode::InvalidBan).with("field", field));
        let reason = rules::clean_line(&request.reason, MAX_REASON_CHARS).ok_or_else(|| invalid("reason"))?;
        if !rules::lasts(request.minutes) {
            return Err(invalid("minutes"));
        }
        if request.identifiers.len() > MAX_BANNED_IDENTIFIERS {
            return Err(invalid("identifiers"));
        }
        let typed = rules::parse_banned(&request.identifiers);
        let now = self.inner.clock.now();
        let ends_at = ending(now, request.minutes);
        let (player, minutes) = (request.player, request.minutes);
        let server = self.server();
        let limited = (request.scope == BanScope::ThisServer).then(|| server.to_string());
        let caller_record = Record::by(caller, AuditAction::PlayerBanned);
        let (by_user, by_name) = (caller.user_id, caller.username.clone());
        let connected: Vec<(u32, Seen)> = self
            .connected()
            .players
            .iter()
            .map(|(id, seen)| (*id, seen.clone()))
            .collect();
        let (id, code, held, dropped) = self
            .inner
            .db
            .write(move |tx| -> Result<_, Error> {
                let identity = match player {
                    Some(id) => Some(stored::identity(tx, &server, id)?.ok_or(ErrorCode::PlayerNotFound)?),
                    None => None,
                };
                let (held, license, name) = holding(&typed, identity);
                if held.is_empty() {
                    return Err(invalid("identifiers"));
                }
                // Identifiers typed by hand that name the licence of a player the server knows are
                // that player's ban.
                let known = match (player, &license) {
                    (None, Some(license)) => stored::profile_of(tx, &server, license)?,
                    _ => None,
                };
                let player = player.or(known.as_ref().map(|(id, _)| *id));
                let name = name.or(known.map(|(_, name)| name));
                let mut code = rules::ban_code(random()?);
                while stored::code_taken(tx, &code)? {
                    code = rules::ban_code(random()?);
                }
                let id = stored::insert(
                    tx,
                    &NewBan {
                        code: &code,
                        server: limited.as_deref(),
                        player,
                        name: name.as_deref(),
                        license: license.as_deref(),
                        reason: &reason,
                        by_user: Some(by_user),
                        by_name: &by_name,
                        at: now,
                        ends_at,
                        held: &held,
                        txadmin_id: None,
                        lifted: None,
                    },
                )?;
                let token_matches = stored::settings(tx)?.token_matches;
                let dropped: Vec<(u32, Seen)> = connected
                    .into_iter()
                    .filter(|(_, seen)| {
                        let (identifiers, tokens) = overlap(&held, &seen.held);
                        rules::refuses(identifiers, tokens, token_matches)
                    })
                    .collect();
                let tokens = held.iter().filter(|(kind, _)| kind == stored::TOKEN).count();
                caller_record
                    .target(code.clone())
                    .details(json!({
                        "player": player,
                        "license": license,
                        "reason": reason,
                        "minutes": minutes,
                        "holdsOn": limited,
                        "identifiers": held.len() - tokens,
                        "tokens": tokens,
                        "dropped": dropped.len(),
                    }))
                    .write(tx, now)?;
                Ok((id, code, held, dropped))
            })
            .await?;
        let ban = self.by_code(&code).await?;
        self.tell_txadmin(&ban, minutes, &held, &dropped).await;
        if dropped.is_empty() {
            return Ok(ban);
        }
        self.drop_banned(&ban, id, &dropped).await?;
        self.by_code(&code).await
    }

    /// Has the bridge raise txAdmin's `playerBanned` for a ban just made, once, before the players
    /// it drops hear of it, as txAdmin does. Nothing is written unless the launch settings ask for
    /// txAdmin's events; the bridge still goes by the launch it runs under.
    async fn tell_txadmin(
        &self,
        ban: &Ban,
        minutes: Option<u32>,
        held: &[(String, String)],
        dropped: &[(u32, Seen)],
    ) {
        let server = self.server();
        let asked = self
            .inner
            .db
            .read(move |conn| {
                txadmin_asked(conn, &server)?
                    .then(|| stored::settings(conn))
                    .transpose()
            })
            .await;
        match asked {
            Ok(Some(settings)) => {
                let event = self.txadmin_ban(ban, minutes, held, dropped, &settings);
                self.act(BridgeAction::Banned { event }).await;
            }
            Ok(None) => {}
            Err(error) => warn!(%error, "txAdmin's listeners could not be told of a ban"),
        }
    }

    /// Has the bridge raise txAdmin's `actionRevoked` for a ban just lifted, under the same
    /// condition as [`Bans::tell_txadmin`].
    async fn tell_txadmin_lifted(&self, code: &str, by: &str) {
        let code = code.to_owned();
        let now = self.inner.clock.now();
        let server = self.server();
        let asked = self
            .inner
            .db
            .read(move |conn| -> Result<_, StoreError> {
                if !txadmin_asked(conn, &server)? {
                    return Ok(None);
                }
                let Some(ban) = stored::by_code(conn, &server, &code, now)? else {
                    return Ok(None);
                };
                Ok(Some((ban, stored::held(conn, &code)?)))
            })
            .await;
        match asked {
            Ok(Some((ban, held))) => {
                let event = txadmin_revocation(&ban, &held, by);
                self.act(BridgeAction::Lifted { event }).await;
            }
            Ok(None) => {}
            Err(error) => warn!(%error, "txAdmin's listeners could not be told of a lifted ban"),
        }
    }

    /// A ban as txAdmin tells it: its code for the action's id, its length in txAdmin's words,
    /// what it holds, and what a player it drops reads.
    fn txadmin_ban(
        &self,
        ban: &Ban,
        minutes: Option<u32>,
        held: &[(String, String)],
        dropped: &[(u32, Seen)],
        settings: &BansSettings,
    ) -> TxAdminBan {
        // The player the ban was made for, when they are among those it drops; else the lowest id.
        let target = dropped
            .iter()
            .find(|(_, seen)| ban.license.is_some() && seen.license == ban.license)
            .or_else(|| dropped.iter().min_by_key(|(net_id, _)| *net_id));
        let name = target
            .and_then(|(_, seen)| seen.name.as_deref())
            .or(ban.name.as_deref());
        let kick_message = rules::refusal(
            &settings.message,
            &RefusalValues {
                reason: &ban.reason,
                ends: &self.ends_text(ban.ends_at, settings.language),
                code: &ban.code,
                name: name.unwrap_or_default(),
                by: &ban.by,
            },
        );
        let (target_ids, target_hwids) = txadmin_ids(held);
        let duration = TxAdminBan::duration(minutes);
        TxAdminBan {
            author: ban.by.clone(),
            reason: ban.reason.clone(),
            action_id: ban.code.clone(),
            expiration: ban.ends_at.map(Timestamp::as_second),
            duration_translated: minutes.map(|_| duration.clone()),
            duration_input: duration,
            target_net_id: target.map(|(net_id, _)| *net_id),
            target_ids,
            target_hwids,
            target_name: ban.name.clone().unwrap_or_else(|| "identifiers".to_owned()),
            kick_message,
        }
    }

    /// Drops the connected players a new ban refuses, each counted on it.
    async fn drop_banned(&self, ban: &Ban, id: i64, dropped: &[(u32, Seen)]) -> Result<(), Error> {
        let settings = self.settings().await?;
        let candidate = Candidate {
            id,
            code: ban.code.clone(),
            reason: ban.reason.clone(),
            by: ban.by.clone(),
            ends_at: ban.ends_at,
            identifiers: 0,
            tokens: 0,
        };
        for (net_id, seen) in dropped {
            let (message, event) = self.refused(&candidate, &settings, seen, Some(*net_id));
            self.act(BridgeAction::Drop {
                player: *net_id,
                license: seen.license.clone(),
                message,
                event,
            })
            .await;
        }
        let count = dropped.len();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                for _ in 0..count {
                    stored::count_refusal(tx, id)?;
                }
                Ok(())
            })
            .await
    }

    async fn by_code(&self, code: &str) -> Result<Ban, Error> {
        let code = code.to_owned();
        let now = self.inner.clock.now();
        let server = self.server();
        self.inner
            .db
            .read(move |conn| stored::by_code(conn, &server, &code, now))
            .await?
            .ok_or_else(|| ErrorCode::BanNotFound.into())
    }

    /// Drops the players of this server a ban made on another one refuses, once it holds here.
    pub async fn enforce(&self, code: &str) -> Result<(), Error> {
        let code = code.to_owned();
        let now = self.inner.clock.now();
        let server = self.server();
        let found = self
            .inner
            .db
            .read(move |conn| -> Result<_, StoreError> {
                let Some(standing) = stored::standing(conn, &server, &code, now)? else {
                    return Ok(None);
                };
                let Some(ban) = stored::by_code(conn, &server, &code, now)? else {
                    return Ok(None);
                };
                let token_matches = stored::settings(conn)?.token_matches;
                Ok(Some((
                    standing.id,
                    ban,
                    stored::held(conn, &code)?,
                    token_matches,
                )))
            })
            .await?;
        let Some((id, ban, held, token_matches)) = found else {
            return Ok(());
        };
        let dropped: Vec<(u32, Seen)> = self
            .connected()
            .players
            .iter()
            .filter(|(_, seen)| {
                let (identifiers, tokens) = overlap(&held, &seen.held);
                rules::refuses(identifiers, tokens, token_matches)
            })
            .map(|(id, seen)| (*id, seen.clone()))
            .collect();
        if dropped.is_empty() {
            return Ok(());
        }
        self.drop_banned(&ban, id, &dropped).await
    }

    /// Lifts an active ban the server sees; it stays in the list with who lifted it and why. One
    /// of every server's is lifted everywhere.
    pub async fn lift(&self, caller: &Caller, code: &str, request: LiftRequest) -> Result<(), Error> {
        let code = rules::parse_ban_code(code).ok_or(ErrorCode::BanNotFound)?;
        let reason =
            match request.reason.as_deref().map(str::trim) {
                None | Some("") => None,
                Some(text) => Some(rules::clean_line(text, MAX_LIFT_REASON_CHARS).ok_or_else(|| {
                    Error::from(ApiError::new(ErrorCode::InvalidBan).with("field", "reason"))
                })?),
            };
        let record = Record::by(caller, AuditAction::BanLifted)
            .target(code.clone())
            .details(json!({ "reason": reason }));
        let (lifted, by) = (code.clone(), caller.username.clone());
        let now = self.inner.clock.now();
        let server = self.server();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                if stored::held_for_hub(tx, &lifted)? {
                    return Err(ErrorCode::BanFromHub.into());
                }
                match stored::lift(tx, &server, &lifted, &by, reason.as_deref(), now)? {
                    Lifted::Done => Ok(record.write(tx, now)?),
                    Lifted::NotFound => Err(ErrorCode::BanNotFound.into()),
                    Lifted::NotActive => Err(ErrorCode::BanNotActive.into()),
                }
            })
            .await?;
        self.tell_txadmin_lifted(&code, &caller.username).await;
        Ok(())
    }

    /// Changes an active ban's reason, its end, or both, and keeps what they replace.
    pub async fn edit(&self, caller: &Caller, code: &str, request: BanEditRequest) -> Result<Ban, Error> {
        let invalid = |field: &str| Error::from(ApiError::new(ErrorCode::InvalidBan).with("field", field));
        let code = rules::parse_ban_code(code).ok_or(ErrorCode::BanNotFound)?;
        let reason = request
            .reason
            .as_deref()
            .map(|reason| rules::clean_line(reason, MAX_REASON_CHARS).ok_or_else(|| invalid("reason")))
            .transpose()?;
        let minutes = request.ends.map(BanEnd::minutes);
        if !minutes.is_none_or(rules::lasts) {
            return Err(invalid("minutes"));
        }
        let record = Record::by(caller, AuditAction::BanEdited).target(code.clone());
        let (by_user, by_name) = (caller.user_id, caller.username.clone());
        let now = self.inner.clock.now();
        let edited = code.clone();
        let server = self.server();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                if stored::held_for_hub(tx, &code)? {
                    return Err(ErrorCode::BanFromHub.into());
                }
                let Some(standing) = stored::standing(tx, &server, &code, now)? else {
                    return Err(if stored::code_seen(tx, &server, &code)? {
                        ErrorCode::BanNotActive.into()
                    } else {
                        ErrorCode::BanNotFound.into()
                    });
                };
                let reason = reason.unwrap_or_else(|| standing.reason.clone());
                let ends_at = minutes.map_or(standing.ends_at, |minutes| ending(now, minutes));
                let mut details = Map::new();
                if reason != standing.reason {
                    let change = json!({ "before": standing.reason, "after": reason });
                    details.insert("reason".to_owned(), change);
                }
                if ends_at != standing.ends_at {
                    let change = json!({ "before": standing.ends_at, "after": ends_at });
                    details.insert("endsAt".to_owned(), change);
                }
                if details.is_empty() {
                    return Ok(());
                }
                stored::edit(
                    tx,
                    &NewEdit {
                        ban: standing.id,
                        by_user: Some(by_user),
                        by_name: &by_name,
                        at: now,
                        reason: (&standing.reason, &reason),
                        ends_at: (standing.ends_at, ends_at),
                    },
                )?;
                Ok(record.details(Value::Object(details)).write(tx, now)?)
            })
            .await?;
        self.by_code(&edited).await
    }

    /// A page of the list, latest first. A search by an identifier other than the licence needs
    /// `PLAYER_IDENTIFIERS_VIEW`, as the players' search does.
    pub async fn page(
        &self,
        filter: BanFilter,
        search: Option<&str>,
        after: Option<&str>,
        held: Permissions,
    ) -> Result<BanPage, Error> {
        let search = match search.map(BanSearch::parse).transpose() {
            Err(SearchRefusal::Address) => return Err(ErrorCode::AddressSearch.into()),
            Err(SearchRefusal::Malformed) => return Err(ErrorCode::InvalidSearch.into()),
            Ok(None | Some(None)) => BanMatch::All,
            Ok(Some(Some(BanSearch::Code { code, text }))) => BanMatch::CodeOrText(code, text),
            Ok(Some(Some(BanSearch::Text(text)))) => BanMatch::Text(text),
            Ok(Some(Some(BanSearch::Player(Search::License(license))))) => BanMatch::License(license),
            Ok(Some(Some(BanSearch::Player(Search::Identifier(identifier))))) => {
                if !held.contains(Permissions::PLAYER_IDENTIFIERS_VIEW) {
                    return Err(ApiError::new(ErrorCode::Forbidden)
                        .with("permission", "playerIdentifiersView")
                        .into());
                }
                BanMatch::Identifier(identifier.kind.as_str().to_owned(), identifier.value)
            }
            Ok(Some(Some(BanSearch::Player(Search::Name(name))))) => BanMatch::Text(name),
        };
        let after = after
            .map(|after| {
                after
                    .parse::<i64>()
                    .map_err(|_| Error::from(ErrorCode::InvalidRequest))
            })
            .transpose()?;
        let query = BanQuery {
            server: self.server().to_string(),
            filter,
            search,
            after,
            limit: PAGE + 1,
            now: self.inner.clock.now(),
        };
        let now = query.now;
        let (mut rows, counts) = self
            .inner
            .db
            .read(move |conn| -> Result<_, Error> {
                Ok((
                    stored::page(conn, &query)?,
                    stored::counts(conn, &query.server, now)?,
                ))
            })
            .await?;
        let next = (rows.len() > PAGE as usize).then(|| {
            rows.truncate(PAGE as usize);
            rows.last().map(|(_, id)| id.to_string())
        });
        Ok(BanPage {
            bans: rows.into_iter().map(|(ban, _)| ban).collect(),
            next: next.flatten(),
            counts,
            zone: self.inner.schedule.borrow().zone.clone(),
        })
    }

    /// The bans that hold on this server made from a player's profile or holding what it showed,
    /// latest first.
    pub async fn of_player(&self, player: i64) -> Result<Vec<Ban>, Error> {
        let now = self.inner.clock.now();
        let server = self.server();
        Ok(self
            .inner
            .db
            .read(move |conn| stored::of_player(conn, &server, player, now))
            .await?)
    }

    pub async fn settings(&self) -> Result<BansSettings, Error> {
        Ok(self.inner.db.read(stored::settings).await?)
    }

    /// The reasons and lengths the ban dialog offers, in the settings' order.
    pub async fn templates(&self) -> Result<Vec<BanTemplate>, Error> {
        Ok(self.inner.db.read(stored::templates).await?)
    }

    /// Changes the refusal message or the tokens a match needs, from the next connection, or the
    /// templates, from the next ban.
    pub async fn change_settings(&self, caller: &Caller, settings: BansSettings) -> Result<(), Error> {
        let settings = settings.checked().ok_or_else(|| {
            Error::from(
                ApiError::new(ErrorCode::InvalidBansSettings)
                    .with("maxMessage", MAX_MESSAGE_CHARS)
                    .with("maxTokens", MAX_TOKEN_MATCHES)
                    .with("maxTemplates", MAX_BAN_TEMPLATES),
            )
        })?;
        let before = self.settings().await?;
        if before == settings {
            return Ok(());
        }
        let mut details = Map::new();
        if before.message != settings.message {
            let change = json!({ "before": before.message, "after": settings.message });
            details.insert("refusalMessage".to_owned(), change);
        }
        if before.language != settings.language {
            let change = json!({ "before": before.language, "after": settings.language });
            details.insert("refusalLanguage".to_owned(), change);
        }
        if before.token_matches != settings.token_matches {
            let change = json!({ "before": before.token_matches, "after": settings.token_matches });
            details.insert("tokenMatches".to_owned(), change);
        }
        if before.templates != settings.templates {
            let change = json!({ "before": before.templates, "after": settings.templates });
            details.insert("templates".to_owned(), change);
        }
        let record = Record::by(caller, AuditAction::BansSettingsChanged).details(Value::Object(details));
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                stored::save_settings(tx, &settings)?;
                Ok(record.write(tx, now)?)
            })
            .await
    }
}

/// How many of a batch of txAdmin's bans were new, and how many an earlier import took in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ImportedBans {
    pub(crate) new: u64,
    pub(crate) known: u64,
}

/// Writes bans read from txAdmin's players database on `server`'s behalf, on every server or on
/// `limited`. Each keeps txAdmin's id as its code unless an Observer ban took it, and is linked to
/// the server's profile of the licence it holds. One already taken in is left as it is.
pub(crate) fn write_imported(
    tx: &Transaction<'_>,
    server: &str,
    limited: Option<&str>,
    batch: &[BanRecord],
) -> Result<ImportedBans, Error> {
    let mut written = ImportedBans::default();
    for record in batch {
        if stored::txadmin_known(tx, &record.id)? {
            written.known += 1;
            continue;
        }
        let mut code = record.id.clone();
        while stored::code_taken(tx, &code)? {
            code = rules::ban_code(random()?);
        }
        let profile = match &record.license {
            Some(license) => stored::profile_of(tx, server, license)?,
            None => None,
        };
        let name = record
            .name
            .clone()
            .or_else(|| profile.as_ref().map(|(_, name)| name.clone()));
        stored::insert(
            tx,
            &NewBan {
                code: &code,
                server: limited,
                player: profile.map(|(id, _)| id),
                name: name.as_deref(),
                license: record.license.as_deref(),
                reason: &record.reason,
                by_user: None,
                by_name: &record.by,
                at: record.at,
                ends_at: record.ends_at,
                held: &record.held,
                txadmin_id: Some(&record.id),
                lifted: record.lifted.as_ref().map(|(at, by)| (*at, by.as_str())),
            },
        )?;
        written.new += 1;
    }
    Ok(written)
}

/// When a ban that lasts `minutes` from `now` ends; never, when there are none.
fn ending(now: Timestamp, minutes: Option<u32>) -> Option<Timestamp> {
    minutes.map(|minutes| now + SignedDuration::from_mins(i64::from(minutes)))
}

/// What a ban holds, its licence and its name: the identifiers typed by hand, and those of the
/// player's profile when it is made from one.
fn holding(
    typed: &Identifiers,
    identity: Option<stored::Identity>,
) -> (Vec<(String, String)>, Option<String>, Option<String>) {
    let mut held = held(typed);
    let mut license = typed.license.clone();
    let mut name = None;
    if let Some(identity) = identity {
        if let Some(hex) = identity.license.strip_prefix("license:") {
            held.push((stored::LICENSE.to_owned(), hex.to_owned()));
        }
        held.extend(identity.others);
        license = Some(identity.license);
        name = Some(identity.name);
    }
    held.sort();
    held.dedup();
    (held, license, name)
}

/// Whether the owner asked for txAdmin's events. The bridge goes by the launch it runs under; this
/// keeps Observer from writing lines for txAdmin's events nobody asked for.
fn txadmin_asked(conn: &Connection, server: &str) -> Result<bool, StoreError> {
    Ok(launch::get(conn, server)?.is_some_and(|stored| stored.settings.txadmin_events))
}

/// What a ban holds, as txAdmin lists it: the identifiers as `kind:value`, the licence first, as
/// a line too long loses it last, then the hardware tokens apart.
fn txadmin_ids(held: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let (hwids, mut ids): (Vec<_>, Vec<_>) = held.iter().partition(|(kind, _)| kind == stored::TOKEN);
    ids.sort_by_key(|(kind, _)| kind != stored::LICENSE);
    (
        ids.into_iter()
            .map(|(kind, value)| format!("{kind}:{value}"))
            .collect(),
        hwids.into_iter().map(|(_, value)| value.clone()).collect(),
    )
}

/// A lifted ban, as txAdmin tells of an action revoked.
fn txadmin_revocation(ban: &Ban, held: &[(String, String)], by: &str) -> TxAdminRevocation {
    let (player_ids, player_hwids) = txadmin_ids(held);
    TxAdminRevocation {
        action_id: ban.code.clone(),
        action_type: TxAdminAction::Ban,
        action_reason: ban.reason.clone(),
        action_author: ban.by.clone(),
        player_name: ban.name.clone(),
        player_ids,
        player_hwids,
        revoked_by: by.to_owned(),
    }
}

/// How many of a ban's identifiers, tokens apart, a player shows.
fn overlap(held: &[(String, String)], shown: &[(String, String)]) -> (u32, u32) {
    shown
        .iter()
        .filter(|entry| held.contains(entry))
        .fold((0, 0), |(identifiers, tokens), (kind, _)| {
            if kind == stored::TOKEN {
                (identifiers, tokens + 1)
            } else {
                (identifiers + 1, tokens)
            }
        })
}

#[cfg(test)]
mod tests;
