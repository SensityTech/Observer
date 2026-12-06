//! The statistics: a sample of FXServer, the host and Observer at the end of every five-second
//! slot, kept in the metrics database with its aggregates, and sent live to the dashboards.

mod insights;
pub(crate) mod runs;
mod sampler;
mod starts;
mod upkeep;

use std::path::PathBuf;
use std::sync::Arc;

use jiff::tz::TimeZone;
use observer_domain::drops::DropsRange;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::metrics::{
    LiveSample, MetricsSeries, Range, RunGrowth, Series, StartComparison, StartHistory, ThreadShares,
};
use observer_domain::settings::StatisticsKept;
use observer_domain::statistics::{FrameDistribution, PlayerHours, RunMemory, Timeline, TimelineEvent};
use observer_store::MetricsDatabase;
use observer_store::metrics::series::Window;
use observer_store::metrics::{
    growth, rollups, runs as stored_runs, series, starts as stored_starts, threads,
};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::{Clock, Error, Supervision};

/// Live samples a socket may fall behind by before it is told to start over.
const LIVE_SAMPLES: usize = 16;

pub struct MetricsSetup {
    pub path: PathBuf,
    pub clock: Clock,
}

/// What the sampler measures besides the supervisor's server.
pub struct Sources {
    pub supervision: Supervision,
    /// The open live sockets.
    pub sockets: watch::Receiver<usize>,
    /// Observer's data folder, whose volume the host's disk figures are about.
    pub data_dir: PathBuf,
    pub databases: DatabaseFiles,
}

/// The database files whose size the statistics follow, each with its write-ahead log.
pub struct DatabaseFiles {
    pub state: PathBuf,
    pub metrics: PathBuf,
}

/// The statistics service. Clones share it.
#[derive(Clone)]
pub struct Metrics {
    inner: Arc<Inner>,
}

struct Inner {
    db: MetricsDatabase,
    clock: Clock,
    /// When this service started, in Unix milliseconds: runs are numbered from it.
    started_ms: i64,
    latest: watch::Sender<Option<LiveSample>>,
    live: broadcast::Sender<LiveSample>,
}

/// The sampler and the upkeep, until [`Sampling::close`].
pub struct Sampling {
    stop: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
}

impl Sampling {
    pub async fn close(self) {
        self.stop.cancel();
        for task in self.tasks {
            if let Err(error) = task.await {
                warn!(%error, "a statistics task failed");
            }
        }
    }
}

impl Metrics {
    /// Opens the metrics database, and ends the runs an earlier Observer could not.
    pub async fn open(setup: MetricsSetup) -> Result<Self, Error> {
        let db = MetricsDatabase::open(setup.path).await?;
        let lost = db.write(stored_runs::close_lost).await?;
        if lost > 0 {
            info!(lost, "runs left open by an earlier Observer were closed");
        }
        Ok(Self {
            inner: Arc::new(Inner {
                db,
                started_ms: setup.clock.now().as_millisecond(),
                clock: setup.clock,
                latest: watch::channel(None).0,
                live: broadcast::channel(LIVE_SAMPLES).0,
            }),
        })
    }

    /// Starts sampling and the database upkeep.
    pub fn start(&self, sources: Sources) -> Sampling {
        let stop = CancellationToken::new();
        let sampler = sampler::Sampler::new(self.clone(), sources);
        let tasks = vec![
            tokio::spawn(sampler.run(stop.clone())),
            tokio::spawn(upkeep::run(
                self.inner.db.clone(),
                self.inner.clock.clone(),
                stop.clone(),
            )),
        ];
        Sampling { stop, tasks }
    }

    /// The range ending now, on its fixed grid.
    pub async fn series(&self, range: Range, wanted: &[Series]) -> Result<MetricsSeries, Error> {
        let now = self.inner.clock.now().as_second();
        let wanted = wanted.to_vec();
        Ok(self
            .inner
            .db
            .read(move |conn| series::read(conn, range, &wanted, now))
            .await?)
    }

    /// The timeline from `from` to `to` (Unix seconds) in at most `points` buckets, at the finest
    /// step the tables kept for it allow.
    pub async fn timeline(
        &self,
        from: i64,
        to: i64,
        points: u32,
        wanted: &[Series],
    ) -> Result<Timeline, Error> {
        let now = self.inner.clock.now().as_second();
        let window = Window::plan(from, to, points, now).ok_or_else(|| {
            Error::from(
                ApiError::new(ErrorCode::InvalidRequest)
                    .with("from", from)
                    .with("to", to),
            )
        })?;
        let wanted = wanted.to_vec();
        Ok(self
            .inner
            .db
            .read(move |conn| series::timeline(conn, &window, &wanted))
            .await?)
    }

    /// svMain's frames over the range, against the range before it.
    pub async fn frames(&self, range: DropsRange) -> Result<FrameDistribution, Error> {
        let now = self.inner.clock.now().as_second();
        Ok(self
            .inner
            .db
            .read(move |conn| insights::frames(conn, range, now))
            .await?)
    }

    /// Players on average by day and hour of the 4 weeks before, in `zone`.
    pub async fn hours(&self, zone: TimeZone) -> Result<PlayerHours, Error> {
        let now = self.inner.clock.now().as_second();
        Ok(self
            .inner
            .db
            .read(move |conn| insights::hours(conn, &zone, now))
            .await?)
    }

    /// FXServer's memory run after run over the range.
    pub async fn runs(&self, range: DropsRange) -> Result<RunMemory, Error> {
        let now = self.inner.clock.now().as_second();
        Ok(self
            .inner
            .db
            .read(move |conn| insights::runs(conn, range, now))
            .await?)
    }

    /// The starts whose times are kept, newest first.
    pub async fn starts(&self) -> Result<StartHistory, Error> {
        let starts = self.inner.db.read(stored_starts::list).await?;
        Ok(StartHistory {
            starts: starts.into_iter().map(starts::summary).collect(),
        })
    }

    /// Start `id`'s resources set beside those of `against`, or of the start before it.
    pub async fn start_times(&self, id: i64, against: Option<i64>) -> Result<StartComparison, Error> {
        let found = self
            .inner
            .db
            .read(move |conn| -> Result<_, Error> {
                let Some(start) = stored_starts::find(conn, id)? else {
                    return Ok(None);
                };
                let times = stored_starts::times(conn, id)?;
                let other = match against {
                    Some(other) => Some(other),
                    None => stored_starts::previous(conn, id)?,
                };
                let other = match other {
                    Some(other) => match stored_starts::find(conn, other)? {
                        Some(found) => Some((found, stored_starts::times(conn, other)?)),
                        None if against.is_some() => return Ok(None),
                        None => None,
                    },
                    None => None,
                };
                Ok(Some((start, times, other)))
            })
            .await?;
        let (start, times, other) = found.ok_or(ErrorCode::NotFound)?;
        Ok(starts::compare(
            starts::summary(start),
            times,
            other.map(|(found, times)| (starts::summary(found), times)),
        ))
    }

    /// The runs' starts, restarts, stops and crashes from `from_ms` to before `to_ms`.
    pub(crate) async fn run_events(&self, from_ms: i64, to_ms: i64) -> Result<Vec<TimelineEvent>, Error> {
        Ok(self
            .inner
            .db
            .read(move |conn| insights::run_events(conn, from_ms, to_ms))
            .await?)
    }

    /// CPU per thread name of FXServer's main process over the last hour.
    pub async fn threads(&self) -> Result<ThreadShares, Error> {
        let now = self.inner.clock.now().as_second();
        Ok(self.inner.db.read(move |conn| threads::read(conn, now)).await?)
    }

    /// How FXServer's memory and handles grew over the run under way, if one is.
    pub async fn growth(&self) -> Result<Option<RunGrowth>, Error> {
        let now = self.inner.clock.now().as_second();
        let observer_started = self.inner.started_ms;
        Ok(self
            .inner
            .db
            .read(move |conn| growth::read(conn, observer_started, now))
            .await?)
    }

    pub(crate) fn database(&self) -> &MetricsDatabase {
        &self.inner.db
    }

    /// When this service started: runs are numbered from it.
    pub(crate) fn observer_started(&self) -> i64 {
        self.inner.started_ms
    }

    /// The newest sample, and the ones that follow it.
    pub fn live(&self) -> (Option<LiveSample>, broadcast::Receiver<LiveSample>) {
        let next = self.inner.live.subscribe();
        (self.inner.latest.borrow().clone(), next)
    }

    /// How long the samples and the minute aggregates stay, which the Settings page shows.
    pub fn kept() -> StatisticsKept {
        let seconds =
            |kept: i64| u32::try_from(kept).expect("a retention of days fits in 32 bits of seconds");
        StatisticsKept {
            samples: seconds(rollups::RAW_KEPT),
            minutes: seconds(rollups::MINUTES_KEPT),
        }
    }

    /// Closes the database for every clone, once the sampling is closed.
    pub async fn close(self) -> Result<(), Error> {
        Ok(self.inner.db.clone().close().await?)
    }

    fn publish(&self, sample: LiveSample) {
        self.inner.latest.send_replace(Some(sample.clone()));
        let _ = self.inner.live.send(sample);
    }
}
