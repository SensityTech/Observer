//! The report on moving the server to FiveM for GTAV Enhanced, over the launch settings' folder and
//! cfg. It reads and writes nothing, FXServer may run, and two asks never read the folder at once:
//! the second waits and reads afresh. The latest report is kept in memory until Observer stops.

use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use observer_domain::edition::Edition;
use observer_domain::error::ErrorCode;
use observer_domain::readiness::ReadinessReport;
use observer_store::launch;
use observer_tools::enhanced::{self, Input};
use observer_tools::resources;

use super::{Target, Tools, blocking, detached, not_available};
use crate::Error;

impl Tools {
    /// The latest report since Observer started, if one was read.
    pub fn last_readiness(&self) -> Option<ReadinessReport> {
        self.inner
            .readiness
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Reads the server folder afresh, and keeps the report.
    pub async fn readiness(&self) -> Result<ReadinessReport, Error> {
        let tools = self.clone();
        detached(async move {
            let _one = tools.inner.reading.lock().await;
            let server = tools.server();
            let settings = tools
                .inner
                .db
                .read(move |conn| launch::get(conn, &server))
                .await?
                .ok_or(ErrorCode::LaunchNotConfigured)?
                .settings;
            if settings.edition == Edition::Redm {
                return Err(not_available());
            }
            let Target::Cfg {
                folder,
                edition,
                cfg_file,
                system_resources,
            } = tools.launch_target().await?
            else {
                return Err(ErrorCode::LaunchNotConfigured.into());
            };
            let stopping = Arc::clone(&tools.inner.stopping);
            let report = blocking(move || {
                let scan = resources::scan_cfg(&folder, &cfg_file, edition, system_resources.clone()).ok();
                let extra: Vec<(String, String)> = settings
                    .extra_arguments
                    .iter()
                    .map(|argument| (argument.name.clone(), argument.value.clone()))
                    .collect();
                let input = Input {
                    folder: &folder,
                    edition,
                    cfg: scan.as_ref(),
                    system_resources: system_resources.as_deref(),
                    onesync: Some(settings.onesync),
                    extra_arguments: &extra,
                };
                enhanced::report(&input, &stopping).map_err(|error| match error {
                    resources::Error::Cancelled if stopping.load(Ordering::Relaxed) => {
                        Error::Io(io::Error::other("Observer is stopping"))
                    }
                    error => Error::Io(io::Error::other(error.to_string())),
                })
            })
            .await??;
            *tools
                .inner
                .readiness
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(report.clone());
            Ok(report)
        })
        .await
    }
}
