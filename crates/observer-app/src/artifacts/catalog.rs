//! The catalog as the panel, the servers' builds and the build archive read it: one fetch at a
//! time, answered from memory while it is fresh, and the downloadable builds it lists remembered as
//! seen. One for all of Observer, so that the hourly looks of the servers and of the archive share
//! their answers.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use observer_artifacts::catalog::{
    Availability, Catalog, CatalogBuild, Failure, Listing, SeenBuild, Support,
};
use observer_artifacts::{Branch, Platform};
use observer_domain::artifacts::BuildPlatform;
use observer_domain::edition::ServerProgram;
use observer_domain::error::ErrorCode;
use observer_store::Database;
use observer_store::artifacts as stored;
use tokio::sync::Mutex as AsyncMutex;
use tracing::warn;

use crate::{Clock, Error};

/// How long a listing is answered from memory.
const FRESH_FOR: Duration = Duration::from_mins(10);
/// How old a listing must be before a refresh fetches again.
const REFRESH_AFTER: Duration = Duration::from_secs(30);
/// The listings kept, one per program and set of branches.
const LISTINGS: usize = 8;

/// The catalog of Observer's builds. Clones share it.
#[derive(Clone)]
pub struct BuildCatalog(Arc<CatalogCache>);

impl BuildCatalog {
    pub fn new(catalog: Catalog, db: Database, clock: Clock) -> Self {
        Self(Arc::new(CatalogCache {
            catalog,
            db,
            clock,
            fetching: AsyncMutex::new(()),
            latest: Mutex::new(Vec::new()),
        }))
    }

    /// The last listing of `program`'s builds for these branches, whatever its age.
    pub(crate) fn latest(&self, program: ServerProgram, branches: &[String]) -> Option<Arc<Fetched>> {
        self.0.latest(program, branches)
    }

    /// A listing of `program`'s builds younger than ten minutes for these branches, or a new one.
    /// `refresh` fetches again once the last listing is thirty seconds old.
    pub(crate) async fn listing(
        &self,
        program: ServerProgram,
        branches: &[String],
        refresh: bool,
    ) -> Result<Arc<Fetched>, Error> {
        self.0.listing(program, branches, refresh).await
    }
}

struct CatalogCache {
    catalog: Catalog,
    db: Database,
    clock: Clock,
    /// Held during a fetch, so that requests arriving meanwhile get its answer.
    fetching: AsyncMutex<()>,
    /// The newest last.
    latest: Mutex<Vec<Arc<Fetched>>>,
}

pub(crate) struct Fetched {
    pub listing: Listing,
    pub at: Instant,
    /// When it was fetched, as the panel shows it.
    pub taken_at: Timestamp,
    pub program: ServerProgram,
    /// The test branches it was fetched with.
    pub branches: Vec<String>,
}

impl Fetched {
    /// Past its end of life by the support policy, when the catalog knows the build.
    pub fn end_of_life(&self, build: u32, now: Timestamp) -> bool {
        self.listing
            .find(build)
            .is_some_and(|entry| entry.support(now) == Support::EndOfLife)
    }

    pub fn reinstallable(&self, build: u32) -> bool {
        self.listing
            .find(build)
            .is_some_and(|entry| matches!(entry.availability, Availability::Downloadable { .. }))
    }
}

impl CatalogCache {
    fn latest(&self, program: ServerProgram, branches: &[String]) -> Option<Arc<Fetched>> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .rev()
            .find(|fetched| fetched.program == program && fetched.branches == branches)
            .cloned()
    }

    async fn listing(
        &self,
        program: ServerProgram,
        branches: &[String],
        refresh: bool,
    ) -> Result<Arc<Fetched>, Error> {
        let _one = self.fetching.lock().await;
        if let Some(current) = self.latest(program, branches) {
            let age = current.at.elapsed();
            let limit = if refresh { REFRESH_AFTER } else { FRESH_FOR };
            if age < limit {
                return Ok(current);
            }
        }
        let platform = BuildPlatform::host();
        let rows = self
            .db
            .read(move |conn| stored::seen(conn, program, platform))
            .await?;
        let seen: Vec<SeenBuild> = rows.iter().filter_map(parse_seen).collect();
        let parsed: Vec<Branch> = branches.iter().filter_map(|name| name.parse().ok()).collect();
        let listing = self
            .catalog
            .list(program, Platform::host(), &parsed, &seen)
            .await
            .map_err(|error| {
                warn!(%error, "the catalog has no source to list builds from");
                Error::from(match Failure::of(&error) {
                    Failure::Unreadable => ErrorCode::CatalogUnreadable,
                    Failure::Unreachable | Failure::Status(_) => ErrorCode::CatalogUnavailable,
                })
            })?;
        let now = self.clock.now();
        let listed: Vec<stored::SeenBuild> = listing
            .builds
            .iter()
            .filter(|entry| entry.listed)
            .filter_map(CatalogBuild::seen)
            .map(|seen| stored::SeenBuild {
                build: seen.build,
                commit: seen.commit.map(|commit| commit.to_string()),
                branch: seen.branch.as_ref().map(ToString::to_string),
                url: seen.url.to_string(),
                published_at: seen.published_at,
                size: seen.size,
            })
            .collect();
        if let Err(error) = self
            .db
            .write(move |tx| stored::remember_seen(tx, program, platform, &listed, now))
            .await
        {
            warn!(%error, "cannot remember the builds the catalog listed");
        }
        let fetched = Arc::new(Fetched {
            listing,
            at: Instant::now(),
            taken_at: now,
            program,
            branches: branches.to_vec(),
        });
        let mut latest = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
        latest.retain(|kept| kept.program != program || kept.branches != branches);
        latest.push(Arc::clone(&fetched));
        if latest.len() > LISTINGS {
            latest.remove(0);
        }
        drop(latest);
        Ok(fetched)
    }
}

/// A stored build, as the catalog takes it; one the store kept in a shape this Observer refuses
/// is left out.
fn parse_seen(row: &stored::SeenBuild) -> Option<SeenBuild> {
    Some(SeenBuild {
        build: row.build,
        commit: match &row.commit {
            Some(commit) => Some(commit.parse().ok()?),
            None => None,
        },
        branch: match &row.branch {
            Some(branch) => Some(branch.parse().ok()?),
            None => None,
        },
        url: row.url.parse().ok()?,
        published_at: row.published_at,
        size: row.size,
    })
}

#[cfg(test)]
mod tests {
    use observer_artifacts::catalog::Source;
    use observer_store::scratch::Scratch;

    use super::*;

    #[tokio::test]
    async fn a_catalog_cfx_re_answered_in_a_shape_observer_does_not_read_is_not_said_to_be_down() {
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-12-06T12:00:00Z".parse().unwrap());
        let cache = BuildCatalog::new(Catalog::fixed(Err(Source::DocsPage)), db, clock);

        let Err(error) = cache.listing(ServerProgram::FxServer, &[], false).await else {
            panic!("a catalog without an answer lists nothing");
        };

        assert_eq!(error.code(), Some(ErrorCode::CatalogUnreadable));
    }
}
