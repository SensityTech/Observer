//! A new server for the setup: the check of the folder Observer would write it in, then the
//! writing, the owner's, password given again. Observer writes it only in a folder that was empty
//! or missing, never in its own folders, and the licence key only in the cfg.

use std::path::PathBuf;

use observer_domain::audit::AuditAction;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::launch::{self, Platform};
use observer_domain::server_data::{FolderReport, NewServer, NewServerCheck, NewServerReport};
use observer_fxserver::new_server::{self, CreateError};
use observer_fxserver::{cfg, server_data};
use serde_json::json;

use super::Supervision;
use super::setup::blocking;
use crate::audit::Record;
use crate::{Caller, Error, OwnPaths};

impl Supervision {
    /// Whether Observer can write a new server in a folder, its players connecting on a port. Who
    /// holds the port is read only while FXServer, which may hold it, is stopped. It changes
    /// nothing.
    pub async fn check_new_server(&self, check: NewServerCheck) -> Result<NewServerReport, Error> {
        let own = self.own_folders();
        let panel = Some(self.inner.panel);
        let probe = self.inner.supervisor.status().borrow().pid.is_none();
        blocking(move || new_server::check(&check.data_path, check.port, &own, panel, probe)).await
    }

    /// Writes a new server in the folder: its cfg, with the licence key, and Observer's example
    /// resource. Answers the folder's check, as the setup goes on with it. The key goes nowhere
    /// else: not in the audit log, not in a log.
    pub async fn create_server(&self, caller: &Caller, server: NewServer) -> Result<FolderReport, Error> {
        if !cfg::licence_usable(&server.licence_key) {
            return Err(ErrorCode::InvalidLicenceKey.into());
        }
        let refused = ApiError::new(ErrorCode::NewServerRefused);
        if !new_server::max_clients_allowed(server.max_clients) {
            return Err(refused.with("maxClients", json!(server.max_clients)).into());
        }
        if let Some(problem) = new_server::port_problem(server.port, Some(self.inner.panel)) {
            return Err(refused
                .with("port", serde_json::to_value(problem).unwrap_or_default())
                .into());
        }
        let own = self.own_folders();
        let files = new_server::files(
            server.edition,
            server.port,
            server.max_clients,
            &server.licence_key,
        );
        let path = server.data_path.clone();
        match blocking(move || new_server::create(&path, &own, &files)).await? {
            Ok(()) => {}
            Err(CreateError::Refused(problem)) => {
                let path_problem = launch::folder_problem(&server.data_path, Platform::host());
                return Err(refused
                    .with("folder", serde_json::to_value(problem).unwrap_or_default())
                    .with(
                        "pathProblem",
                        serde_json::to_value(path_problem).unwrap_or_default(),
                    )
                    .into());
            }
            Err(CreateError::Io(error)) => return Err(error.into()),
        }
        let record = Record::by(caller, AuditAction::ServerCreated)
            .target(server.data_path.clone())
            .details(json!({
                "edition": server.edition,
                "port": server.port,
                "maxClients": server.max_clients,
            }));
        self.audit(record).await?;
        let observer = self.inner.data_dir.clone();
        blocking(move || server_data::check_folder(&server.data_path, &observer)).await
    }

    fn own_folders(&self) -> Vec<PathBuf> {
        OwnPaths::folders(&self.inner.data_dir).paths().to_vec()
    }
}
