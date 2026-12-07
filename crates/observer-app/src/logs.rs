//! The log channels: one task writes what the server's resources report through the bridge and
//! what Observer sees itself (connections, the audit log, FXServer's crashes) in batches, sends
//! each batch to the panels that follow, and keeps the lines within their retention.

mod observed;

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_domain::audit::{AuditAction, AuditEntry};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::logs::{
    DEFAULT_PAGE, LogBatch, LogChannel, LogChannels, LogPage, LogQuery, LogsLive, LogsSettings, MAX_PAGE,
    MAX_SEARCH_CHARS, ObserverChannel,
};
use observer_domain::permissions::Permissions;
use observer_fxserver::logs::LogReport;
use observer_fxserver::players::PlayerReport;
use observer_fxserver::supervisor::Event;
use observer_store::logs::{self as stored, LineFilter, NewLine};
use observer_store::players as players_store;
use observer_store::{Database, LogsDatabase, StoreError};
use serde_json::json;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::warn;

use self::observed::{Observed, Rate};
use crate::audit::Record;
use crate::{AuditLog, Caller, Clock, Error, Features, Supervision};

/// How long lines wait to be written together, which is also how live the panel is.
const FLUSH_EVERY: Duration = Duration::from_millis(250);
const UPKEEP_EVERY: Duration = Duration::from_secs(3600);
/// Lines waiting to be written past which new ones are dropped: the disk is not keeping up.
const MAX_PENDING: usize = 5000;
/// A busy server's resources write a few dozen lines a second; past this, a resource loops.
const LINES_PER_SECOND: f64 = 400.0;
const LINES_BURST: f64 = 2000.0;
const FOLLOWERS_BACKLOG: usize = 256;

pub struct LogsSetup {
    pub db: Database,
    pub logs: LogsDatabase,
    pub clock: Clock,
    pub supervision: Supervision,
    pub audit: AuditLog,
    /// Whether the players run, which the profiles' links need.
    pub features: Features,
}

/// The log channels' service. Clones share it.
#[derive(Clone)]
pub struct Logs {
    inner: Arc<Inner>,
}

struct Inner {
    server: Arc<str>,
    db: Database,
    logs: LogsDatabase,
    clock: Clock,
    features: Features,
    settings: RwLock<LogsSettings>,
    public: broadcast::Sender<Arc<LogBatch>>,
    private: broadcast::Sender<Arc<LogBatch>>,
}

pub struct LogsTask {
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl LogsTask {
    pub async fn close(self) {
        self.stop.cancel();
        if let Err(error) = self.task.await {
            warn!(%error, "the log channels' task failed");
        }
    }
}

impl Logs {
    /// The id of the server it works for.
    fn server(&self) -> Arc<str> {
        Arc::clone(&self.inner.server)
    }

    pub async fn start(setup: LogsSetup) -> Result<(Self, LogsTask), Error> {
        let server = setup.supervision.server_id();
        let settings = setup.db.read(move |conn| stored::settings(conn, &server)).await?;
        let supervisor = setup.supervision.supervisor().clone();
        let sources = Sources {
            lines: supervisor.log_reports(),
            players: supervisor.player_reports(),
            events: supervisor.events(),
            audit: setup.audit.follow(),
        };
        let logs = Self {
            inner: Arc::new(Inner {
                server: setup.supervision.server_id(),
                db: setup.db,
                logs: setup.logs,
                clock: setup.clock,
                features: setup.features,
                settings: RwLock::new(settings),
                public: broadcast::Sender::new(FOLLOWERS_BACKLOG),
                private: broadcast::Sender::new(FOLLOWERS_BACKLOG),
            }),
        };
        let stop = CancellationToken::new();
        let task = tokio::spawn(Writer::new(logs.clone()).run(sources, stop.clone()));
        Ok((logs, LogsTask { stop, task }))
    }

    fn settings_now(&self) -> LogsSettings {
        self.inner
            .settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The lines `query` asks for that `held` may see, newest first.
    pub async fn page(&self, query: LogQuery, held: Permissions) -> Result<LogPage, Error> {
        let channels = query.channel_list().ok_or(ErrorCode::InvalidLogQuery)?;
        let license = query.player.clone().filter(|player| !player.is_empty());
        if license
            .as_deref()
            .is_some_and(|license| !license.starts_with("license:") || license.len() > 128)
            || query
                .search
                .as_deref()
                .is_some_and(|search| search.chars().count() > MAX_SEARCH_CHARS)
        {
            return Err(ErrorCode::InvalidLogQuery.into());
        }
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
        let filter = LineFilter {
            channels,
            license,
            words: query.words(),
            from: query.from,
            to: query.to,
            before: query.before,
            hide_private: self.hidden(held),
        };
        let mut lines = self
            .inner
            .logs
            .read(move |conn| stored::page(conn, &filter, limit + 1))
            .await?;
        let next = (lines.len() > limit as usize).then(|| {
            lines.truncate(limit as usize);
            lines.last().map(|line| line.id)
        });
        let mut batch = LogBatch { lines };
        self.link_profiles(&mut batch).await;
        Ok(LogPage {
            lines: batch.lines,
            next: next.flatten(),
        })
    }

    /// The channels to leave out for `held`, with the lines a resource made private; `None` when
    /// it sees them all.
    fn hidden(&self, held: Permissions) -> Option<Vec<String>> {
        if held.contains(Permissions::LOGS_PRIVATE) {
            return None;
        }
        let settings = self.settings_now();
        Some(
            ObserverChannel::ALL
                .into_iter()
                .filter(|channel| channel.is_private())
                .map(|channel| channel.as_str().to_owned())
                .chain(settings.private_channels)
                .collect(),
        )
    }

    /// Observer's channels, then those that hold lines, without the private ones unless `held`
    /// shows them.
    pub async fn channels(&self, held: Permissions) -> Result<LogChannels, Error> {
        let settings = self.settings_now();
        let stored = self.inner.logs.read(stored::channels).await?;
        let mut kept: HashMap<String, LogChannel> = stored
            .into_iter()
            .map(|channel| (channel.name.clone(), channel))
            .collect();
        let mut channels: Vec<LogChannel> = ObserverChannel::ALL
            .into_iter()
            .map(|channel| {
                kept.remove(channel.as_str()).unwrap_or(LogChannel {
                    name: channel.as_str().to_owned(),
                    observer: true,
                    private: false,
                    lines: 0,
                    last_at: None,
                })
            })
            .collect();
        let mut theirs: Vec<LogChannel> = kept.into_values().collect();
        theirs.sort_by(|a, b| a.name.cmp(&b.name));
        channels.extend(theirs);
        let sees_private = held.contains(Permissions::LOGS_PRIVATE);
        Ok(LogChannels {
            channels: channels
                .into_iter()
                .map(|mut channel| {
                    channel.observer = ObserverChannel::from_name(&channel.name).is_some();
                    channel.private = settings.is_private(&channel.name);
                    channel
                })
                .filter(|channel| sees_private || !channel.private)
                .collect(),
        })
    }

    /// The newest line, and the batches of lines as they are written: the private ones when
    /// `private`, the others otherwise.
    pub async fn follow(
        &self,
        private: bool,
    ) -> Result<(LogsLive, broadcast::Receiver<Arc<LogBatch>>), Error> {
        let batches = if private {
            self.inner.private.subscribe()
        } else {
            self.inner.public.subscribe()
        };
        let latest_id = self.inner.logs.read(stored::latest_id).await?;
        Ok((LogsLive { latest_id }, batches))
    }

    pub fn settings(&self) -> LogsSettings {
        self.settings_now()
    }

    /// Changes the retention, at the next upkeep, and which channels are private, at once.
    pub async fn change_settings(
        &self,
        caller: &Caller,
        settings: LogsSettings,
    ) -> Result<LogsSettings, Error> {
        let settings = settings.normalised();
        if !settings.is_valid() {
            return Err(ErrorCode::InvalidLogsSettings.into());
        }
        let before = self.settings_now();
        if before == settings {
            return Ok(settings);
        }
        let record = Record::by(caller, AuditAction::LogsSettingsChanged)
            .details(json!({ "from": before, "to": settings }));
        let now = self.inner.clock.now();
        let saved = settings.clone();
        let server = self.server();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                stored::save_settings(tx, &server, &saved)?;
                Ok(record.write(tx, now)?)
            })
            .await?;
        *self
            .inner
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner) = settings.clone();
        Ok(settings)
    }

    /// Deletes every line about the player of `license`, once the players service forgot them.
    pub async fn forget(&self, license: String) -> Result<(), Error> {
        let mut forgotten = 0;
        loop {
            let license = license.clone();
            let deleted = self
                .inner
                .logs
                .write(move |tx| stored::forget(tx, &license))
                .await?;
            forgotten += deleted;
            if deleted == 0 {
                break;
            }
        }
        if forgotten > 0 {
            self.inner.logs.maintain(|conn| stored::shrink(conn)).await?;
        }
        Ok(())
    }

    /// Points each line's player at their profile, when the players run, and names a player the
    /// line knows by their licence alone, as an audit entry does.
    async fn link_profiles(&self, batch: &mut LogBatch) {
        if !self.inner.features.runs(Feature::Players) {
            return;
        }
        let mut licenses: Vec<(String, bool)> = batch
            .lines
            .iter()
            .filter_map(|line| {
                let player = line.player.as_ref()?;
                Some((player.license.clone()?, player.name.is_none()))
            })
            .collect();
        licenses.sort();
        licenses.dedup();
        if licenses.is_empty() {
            return;
        }
        let found = match self
            .inner
            .db
            .read(
                move |conn| -> Result<HashMap<String, (i64, Option<String>)>, StoreError> {
                    let all: Vec<String> = licenses.iter().map(|(license, _)| license.clone()).collect();
                    let ids = players_store::by_license(conn, &all)?;
                    let mut found = HashMap::with_capacity(ids.len());
                    for (license, (id, _)) in ids {
                        let unnamed = licenses
                            .iter()
                            .any(|(each, unnamed)| *each == license && *unnamed);
                        let name = if unnamed {
                            players_store::profile(conn, id, "")?.map(|profile| profile.summary.name)
                        } else {
                            None
                        };
                        found.insert(license, (id, name));
                    }
                    Ok(found)
                },
            )
            .await
        {
            Ok(found) => found,
            Err(error) => {
                warn!(%error, "the players of log lines could not be read");
                return;
            }
        };
        for line in &mut batch.lines {
            if let Some(player) = line.player.as_mut()
                && let Some((id, name)) = player.license.as_ref().and_then(|license| found.get(license))
            {
                player.profile = Some(*id);
                if player.name.is_none() {
                    player.name.clone_from(name);
                }
            }
        }
    }

    async fn upkeep(&self) -> Result<(), StoreError> {
        let days = self.settings_now().retention_days;
        let before = self.inner.clock.now() - SignedDuration::from_hours(24 * i64::from(days));
        let mut expired = 0;
        loop {
            let deleted = self
                .inner
                .logs
                .write(move |tx| stored::expire(tx, before))
                .await?;
            expired += deleted;
            if deleted == 0 {
                break;
            }
            tokio::task::yield_now().await;
        }
        if expired > 0 {
            self.inner.logs.maintain(|conn| stored::shrink(conn)).await?;
        }
        Ok(())
    }
}

struct Sources {
    lines: broadcast::Receiver<LogReport>,
    players: broadcast::Receiver<PlayerReport>,
    events: broadcast::Receiver<Event>,
    audit: broadcast::Receiver<Arc<AuditEntry>>,
}

/// The task's state: the lines waiting to be written, and what turns reports into lines.
struct Writer {
    logs: Logs,
    pending: Vec<NewLine>,
    observed: Observed,
    rate: Rate,
    /// Lines dropped since the last warning, by resource or by Observer's reason.
    dropped: HashMap<String, u64>,
}

impl Writer {
    fn new(logs: Logs) -> Self {
        Self {
            logs,
            pending: Vec::new(),
            observed: Observed::default(),
            rate: Rate::new(LINES_PER_SECOND, LINES_BURST),
            dropped: HashMap::new(),
        }
    }

    async fn run(mut self, mut sources: Sources, stop: CancellationToken) {
        let mut flush = tokio::time::interval(FLUSH_EVERY);
        let mut upkeep = tokio::time::interval(UPKEEP_EVERY);
        loop {
            tokio::select! {
                () = stop.cancelled() => break,
                report = sources.lines.recv() => match report {
                    Ok(report) => self.reported(report),
                    Err(RecvError::Lagged(missed)) => self.drop_lines("observer:lagged", missed),
                    Err(RecvError::Closed) => break,
                },
                report = sources.players.recv() => match report {
                    Ok(report) => {
                        let at = self.now();
                        let line = self.observed.player(&report, at);
                        self.push(line);
                    }
                    Err(RecvError::Lagged(missed)) => self.drop_lines("observer:lagged", missed),
                    Err(RecvError::Closed) => break,
                },
                event = sources.events.recv() => match event {
                    Ok(event) => {
                        let at = self.now();
                        let line = observed::server(&event, at);
                        self.push(line);
                    }
                    Err(RecvError::Lagged(missed)) => self.drop_lines("observer:lagged", missed),
                    Err(RecvError::Closed) => break,
                },
                entry = sources.audit.recv() => match entry {
                    Ok(entry) => self.push(observed::audit(&entry)),
                    Err(RecvError::Lagged(missed)) => self.drop_lines("observer:lagged", missed),
                    Err(RecvError::Closed) => break,
                },
                _ = flush.tick() => self.flush().await,
                _ = upkeep.tick() => {
                    if let Err(error) = self.logs.upkeep().await {
                        warn!(%error, "the retention of the log channels failed");
                    }
                }
            }
        }
        self.flush().await;
    }

    fn now(&self) -> Timestamp {
        self.logs.inner.clock.now()
    }

    fn reported(&mut self, report: LogReport) {
        for (resource, count) in report.dropped {
            self.drop_lines(&resource, count);
        }
        let at = Timestamp::from_millisecond(report.at_ms).unwrap_or_else(|_| self.now());
        for line in report.lines {
            let resource = line.resource.clone().unwrap_or_default();
            match observed::resource_line(line, at) {
                Some(line) => self.push(Some(line)),
                None => self.drop_lines(&resource, 1),
            }
        }
    }

    fn push(&mut self, line: Option<NewLine>) {
        let Some(line) = line else {
            return;
        };
        if self.pending.len() >= MAX_PENDING {
            self.drop_lines("observer:pending", 1);
            return;
        }
        // Observer's own lines are few and always kept; the resources' share a budget.
        if line.resource.is_some() && !self.rate.take(std::time::Instant::now()) {
            let resource = line.resource.unwrap_or_default();
            self.drop_lines(&resource, 1);
            return;
        }
        self.pending.push(line);
    }

    fn drop_lines(&mut self, reason: &str, count: u64) {
        *self.dropped.entry(reason.to_owned()).or_default() += count;
    }

    async fn flush(&mut self) {
        if !self.dropped.is_empty() {
            let dropped = std::mem::take(&mut self.dropped);
            warn!(?dropped, "log lines were dropped");
        }
        if self.pending.is_empty() {
            return;
        }
        let lines = std::mem::take(&mut self.pending);
        let written = match self
            .logs
            .inner
            .logs
            .write(move |tx| stored::insert(tx, lines))
            .await
        {
            Ok(written) => written,
            Err(error) => {
                warn!(%error, "log lines could not be written");
                return;
            }
        };
        let mut batch = LogBatch { lines: written };
        self.logs.link_profiles(&mut batch).await;
        let settings = self.logs.settings_now();
        let (private, public): (Vec<_>, Vec<_>) = batch
            .lines
            .into_iter()
            .partition(|line| line.private || settings.is_private(&line.channel));
        for (lines, sender) in [
            (public, &self.logs.inner.public),
            (private, &self.logs.inner.private),
        ] {
            if !lines.is_empty() {
                let _ = sender.send(Arc::new(LogBatch { lines }));
            }
        }
    }
}

#[cfg(test)]
mod tests;
