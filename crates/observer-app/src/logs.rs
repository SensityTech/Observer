//! The log channels: one task writes what the server's resources report through the bridge and
//! what Observer sees itself (connections, the audit log, FXServer's crashes) in batches, sends
//! each batch to the panels that follow, and keeps the lines within their retention.

mod observed;
mod searches;

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use observer_domain::audit::{AuditAction, AuditEntry};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::logs::{
    DEFAULT_PAGE, LogAlert, LogAlerts, LogBatch, LogChannel, LogChannels, LogExportQuery, LogLevel, LogLine,
    LogPage, LogQuery, LogReader, LogRole, LogsLive, LogsSettings, LogsSettingsView, MAX_PAGE,
    MAX_SEARCH_CHARS, ObserverChannel,
};
use observer_domain::permissions::Permissions;
use observer_fxserver::logs::LogReport;
use observer_fxserver::players::PlayerReport;
use observer_fxserver::supervisor::Event;
use observer_store::logs::{self as stored, LineFilter, NewLine};
use observer_store::players as players_store;
use observer_store::roles;
use observer_store::{Database, LogsDatabase, StoreError};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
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
    /// Changes when an account's roles or permissions may have, so that a reader is read again.
    pub sessions: watch::Receiver<()>,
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
    sessions: watch::Receiver<()>,
    settings: RwLock<LogsSettings>,
    public: broadcast::Sender<Arc<LogBatch>>,
    private: broadcast::Sender<Arc<LogBatch>>,
    alerts: broadcast::Sender<Arc<Vec<RuleMatch>>>,
    /// Where a rule notes its findings.
    supervision: Supervision,
}

/// What one rule matched in one batch of lines, before any reader's are kept.
struct RuleMatch {
    rule: u32,
    name: String,
    search: String,
    level: Option<LogLevel>,
    lines: Vec<LogLine>,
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
                sessions: setup.sessions,
                settings: RwLock::new(settings),
                public: broadcast::Sender::new(FOLLOWERS_BACKLOG),
                private: broadcast::Sender::new(FOLLOWERS_BACKLOG),
                alerts: broadcast::Sender::new(FOLLOWERS_BACKLOG),
                supervision: setup.supervision,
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

    /// Who `caller` is to the lines: the owner, or what they hold and the roles that give it.
    pub async fn reader(&self, caller: &Caller) -> Result<LogReader, Error> {
        reader_of(
            &self.inner.db,
            caller.user_id,
            caller.is_owner,
            caller.permissions,
        )
        .await
    }

    /// Checks `query` as a page's, and audits its export by `caller`, before the first line leaves.
    pub async fn record_export(&self, caller: &Caller, query: &LogExportQuery) -> Result<(), Error> {
        self.filter_of(&query.filter(), &LogReader::OWNER)?;
        let record = Record::by(caller, AuditAction::LogsExported).details(json!({
            "format": query.format,
            "filter": query.filter(),
        }));
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> { Ok(record.write(tx, now)?) })
            .await
    }

    /// The filter of a page `reader` reads, and how many lines it holds at most.
    fn filter_of(&self, query: &LogQuery, reader: &LogReader) -> Result<(LineFilter, u32), Error> {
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
        Ok((
            LineFilter {
                channels,
                license,
                words: query.words(),
                levels: query.level.map(LogLevel::at_least).unwrap_or_default(),
                after: None,
                from: query.from,
                to: query.to,
                before: query.before,
                closed: self.settings_now().closed_to(reader),
                hide_private_lines: !reader.private,
            },
            limit,
        ))
    }

    /// The lines `query` asks for that `reader` may see, newest first.
    pub async fn page(&self, query: LogQuery, reader: &LogReader) -> Result<LogPage, Error> {
        let (filter, limit) = self.filter_of(&query, reader)?;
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

    /// Observer's channels, then those that hold lines, without those `reader` does not open.
    pub async fn channels(&self, reader: &LogReader) -> Result<LogChannels, Error> {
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
        Ok(LogChannels {
            channels: channels
                .into_iter()
                .map(|mut channel| {
                    channel.observer = ObserverChannel::from_name(&channel.name).is_some();
                    channel.private = settings.is_private(&channel.name);
                    channel
                })
                .filter(|channel| settings.opens(reader, &channel.name))
                .collect(),
        })
    }

    /// The newest line, and the batches of lines as they are written that `caller` may see: the
    /// private ones when `private`, the others otherwise.
    pub async fn follow(&self, private: bool, caller: &Caller) -> Result<(LogsLive, LogFollower), Error> {
        let batches = if private {
            self.inner.private.subscribe()
        } else {
            self.inner.public.subscribe()
        };
        let mut sessions = self.inner.sessions.clone();
        sessions.mark_unchanged();
        let reader = self.reader(caller).await?;
        let latest_id = self.inner.logs.read(stored::latest_id).await?;
        Ok((
            LogsLive { latest_id },
            LogFollower {
                logs: self.clone(),
                source: Source::Lines(batches),
                caller: (caller.user_id, caller.is_owner, caller.permissions),
                reader,
                sessions,
            },
        ))
    }

    /// What the alert rules match as lines are written, as far as `caller` reads the lines.
    pub async fn follow_alerts(&self, caller: &Caller) -> Result<LogFollower, Error> {
        let alerts = self.inner.alerts.subscribe();
        let mut sessions = self.inner.sessions.clone();
        sessions.mark_unchanged();
        let reader = self.reader(caller).await?;
        Ok(LogFollower {
            logs: self.clone(),
            source: Source::Alerts(alerts),
            caller: (caller.user_id, caller.is_owner, caller.permissions),
            reader,
            sessions,
        })
    }

    pub fn settings(&self) -> LogsSettings {
        self.settings_now()
    }

    /// The settings, with the roles they can name.
    pub async fn settings_view(&self) -> Result<LogsSettingsView, Error> {
        let roles = self.inner.db.read(roles::list).await?;
        Ok(LogsSettingsView {
            settings: self.settings_now(),
            roles: roles
                .into_iter()
                .map(|role| LogRole {
                    id: role.id,
                    name: role.name,
                })
                .collect(),
        })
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
                let mut named: Vec<i64> = saved
                    .channels
                    .iter()
                    .flat_map(|channel| channel.roles.iter().copied())
                    .collect();
                named.sort_unstable();
                named.dedup();
                if !roles::unknown(tx, &named)?.is_empty() {
                    return Err(ErrorCode::InvalidLogsSettings.into());
                }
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
        let server = self.server();
        let found = match self
            .inner
            .db
            .read(
                move |conn| -> Result<HashMap<String, (i64, Option<String>)>, StoreError> {
                    let all: Vec<String> = licenses.iter().map(|(license, _)| license.clone()).collect();
                    let ids = players_store::by_license(conn, &server, &all)?;
                    let mut found = HashMap::with_capacity(ids.len());
                    for (license, (id, _)) in ids {
                        let unnamed = licenses
                            .iter()
                            .any(|(each, unnamed)| *each == license && *unnamed);
                        let name = if unnamed {
                            players_store::profile(conn, &server, id, "")?.map(|profile| profile.summary.name)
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

    /// Deletes each channel's lines past its retention.
    async fn upkeep(&self) -> Result<(), StoreError> {
        let settings = self.settings_now();
        let now = self.inner.clock.now();
        let mut expired = 0;
        for channel in self.inner.logs.read(stored::channels).await? {
            let days = settings.retention_of(&channel.name);
            let before = now - SignedDuration::from_hours(24 * i64::from(days));
            loop {
                let name = channel.name.clone();
                let deleted = self
                    .inner
                    .logs
                    .write(move |tx| stored::expire(tx, &name, before))
                    .await?;
                expired += deleted;
                if deleted == 0 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        }
        if expired > 0 {
            self.inner.logs.maintain(|conn| stored::shrink(conn)).await?;
        }
        Ok(())
    }
}

/// The roles `user_id` holds, unless they are the owner, who reads every line.
async fn reader_of(
    db: &Database,
    user_id: i64,
    owner: bool,
    permissions: Permissions,
) -> Result<LogReader, Error> {
    if owner {
        return Ok(LogReader::OWNER);
    }
    let roles = db.read(move |conn| roles::held(conn, user_id)).await?;
    Ok(LogReader {
        owner: false,
        private: permissions.contains(Permissions::LOGS_PRIVATE),
        roles,
    })
}

/// What one reader follows of the lines as they are written.
pub enum Followed {
    Lines(LogBatch),
    Alerts(LogAlerts),
    /// The reader fell behind, or could not be read again: it starts over from a page.
    Missed,
}

/// The batches of lines one reader may see, as they are written. The reader's roles are read again
/// whenever an account's may have changed.
pub struct LogFollower {
    logs: Logs,
    source: Source,
    caller: (i64, bool, Permissions),
    reader: LogReader,
    sessions: watch::Receiver<()>,
}

enum Source {
    Lines(broadcast::Receiver<Arc<LogBatch>>),
    Alerts(broadcast::Receiver<Arc<Vec<RuleMatch>>>),
}

/// What came on a source, before the reader's lines are kept.
enum Came {
    Lines(Arc<LogBatch>),
    Alerts(Arc<Vec<RuleMatch>>),
}

impl Source {
    async fn recv(&mut self) -> Result<Came, RecvError> {
        match self {
            Self::Lines(batches) => batches.recv().await.map(Came::Lines),
            Self::Alerts(alerts) => alerts.recv().await.map(Came::Alerts),
        }
    }
}

impl LogFollower {
    /// The next lines, or alerts, the reader may see; `None` once the service stopped.
    pub async fn next(&mut self) -> Option<Followed> {
        loop {
            let came = match self.source.recv().await {
                Ok(came) => came,
                Err(RecvError::Lagged(_)) => return Some(Followed::Missed),
                Err(RecvError::Closed) => return None,
            };
            if self.sessions.has_changed().unwrap_or(false) {
                self.sessions.mark_unchanged();
                let (user_id, owner, permissions) = self.caller;
                match reader_of(&self.logs.inner.db, user_id, owner, permissions).await {
                    Ok(reader) => self.reader = reader,
                    Err(error) => {
                        warn!(%error, "a reader of the log channels could not be read again");
                        return Some(Followed::Missed);
                    }
                }
            }
            let settings = self.logs.settings_now();
            let reads = |line: &&LogLine| settings.reads(&self.reader, &line.channel, line.private);
            match came {
                Came::Lines(batch) => {
                    let lines: Vec<_> = batch.lines.iter().filter(reads).cloned().collect();
                    if !lines.is_empty() {
                        return Some(Followed::Lines(LogBatch { lines }));
                    }
                }
                Came::Alerts(matches) => {
                    let alerts: Vec<LogAlert> = matches
                        .iter()
                        .filter_map(|matched| {
                            let seen: Vec<&LogLine> = matched.lines.iter().filter(reads).collect();
                            Some(LogAlert {
                                rule: matched.rule,
                                name: matched.name.clone(),
                                search: matched.search.clone(),
                                level: matched.level,
                                count: u32::try_from(seen.len()).unwrap_or(u32::MAX),
                                line: (*seen.last()?).clone(),
                            })
                        })
                        .collect();
                    if !alerts.is_empty() {
                        return Some(Followed::Alerts(LogAlerts { alerts }));
                    }
                }
            }
        }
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
                    Ok(entry) if observed::concerns(&entry, &self.logs.server()) => {
                        self.push(observed::audit(&entry));
                    }
                    Ok(_) => {}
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
        self.alert(&settings, &batch.lines).await;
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

impl Writer {
    /// Reads the lines just written against the enabled rules: notes their findings, and sends
    /// the alerts of those that tell the staff.
    async fn alert(&self, settings: &LogsSettings, lines: &[LogLine]) {
        let mut raised = Vec::new();
        for rule in &settings.alerts {
            let candidates: Vec<&LogLine> = lines
                .iter()
                .filter(|line| rule.may_match(&line.channel, line.level))
                .collect();
            let (Some(first), Some(last)) = (candidates.first(), candidates.last()) else {
                continue;
            };
            let words = rule.words();
            let matched: Vec<LogLine> = if words.is_empty() {
                candidates.into_iter().cloned().collect()
            } else {
                let (first, last) = (first.id, last.id);
                match self
                    .logs
                    .inner
                    .logs
                    .read(move |conn| stored::matching(conn, &words, first, last))
                    .await
                {
                    Ok(ids) => candidates
                        .into_iter()
                        .filter(|line| ids.binary_search(&line.id).is_ok())
                        .cloned()
                        .collect(),
                    Err(error) => {
                        warn!(%error, rule = rule.id, "an alert rule could not read the lines");
                        continue;
                    }
                }
            };
            if matched.is_empty() {
                continue;
            }
            if rule.finding {
                for line in &matched {
                    self.logs.inner.supervision.note_log_alert(
                        &rule.name,
                        line.resource.as_deref(),
                        &line.channel,
                        line.at.as_millisecond(),
                    );
                }
            }
            if rule.notify {
                raised.push(RuleMatch {
                    rule: rule.id,
                    name: rule.name.clone(),
                    search: rule.search.clone(),
                    level: rule.level,
                    lines: matched,
                });
            }
        }
        if !raised.is_empty() {
            let _ = self.logs.inner.alerts.send(Arc::new(raised));
        }
    }
}

#[cfg(test)]
mod tests;
