//! The Logs page's searches the staff keep: each account changes and deletes its own; the owner
//! also deletes one another account shares. A user of the hub keeps none here, and sees those the
//! accounts share.

use observer_domain::audit::AuditAction;
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::logs::{LogSearch, LogSearches, MAX_SAVED_SEARCHES, SaveLogSearch};
use observer_store::logs::searches::{self as stored, SearchRow};
use serde_json::json;

use super::Logs;
use crate::audit::Record;
use crate::{Caller, Error};

fn shown(row: SearchRow, caller: &Caller) -> LogSearch {
    LogSearch {
        id: row.id,
        name: row.name,
        view: row.view,
        shared: row.shared,
        by: row.username,
        mine: caller.local_user() == Some(row.user_id),
        created_at: row.created_at,
    }
}

impl Logs {
    /// The caller's searches, then those the others share.
    pub async fn searches(&self, caller: &Caller) -> Result<LogSearches, Error> {
        let user_id = caller.local_user();
        let rows = self
            .inner
            .db
            .read(move |conn| stored::visible(conn, user_id))
            .await?;
        Ok(LogSearches {
            searches: rows.into_iter().map(|row| shown(row, caller)).collect(),
        })
    }

    pub async fn save_search(&self, caller: &Caller, saved: SaveLogSearch) -> Result<LogSearch, Error> {
        let Some(user_id) = caller.local_user() else {
            return Err(ErrorCode::NotFound.into());
        };
        if !saved.is_valid() {
            return Err(ErrorCode::InvalidLogSearch.into());
        }
        let name = saved.name.trim().to_owned();
        let record = Record::by(caller, AuditAction::LogSearchSaved).target(&name);
        let now = self.inner.clock.now();
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<SearchRow, Error> {
                if stored::kept_by(tx, user_id)? >= MAX_SAVED_SEARCHES {
                    return Err(ApiError::new(ErrorCode::LogSearchesFull)
                        .with("max", MAX_SAVED_SEARCHES)
                        .into());
                }
                let id = stored::insert(tx, user_id, &name, &saved.view, saved.shared, now)?;
                record
                    .details(json!({ "id": id, "shared": saved.shared }))
                    .write(tx, now)?;
                stored::get(tx, id)?.ok_or_else(|| ErrorCode::NotFound.into())
            })
            .await?;
        Ok(shown(row, caller))
    }

    /// Changes one of the caller's own searches.
    pub async fn change_search(
        &self,
        caller: &Caller,
        id: i64,
        saved: SaveLogSearch,
    ) -> Result<LogSearch, Error> {
        if !saved.is_valid() {
            return Err(ErrorCode::InvalidLogSearch.into());
        }
        let name = saved.name.trim().to_owned();
        let user_id = caller.local_user();
        let record = Record::by(caller, AuditAction::LogSearchSaved).target(&name);
        let now = self.inner.clock.now();
        let row = self
            .inner
            .db
            .write(move |tx| -> Result<SearchRow, Error> {
                let found = stored::get(tx, id)?.filter(|row| Some(row.user_id) == user_id);
                if found.is_none() {
                    return Err(ErrorCode::NotFound.into());
                }
                stored::update(tx, id, &name, &saved.view, saved.shared)?;
                record
                    .details(json!({ "id": id, "shared": saved.shared }))
                    .write(tx, now)?;
                stored::get(tx, id)?.ok_or_else(|| ErrorCode::NotFound.into())
            })
            .await?;
        Ok(shown(row, caller))
    }

    /// Deletes one of the caller's searches, or for the owner one another account shares.
    pub async fn delete_search(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let (user_id, owner) = (caller.local_user(), caller.is_owner);
        let record = Record::by(caller, AuditAction::LogSearchDeleted);
        let now = self.inner.clock.now();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                let Some(row) =
                    stored::get(tx, id)?.filter(|row| Some(row.user_id) == user_id || (owner && row.shared))
                else {
                    return Err(ErrorCode::NotFound.into());
                };
                stored::delete(tx, id)?;
                record
                    .target(&row.name)
                    .details(json!({ "id": id, "by": row.username }))
                    .write(tx, now)?;
                Ok(())
            })
            .await
    }
}
