//! The crash knowledge base: the entries shipped inside Observer, the server's own, the findings
//! the staff adds to them, and the files entries travel in. Which crashes an entry explains is
//! read from the drops, whose signatures a viewer sees as the drop pages show them.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use observer_domain::audit::AuditAction;
use observer_domain::crash_knowledge::{
    self as rules, CrashExplanations, CrashFinding, CrashFindingRequest, CrashFindings, CrashKnowledge,
    CrashNote, CrashNoteEdit, CrashNoteFields, CrashNoteOrigin, CrashSubject, KnowledgeFile,
    KnowledgeFileEntry, KnowledgeImportConflict, KnowledgeImportOutcome, KnowledgeImportPreview,
    KnowledgeImportRequest, Landing, SignatureNotes,
};
use observer_domain::drops::{DropPlayer, DropsRange};
use observer_domain::error::{ApiError, ErrorCode};
use observer_domain::permissions::Permissions;
use observer_store::crash_knowledge::{self as stored, NewNote, NoteRow};
use observer_store::{Database, StoreError, players};
use serde_json::json;
use tracing::warn;

use crate::audit::Record;
use crate::{Caller, Clock, Drops, Error};

/// The entries Observer ships, each with the source it was read in.
const SHIPPED: &[u8] = include_bytes!("crash_knowledge/shipped.json");

static SHIPPED_NOTES: LazyLock<Vec<CrashNote>> = LazyLock::new(|| match rules::read_file(SHIPPED) {
    Ok(read) => read
        .entries
        .into_iter()
        .map(|entry| CrashNote {
            id: None,
            key: entry.key,
            origin: CrashNoteOrigin::Shipped,
            note: entry.note,
            author: entry.author,
            written: entry.written,
            edited_by: None,
            edited: entry.updated,
            version: 1,
            findings: 0,
        })
        .collect(),
    Err(problem) => {
        warn!(
            problem = problem.as_str(),
            "the shipped crash knowledge could not be read"
        );
        Vec::new()
    }
});

/// The crash knowledge service. Clones share it.
#[derive(Clone)]
pub struct CrashNotes {
    inner: Arc<Inner>,
}

struct Inner {
    db: Database,
    clock: Clock,
}

impl CrashNotes {
    pub fn new(db: Database, clock: Clock) -> Self {
        Self {
            inner: Arc::new(Inner { db, clock }),
        }
    }

    async fn own(&self) -> Result<Vec<CrashNote>, Error> {
        let rows = self.inner.db.read(stored::notes).await?;
        Ok(rows.into_iter().filter_map(from_row).collect())
    }

    /// The shipped entries and the server's own, the narrowest first.
    pub async fn list(&self) -> Result<CrashKnowledge, Error> {
        let mut notes = SHIPPED_NOTES.clone();
        notes.extend(self.own().await?);
        notes.sort_by(|a, b| {
            b.note
                .matcher
                .narrowness()
                .cmp(&a.note.matcher.narrowness())
                .then_with(|| a.note.title.cmp(&b.note.title))
        });
        Ok(CrashKnowledge { notes })
    }

    pub async fn create(&self, caller: &Caller, note: CrashNoteFields) -> Result<CrashNote, Error> {
        let note = note.checked().map_err(invalid)?;
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(Error::Random)?;
        let key = rules::key_from(bytes);
        let text = serde_json::to_string(&note).map_err(|_| ErrorCode::Internal)?;
        let record = Record::by(caller, AuditAction::CrashNoteCreated)
            .target(&key)
            .details(json!({ "title": note.title }));
        let now = self.inner.clock.now();
        let author = caller.username.clone();
        let id = self
            .inner
            .db
            .write(move |tx| -> Result<i64, Error> {
                if stored::count(tx)? >= i64::try_from(rules::MAX_NOTES).unwrap_or(i64::MAX) {
                    return Err(too_many());
                }
                let id = stored::insert(
                    tx,
                    &NewNote {
                        key: &key,
                        origin: CrashNoteOrigin::Server.as_str(),
                        note: &text,
                        author: &author,
                        written: now,
                        edited_by: None,
                        edited: None,
                    },
                )?;
                record.write(tx, now)?;
                Ok(id)
            })
            .await?;
        self.note(id).await
    }

    async fn note(&self, id: i64) -> Result<CrashNote, Error> {
        let row = self.inner.db.read(move |conn| stored::note(conn, id)).await?;
        row.and_then(from_row)
            .ok_or_else(|| ErrorCode::CrashNoteNotFound.into())
    }

    pub async fn edit(&self, caller: &Caller, id: i64, edit: CrashNoteEdit) -> Result<CrashNote, Error> {
        let note = edit.note.checked().map_err(invalid)?;
        let text = serde_json::to_string(&note).map_err(|_| ErrorCode::Internal)?;
        let now = self.inner.clock.now();
        let by = caller.username.clone();
        let caller = caller.clone();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                let Some(row) = stored::note(tx, id)? else {
                    return Err(ErrorCode::CrashNoteNotFound.into());
                };
                let Some(version) = stored::update(tx, id, edit.version, &text, &by, now)? else {
                    return Err(ApiError::new(ErrorCode::CrashNoteChanged)
                        .with("version", row.version)
                        .into());
                };
                Record::by(&caller, AuditAction::CrashNoteEdited)
                    .target(&row.key)
                    .details(json!({ "title": note.title, "version": version }))
                    .write(tx, now)?;
                Ok(())
            })
            .await?;
        self.note(id).await
    }

    pub async fn delete(&self, caller: &Caller, id: i64) -> Result<(), Error> {
        let now = self.inner.clock.now();
        let caller = caller.clone();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                let Some(key) = stored::delete(tx, id)? else {
                    return Err(ErrorCode::CrashNoteNotFound.into());
                };
                Record::by(&caller, AuditAction::CrashNoteDeleted)
                    .target(key)
                    .write(tx, now)?;
                Ok(())
            })
            .await
    }

    /// An entry's findings; who had the crash only for `PLAYERS_VIEW`, and only while they are a
    /// player of `server`, which keeps its players apart.
    pub async fn findings(&self, server: &str, id: i64, held: Permissions) -> Result<CrashFindings, Error> {
        let server = server.to_owned();
        let (rows, labels) = self
            .inner
            .db
            .read(move |conn| -> Result<_, Error> {
                if stored::note(conn, id)?.is_none() {
                    return Err(ErrorCode::CrashNoteNotFound.into());
                }
                let rows = stored::findings(conn, &server, id)?;
                let ids: Vec<i64> = rows.iter().filter_map(|row| row.player).collect();
                let labels = players::latest_labels(conn, &ids)?;
                Ok((rows, labels))
            })
            .await?;
        let named = held.contains(Permissions::PLAYERS_VIEW);
        Ok(CrashFindings {
            findings: rows
                .into_iter()
                .map(|row| CrashFinding {
                    id: row.id,
                    player: match (named, row.player, row.license) {
                        (true, Some(id), Some(license)) => Some(DropPlayer {
                            id,
                            license,
                            name: row.name,
                            label: labels.get(&id).cloned(),
                        }),
                        _ => None,
                    },
                    text: row.text,
                    by: row.by,
                    at: row.at,
                })
                .collect(),
        })
    }

    /// Adds what the staff found of a player's crash; naming the player needs `PLAYERS_VIEW`, and
    /// the player is one of `server`'s.
    pub async fn add_finding(
        &self,
        caller: &Caller,
        server: &str,
        id: i64,
        finding: CrashFindingRequest,
    ) -> Result<CrashFindings, Error> {
        let finding = finding
            .checked()
            .ok_or_else(|| ApiError::new(ErrorCode::InvalidCrashNote).with("problem", "text"))?;
        if finding.player.is_some() && !caller.permissions.contains(Permissions::PLAYERS_VIEW) {
            return Err(ErrorCode::Forbidden.into());
        }
        let now = self.inner.clock.now();
        let by = caller.username.clone();
        let record = Record::by(caller, AuditAction::CrashFindingAdded);
        let theirs = server.to_owned();
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                let Some(row) = stored::note(tx, id)? else {
                    return Err(ErrorCode::CrashNoteNotFound.into());
                };
                if let Some(player) = finding.player
                    && !stored::player_exists(tx, &theirs, player)?
                {
                    return Err(ErrorCode::PlayerNotFound.into());
                }
                stored::add_finding(tx, id, finding.player, &finding.text, &by, now)?;
                record
                    .target(&row.key)
                    .details(json!({ "player": finding.player }))
                    .write(tx, now)?;
                Ok(())
            })
            .await?;
        self.findings(server, id, caller.permissions).await
    }

    pub async fn delete_finding(
        &self,
        caller: &Caller,
        server: &str,
        id: i64,
        finding: i64,
    ) -> Result<CrashFindings, Error> {
        let now = self.inner.clock.now();
        let record = Record::by(caller, AuditAction::CrashFindingDeleted);
        self.inner
            .db
            .write(move |tx| -> Result<(), Error> {
                let Some(row) = stored::note(tx, id)? else {
                    return Err(ErrorCode::CrashNoteNotFound.into());
                };
                if !stored::delete_finding(tx, id, finding)? {
                    return Err(ErrorCode::NotFound.into());
                }
                record
                    .target(&row.key)
                    .details(json!({ "finding": finding }))
                    .write(tx, now)?;
                Ok(())
            })
            .await?;
        self.findings(server, id, caller.permissions).await
    }

    /// Which entries explain the range's signatures the viewer sees, and how many of the range's
    /// crashes the base explains, counted over every signature.
    pub async fn explain(
        &self,
        drops: &Drops,
        range: DropsRange,
        held: Permissions,
    ) -> Result<CrashExplanations, Error> {
        let notes = self.list().await?.notes;
        let every = drops.every_signature(range).await?;
        let seen: HashSet<i64> = drops
            .signatures(range, held)
            .await?
            .signatures
            .into_iter()
            .filter_map(|entry| entry.signature.map(|_| entry.id))
            .collect();
        let mut explained = 0;
        let mut signatures = Vec::new();
        for entry in &every.signatures {
            let subject = CrashSubject {
                signature: &entry.signature,
                form: entry.form,
                label: entry.label.as_deref(),
                module: entry.module.as_deref(),
                game_build: entry.game_build,
                resource: entry.resource.as_deref(),
            };
            let found = rules::explain(&notes, &subject);
            if found.is_empty() {
                continue;
            }
            explained += entry.drops;
            if seen.contains(&entry.id) {
                signatures.push(SignatureNotes {
                    signature: entry.id,
                    notes: found.into_iter().map(|note| note.key.clone()).collect(),
                });
            }
        }
        Ok(CrashExplanations {
            crashes: every.crashes,
            explained,
            signatures,
        })
    }

    /// The server's own entries as a file: never what the staff found, which names players.
    pub async fn export(&self, caller: &Caller) -> Result<KnowledgeFile, Error> {
        let own = self.own().await?;
        let now = self.inner.clock.now();
        let record =
            Record::by(caller, AuditAction::CrashKnowledgeExported).details(json!({ "entries": own.len() }));
        self.inner
            .db
            .write(move |tx| -> Result<(), StoreError> { record.write(tx, now) })
            .await?;
        Ok(KnowledgeFile {
            format: rules::FILE_FORMAT.to_owned(),
            version: rules::FILE_VERSION,
            exported: Some(now),
            entries: own
                .into_iter()
                .map(|note| KnowledgeFileEntry {
                    key: note.key,
                    author: note.author,
                    written: note.written,
                    updated: note.edited,
                    note: note.note,
                })
                .collect(),
        })
    }

    /// What importing the file would do, without writing anything.
    pub async fn preview(&self, request: &KnowledgeImportRequest) -> Result<KnowledgeImportPreview, Error> {
        let read = read(request)?;
        let own = self.own().await?;
        let mut preview = KnowledgeImportPreview {
            new: Vec::new(),
            same: 0,
            conflicts: Vec::new(),
            skipped: read.skipped,
        };
        for (entry, landing) in read.entries.iter().zip(rules::plan_import(&own, &read.entries)) {
            match landing {
                Landing::New => preview.new.push(entry.clone()),
                Landing::Same => preview.same += 1,
                Landing::Conflict { with } => preview.conflicts.push(KnowledgeImportConflict {
                    theirs: entry.clone(),
                    mine: own[with].clone(),
                }),
            }
        }
        Ok(preview)
    }

    /// Adds the file's new entries, and replaces a conflicting one only when the staff took the
    /// file's: every other conflict keeps the server's own.
    pub async fn import(
        &self,
        caller: &Caller,
        request: KnowledgeImportRequest,
    ) -> Result<KnowledgeImportOutcome, Error> {
        let read = read(&request)?;
        let take: HashSet<String> = request.take.into_iter().collect();
        let now = self.inner.clock.now();
        let record = Record::by(caller, AuditAction::CrashKnowledgeImported);
        self.inner
            .db
            .write(move |tx| -> Result<KnowledgeImportOutcome, Error> {
                let own: Vec<CrashNote> = stored::notes(tx)?.into_iter().filter_map(from_row).collect();
                let landings = rules::plan_import(&own, &read.entries);
                let mut outcome = KnowledgeImportOutcome {
                    added: 0,
                    replaced: 0,
                    kept: 0,
                    same: 0,
                    skipped: u32::try_from(read.skipped.len()).unwrap_or(u32::MAX),
                };
                let mut replaced = HashSet::new();
                let mut count = own.len();
                for (entry, landing) in read.entries.iter().zip(landings) {
                    let text = serde_json::to_string(&entry.note).map_err(|_| ErrorCode::Internal)?;
                    let new = NewNote {
                        key: &entry.key,
                        origin: CrashNoteOrigin::Imported.as_str(),
                        note: &text,
                        author: &entry.author,
                        written: entry.written,
                        edited_by: None,
                        edited: entry.updated,
                    };
                    match landing {
                        Landing::Same => outcome.same += 1,
                        Landing::New => {
                            count += 1;
                            if count > rules::MAX_NOTES {
                                return Err(too_many());
                            }
                            stored::insert(tx, &new)?;
                            outcome.added += 1;
                        }
                        Landing::Conflict { with } => {
                            let Some(id) = own[with].id else {
                                continue;
                            };
                            if take.contains(&entry.key) && replaced.insert(id) {
                                stored::replace(tx, id, &new)?;
                                outcome.replaced += 1;
                            } else {
                                outcome.kept += 1;
                            }
                        }
                    }
                }
                record
                    .details(json!({
                        "added": outcome.added,
                        "replaced": outcome.replaced,
                        "kept": outcome.kept,
                        "same": outcome.same,
                        "skipped": outcome.skipped,
                    }))
                    .write(tx, now)?;
                Ok(outcome)
            })
            .await
    }
}

fn read(request: &KnowledgeImportRequest) -> Result<rules::ReadFile, Error> {
    let bytes = serde_json::to_vec(&request.file).map_err(|_| ErrorCode::Internal)?;
    rules::read_file(&bytes).map_err(|problem| {
        ApiError::new(ErrorCode::InvalidKnowledgeFile)
            .with("problem", problem.as_str())
            .into()
    })
}

fn invalid(problem: rules::CrashNoteProblem) -> Error {
    ApiError::new(ErrorCode::InvalidCrashNote)
        .with("problem", problem.as_str())
        .into()
}

fn too_many() -> Error {
    ApiError::new(ErrorCode::TooManyCrashNotes)
        .with("most", rules::MAX_NOTES)
        .into()
}

/// A stored entry; one whose JSON no longer reads is left out and logged.
fn from_row(row: NoteRow) -> Option<CrashNote> {
    let note = match serde_json::from_str::<CrashNoteFields>(&row.note) {
        Ok(note) => note,
        Err(error) => {
            warn!(%error, id = row.id, "a crash knowledge entry could not be read");
            return None;
        }
    };
    Some(CrashNote {
        id: Some(row.id),
        key: row.key,
        origin: CrashNoteOrigin::from_name(&row.origin).unwrap_or(CrashNoteOrigin::Server),
        note,
        author: row.author,
        written: row.written,
        edited_by: row.edited_by,
        edited: row.edited,
        version: row.version,
        findings: row.findings,
    })
}

#[cfg(test)]
mod tests;
