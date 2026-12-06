//! The report on moving the server to FiveM for GTAV Enhanced, over the launch settings' folder and
//! cfg. It reads and writes nothing, FXServer may run, and two asks never read the folder at once:
//! the second waits and reads afresh.

use std::io;
use std::sync::atomic::Ordering;

use observer_domain::edition::Edition;
use observer_domain::readiness::ReadinessReport;
use observer_fxserver::layout::{Flavour, Layout};
use observer_store::{StoreError, artifacts as stored_artifacts, launch};
use observer_tools::enhanced::{self, Input};
use observer_tools::resources;

use super::{Tools, blocking, detached, not_available};
use crate::{Error, Servers};

impl Tools {
    pub async fn readiness(&self) -> Result<ReadinessReport, Error> {
        let tools = self.clone();
        detached(async move {
            let _one = tools.inner.readiness.lock().await;
            let (stored, state) = tools
                .inner
                .db
                .read(|conn| -> Result<_, StoreError> {
                    Ok((
                        launch::get(conn, Servers::DEFAULT)?,
                        stored_artifacts::state(conn, Servers::DEFAULT)?,
                    ))
                })
                .await?;
            let settings = stored
                .ok_or(observer_domain::error::ErrorCode::LaunchNotConfigured)?
                .settings;
            if settings.edition == Edition::Redm {
                return Err(not_available());
            }
            // The build's system resources count as started; a cfx-server build has its own.
            let system_resources = state.selected.map(|build| {
                Layout::new(tools.inner.artifacts.join(build.to_string()), Flavour::HOST).system_resources()
            });
            let stopping = std::sync::Arc::clone(&tools.inner.stopping);
            blocking(move || {
                let folder = std::path::PathBuf::from(&settings.data_path);
                let scan = resources::scan_cfg(&folder, &settings.cfg_file, system_resources.clone()).ok();
                let extra: Vec<(String, String)> = settings
                    .extra_arguments
                    .iter()
                    .map(|argument| (argument.name.clone(), argument.value.clone()))
                    .collect();
                let input = Input {
                    folder: &folder,
                    edition: settings.edition,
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
            .await?
        })
        .await
    }
}
