//! The report on moving the server to FiveM for GTAV Enhanced, over the launch settings' folder and
//! cfg. It reads and writes nothing, FXServer may run, and two asks never read the folder at once:
//! the second waits and reads afresh.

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
use crate::{Error, Servers};

impl Tools {
    pub async fn readiness(&self) -> Result<ReadinessReport, Error> {
        let tools = self.clone();
        detached(async move {
            let _one = tools.inner.readiness.lock().await;
            let settings = tools
                .inner
                .db
                .read(|conn| launch::get(conn, Servers::DEFAULT))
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
            blocking(move || {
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
            .await?
        })
        .await
    }
}
