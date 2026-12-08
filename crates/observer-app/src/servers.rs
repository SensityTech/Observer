use observer_domain::audit::AuditAction;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::launch::{ExtraArgument, LaunchSettings, Platform, StoredLaunch};
use observer_domain::permissions::Permissions;
use observer_domain::server_data::FindingParams;
use observer_domain::servers::{
    MAX_ID_CHARS, MAX_NAME_CHARS, ServerAdd, ServerEntry, ServerList, ServerOrder, ServerRename, valid_id,
    valid_name,
};
use std::sync::Arc;

use observer_fxserver::cfg::OtherEndpoint;
use observer_fxserver::server_data;
use observer_store::{Database, launch, servers};
use serde_json::{Map, Value, json};
use tokio::sync::watch;

use crate::audit::Record;
use crate::{Caller, Clock, Error};

/// The game servers Observer runs: which there are, and how FXServer is launched for each.
#[derive(Clone)]
pub struct Servers {
    db: Database,
    clock: Clock,
    changes: Arc<watch::Sender<()>>,
    registry: Arc<watch::Sender<()>>,
}

impl Servers {
    /// The first server of every Observer, and its only one while the `servers` feature is off.
    pub const DEFAULT: &str = observer_domain::servers::DEFAULT;

    pub fn new(db: Database, clock: Clock) -> Self {
        Self {
            db,
            clock,
            changes: Arc::new(watch::Sender::new(())),
            registry: Arc::new(watch::Sender::new(())),
        }
    }

    /// Every server this Observer runs, in the panel's order: the default one alone unless `all`.
    /// The states and whether the hub runs are the web's to fill, from the services that run.
    pub async fn list(&self, all: bool) -> Result<ServerList, Error> {
        let rows = self.db.read(servers::list).await?;
        Ok(ServerList {
            servers: rows
                .into_iter()
                .filter(|row| all || row.id == Self::DEFAULT)
                .map(|row| ServerEntry {
                    id: row.id,
                    name: row.name,
                    version: row.version,
                    created_at: row.created_at,
                    state: None,
                    permissions: Permissions::NONE,
                })
                .collect(),
            several: all,
            hub: false,
        })
    }

    /// Changes after each server added, renamed, moved or removed.
    pub fn registry_changes(&self) -> watch::Receiver<()> {
        self.registry.subscribe()
    }

    /// Adds a server after the others, audited. Its services start once the registry changed;
    /// its launch settings come from the setup, as the first server's did.
    pub async fn add(&self, caller: &Caller, new: ServerAdd) -> Result<ServerEntry, Error> {
        if !valid_id(&new.id) {
            return Err(ApiError::new(ErrorCode::InvalidServerId)
                .with("max", MAX_ID_CHARS)
                .into());
        }
        if !valid_name(&new.name) {
            return Err(ApiError::new(ErrorCode::InvalidServerName)
                .with("max", MAX_NAME_CHARS)
                .into());
        }
        let record = Record::by(caller, AuditAction::ServerAdded)
            .target(&new.id)
            .details(json!({ "name": new.name }));
        let now = self.clock.now();
        let added = self
            .db
            .write(move |tx| -> Result<_, Error> {
                servers::insert(tx, &new.id, &new.name, now)?.map_err(taken)?;
                record.write(tx, now)?;
                servers::get(tx, &new.id)?.ok_or_else(|| Error::from(ErrorCode::ServerNotFound))
            })
            .await?;
        self.registry.send_replace(());
        Ok(ServerEntry {
            permissions: caller.access.on(Some(&added.id)),
            id: added.id,
            name: added.name,
            version: added.version,
            created_at: added.created_at,
            state: None,
        })
    }

    /// Gives a server another name, audited. `version` must be the one the rename was made from.
    pub async fn rename(&self, caller: &Caller, id: &str, rename: ServerRename) -> Result<(), Error> {
        if !valid_name(&rename.name) {
            return Err(ApiError::new(ErrorCode::InvalidServerName)
                .with("max", MAX_NAME_CHARS)
                .into());
        }
        let record = Record::by(caller, AuditAction::ServerRenamed).target(id);
        let id = id.to_owned();
        let now = self.clock.now();
        let renamed = self
            .db
            .write(move |tx| -> Result<bool, Error> {
                let before = servers::get(tx, &id)?.ok_or(ErrorCode::ServerNotFound)?;
                if before.version != rename.version {
                    return Err(ErrorCode::Conflict.into());
                }
                if before.name == rename.name {
                    return Ok(false);
                }
                servers::rename(tx, &id, &rename.name, rename.version + 1)?.map_err(taken)?;
                record
                    .details(json!({ "before": before.name, "after": rename.name }))
                    .write(tx, now)?;
                Ok(true)
            })
            .await?;
        if renamed {
            self.registry.send_replace(());
        }
        Ok(())
    }

    /// Removes a server and what the state database kept for it alone, audited. The default
    /// server stays; the caller checked that the server's FXServer is stopped.
    pub async fn remove(&self, caller: &Caller, id: &str) -> Result<(), Error> {
        if id == Self::DEFAULT {
            return Err(ErrorCode::DefaultServerKept.into());
        }
        let record = Record::by(caller, AuditAction::ServerRemoved).target(id);
        let id = id.to_owned();
        let now = self.clock.now();
        self.db
            .write(move |tx| -> Result<(), Error> {
                let before = servers::get(tx, &id)?.ok_or(ErrorCode::ServerNotFound)?;
                servers::delete(tx, &id)?;
                record.details(json!({ "name": before.name })).write(tx, now)?;
                Ok(())
            })
            .await?;
        self.registry.send_replace(());
        Ok(())
    }

    /// Puts the servers in another order, audited. `order` names each server once.
    pub async fn reorder(&self, caller: &Caller, order: ServerOrder) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::ServersReordered).details(json!({ "ids": order.ids }));
        let now = self.clock.now();
        let moved = self
            .db
            .write(move |tx| -> Result<bool, Error> {
                let current: Vec<String> = servers::list(tx)?.into_iter().map(|row| row.id).collect();
                let mut asked = order.ids.clone();
                asked.sort();
                let mut known = current.clone();
                known.sort();
                if asked != known {
                    return Err(ErrorCode::Conflict.into());
                }
                if current == order.ids {
                    return Ok(false);
                }
                servers::set_order(tx, &order.ids)?;
                record.write(tx, now)?;
                Ok(true)
            })
            .await?;
        if moved {
            self.registry.send_replace(());
        }
        Ok(())
    }

    /// Changes after each save that changed the launch settings or the selected build.
    pub fn launch_changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    /// Tells whoever follows the launch that the selected build changed.
    pub(crate) fn launch_changed(&self) {
        self.changes.send_replace(());
    }

    /// `None` until the owner first saves them.
    pub async fn launch_settings(&self, server: &str) -> Result<Option<StoredLaunch>, Error> {
        let server = server.to_owned();
        Ok(self.db.read(move |conn| launch::get(conn, &server)).await?)
    }

    /// Stores launch settings that pass every check, audited with what changed. FXServer picks
    /// them up at its next start. `version` must be the one the change was made from, `None`
    /// before the first save. Saving the same settings again changes and audits nothing.
    pub async fn change_launch_settings(
        &self,
        caller: &Caller,
        server: &str,
        settings: LaunchSettings,
        version: Option<i64>,
    ) -> Result<StoredLaunch, Error> {
        follow_rules(&settings)?;
        let others = self.other_endpoints(server).await?;
        if !others.is_empty() {
            let checked = settings.clone();
            let taken = tokio::task::spawn_blocking(move || server_data::endpoint_taken(&checked, others))
                .await
                .map_err(std::io::Error::other)?;
            if let Some(taken) = taken {
                return Err(endpoint_taken(taken.params).into());
            }
        }
        self.save_launch(caller, server, settings, version, false).await
    }

    /// The endpoints the cfgs of the other servers add, read where their saved launch settings
    /// say: a server whose cfg cannot be read adds none.
    pub(crate) async fn other_endpoints(&self, server: &str) -> Result<Vec<OtherEndpoint>, Error> {
        let server = server.to_owned();
        let others = self
            .db
            .read(move |conn| -> Result<_, Error> {
                let mut others = Vec::new();
                for row in servers::list(conn)? {
                    if row.id == server {
                        continue;
                    }
                    if let Some(stored) = launch::get(conn, &row.id)? {
                        others.push((row.name, stored.settings));
                    }
                }
                Ok(others)
            })
            .await?;
        if others.is_empty() {
            return Ok(Vec::new());
        }
        let endpoints = tokio::task::spawn_blocking(move || {
            others
                .into_iter()
                .flat_map(|(name, settings)| {
                    server_data::endpoints(&settings)
                        .into_iter()
                        .map(move |(protocol, address)| OtherEndpoint {
                            protocol,
                            address,
                            server: name.clone(),
                        })
                })
                .collect()
        })
        .await
        .map_err(std::io::Error::other)?;
        Ok(endpoints)
    }

    /// [`Servers::change_launch_settings`] for the server setup, which checked the folder and its
    /// cfg first: the audit entry says so.
    pub(crate) async fn save_from_setup(
        &self,
        caller: &Caller,
        server: &str,
        settings: LaunchSettings,
        version: Option<i64>,
    ) -> Result<StoredLaunch, Error> {
        self.save_launch(caller, server, settings, version, true).await
    }

    async fn save_launch(
        &self,
        caller: &Caller,
        server: &str,
        settings: LaunchSettings,
        version: Option<i64>,
        setup: bool,
    ) -> Result<StoredLaunch, Error> {
        follow_rules(&settings)?;
        let record = Record::by(caller, AuditAction::LaunchSettingsChanged).target(server);
        let server = server.to_owned();
        let now = self.clock.now();
        let saved = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let before = launch::get(tx, &server)?;
                if before.as_ref().map(|before| before.version) != version {
                    return Err(ErrorCode::Conflict.into());
                }
                if let Some(same) = before.as_ref().filter(|before| before.settings == settings) {
                    return Ok(same.clone());
                }
                if !setup
                    && let Some(before) = &before
                    && before.settings.edition != settings.edition
                {
                    return Err(ErrorCode::EditionInSetupOnly.into());
                }
                let stored = StoredLaunch {
                    settings,
                    version: version.map_or(1, |version| version + 1),
                    legacy_build_path: before
                        .as_ref()
                        .and_then(|before| before.legacy_build_path.clone()),
                };
                launch::save(tx, &server, &stored, now)?;
                let old = before.as_ref().map(|before| &before.settings);
                let mut details = changes(old, &stored.settings);
                if setup && let Value::Object(fields) = &mut details {
                    fields.insert("setup".to_owned(), Value::Bool(true));
                }
                record.details(details).write(tx, now)?;
                Ok(stored)
            })
            .await?;
        self.changes.send_replace(());
        Ok(saved)
    }
}

/// The refusal of an endpoint another server adds, from the finding that says so.
pub(crate) fn endpoint_taken(params: FindingParams) -> ApiError {
    ApiError::new(ErrorCode::EndpointTaken)
        .with("server", params.server.unwrap_or_default())
        .with(
            "protocol",
            serde_json::to_value(params.protocol).unwrap_or_default(),
        )
        .with("address", params.address.unwrap_or_default())
}

fn taken(taken: servers::Taken) -> Error {
    match taken {
        servers::Taken::Id => ErrorCode::ServerIdTaken.into(),
        servers::Taken::Name => ErrorCode::ServerNameTaken.into(),
    }
}

/// Refuses settings the rules in force on this host refuse, naming each issue.
pub(crate) fn follow_rules(settings: &LaunchSettings) -> Result<(), Error> {
    let issues = settings.issues(Platform::host());
    if issues.is_empty() {
        return Ok(());
    }
    Err(ApiError::new(ErrorCode::InvalidLaunchSettings)
        .with("issues", serde_json::to_value(issues).unwrap_or_default())
        .into())
}

/// The settings whose values anyone reading the log may see. Only the owner reads the others,
/// and an argument may well hold a token: the log only says they changed.
const SHOWN: [&str; 7] = [
    "edition",
    "onesync",
    "autoStart",
    "txadminEvents",
    "hangDetection",
    "hangTimeoutSeconds",
    "stopHoldSeconds",
];

/// Each setting that differs: its value before and after for the shown ones, `true` for a hidden
/// one, and the names of the arguments set or removed. Before the first save, every setting was
/// null.
fn changes(before: Option<&LaunchSettings>, after: &LaunchSettings) -> Value {
    let fields = |settings: Option<&LaunchSettings>| match settings.map(serde_json::to_value) {
        Some(Ok(Value::Object(fields))) => fields,
        _ => Map::new(),
    };
    let old_fields = fields(before);
    let changed = fields(Some(after))
        .into_iter()
        .filter_map(|(name, value)| {
            let old = old_fields.get(&name).cloned().unwrap_or(Value::Null);
            if old == value {
                return None;
            }
            let change = match name.as_str() {
                "extraArguments" => arguments(
                    before.map_or(&[], |before| &before.extra_arguments),
                    &after.extra_arguments,
                )?,
                shown if SHOWN.contains(&shown) => json!({ "before": old, "after": value }),
                _ => Value::Bool(true),
            };
            Some((name, change))
        })
        .collect();
    Value::Object(changed)
}

/// The names of the arguments added or given another value, and of those gone. `None` when the
/// list is the same.
fn arguments(before: &[ExtraArgument], after: &[ExtraArgument]) -> Option<Value> {
    if before == after {
        return None;
    }
    let set: Vec<&str> = after
        .iter()
        .filter(|argument| !before.contains(argument))
        .map(|argument| argument.name.as_str())
        .collect();
    let removed: Vec<&str> = before
        .iter()
        .filter(|old| !after.iter().any(|new| new.name == old.name))
        .map(|old| old.name.as_str())
        .collect();
    Some(json!({ "set": set, "removed": removed }))
}
