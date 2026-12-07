use observer_domain::crash_knowledge::{CrashConfidence, CrashMatch};
use observer_domain::permissions::Permissions as P;

use super::*;
use crate::tests::{Lab, code};

fn fields(module: &str, cause: &str) -> CrashNoteFields {
    CrashNoteFields {
        matcher: CrashMatch {
            module: Some(module.to_owned()),
            ..CrashMatch::default()
        },
        title: format!("{module} crashes"),
        cause: cause.to_owned(),
        player_fix: String::new(),
        server_fix: String::new(),
        resource: None,
        links: Vec::new(),
        confidence: CrashConfidence::Suspected,
    }
}

fn import(file: &KnowledgeFile, take: &[&str]) -> KnowledgeImportRequest {
    KnowledgeImportRequest {
        file: serde_json::to_value(file).unwrap(),
        take: take.iter().map(|&key| key.to_owned()).collect(),
    }
}

#[test]
fn the_shipped_base_reads_whole_and_cites_a_source_for_every_entry() {
    let read = rules::read_file(SHIPPED).unwrap();
    assert_eq!(read.skipped, []);
    for entry in &read.entries {
        assert!(!entry.note.links.is_empty(), "{}", entry.note.title);
    }
}

#[tokio::test]
async fn an_edit_made_from_an_older_version_is_refused_and_every_change_is_audited() {
    let lab = Lab::new().await;
    let owner = lab.caller(&lab.owner().await).await;
    let notes = CrashNotes::new(lab.db.clone(), lab.clock.clone());
    let note = notes
        .create(&owner, fields("GTA5.exe", "Old driver."))
        .await
        .unwrap();
    let id = note.id.unwrap();
    assert_eq!(note.author, "ada");
    let edited = notes
        .edit(
            &owner,
            id,
            CrashNoteEdit {
                version: 1,
                note: fields("GTA5.exe", "Old GPU driver."),
            },
        )
        .await
        .unwrap();
    assert_eq!(edited.version, 2);
    let stale = notes
        .edit(
            &owner,
            id,
            CrashNoteEdit {
                version: 1,
                note: fields("GTA5.exe", "Something else."),
            },
        )
        .await;
    assert_eq!(code(stale), ErrorCode::CrashNoteChanged);
    let bad = notes.create(&owner, fields("a b", "x")).await;
    assert_eq!(code(bad), ErrorCode::InvalidCrashNote);
    notes.delete(&owner, id).await.unwrap();
    assert_eq!(lab.entries(AuditAction::CrashNoteCreated).await.len(), 1);
    assert_eq!(lab.entries(AuditAction::CrashNoteEdited).await.len(), 1);
    assert_eq!(lab.entries(AuditAction::CrashNoteDeleted).await.len(), 1);
}

#[tokio::test]
async fn naming_a_player_in_a_finding_needs_to_see_players() {
    let lab = Lab::new().await;
    let browser = lab.owner().await;
    let owner = lab.caller(&browser).await;
    let writer = lab.user(&browser, "grace", P::CRASH_NOTES_WRITE).await;
    let writer = lab.caller(&writer).await;
    let notes = CrashNotes::new(lab.db.clone(), lab.clock.clone());
    let id = notes
        .create(&writer, fields("GTA5.exe", "Old driver."))
        .await
        .unwrap()
        .id
        .unwrap();
    let named = notes
        .add_finding(
            &writer,
            "default",
            id,
            CrashFindingRequest {
                player: Some(1),
                text: "Updated the driver, fixed.".to_owned(),
            },
        )
        .await;
    assert_eq!(code(named), ErrorCode::Forbidden);
    let missing = notes
        .add_finding(
            &owner,
            "default",
            id,
            CrashFindingRequest {
                player: Some(99),
                text: "Updated the driver, fixed.".to_owned(),
            },
        )
        .await;
    assert_eq!(code(missing), ErrorCode::PlayerNotFound);
    let found = notes
        .add_finding(
            &writer,
            "default",
            id,
            CrashFindingRequest {
                player: None,
                text: "  Updated the driver, fixed.  ".to_owned(),
            },
        )
        .await
        .unwrap();
    assert_eq!(found.findings[0].text, "Updated the driver, fixed.");
    assert_eq!(found.findings[0].by, "grace");
    assert_eq!(notes.list().await.unwrap().notes[0].findings, 1);
}

#[tokio::test]
async fn an_import_adds_what_is_new_and_replaces_a_conflict_only_when_taken() {
    let lab = Lab::new().await;
    let owner = lab.caller(&lab.owner().await).await;
    let here = CrashNotes::new(lab.db.clone(), lab.clock.clone());
    here.create(&owner, fields("GTA5.exe", "Ours.")).await.unwrap();

    let other_lab = Lab::new().await;
    let other_owner = other_lab.caller(&other_lab.owner().await).await;
    let there = CrashNotes::new(other_lab.db.clone(), other_lab.clock.clone());
    there
        .create(&other_owner, fields("GTA5.exe", "Theirs."))
        .await
        .unwrap();
    let new = there
        .create(&other_owner, fields("gta-streaming-five.dll", "Streaming."))
        .await
        .unwrap();
    let file = there.export(&other_owner).await.unwrap();
    assert_eq!(file.entries.len(), 2);

    let preview = here.preview(&import(&file, &[])).await.unwrap();
    assert_eq!(preview.new.len(), 1);
    assert_eq!(preview.conflicts.len(), 1);
    assert_eq!(preview.conflicts[0].mine.note.cause, "Ours.");
    assert_eq!(preview.conflicts[0].theirs.note.cause, "Theirs.");

    let kept = here.import(&owner, import(&file, &[])).await.unwrap();
    assert_eq!((kept.added, kept.kept, kept.replaced), (1, 1, 0));
    let causes: Vec<String> = here
        .list()
        .await
        .unwrap()
        .notes
        .into_iter()
        .map(|n| n.note.cause)
        .collect();
    assert!(causes.contains(&"Ours.".to_owned()));

    let theirs = preview.conflicts[0].theirs.key.clone();
    let taken = here.import(&owner, import(&file, &[&theirs])).await.unwrap();
    assert_eq!((taken.added, taken.same, taken.replaced), (0, 1, 1));
    let list = here.list().await.unwrap().notes;
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|note| note.origin == CrashNoteOrigin::Imported));
    assert!(list.iter().any(|note| note.key == new.key));
    assert_eq!(lab.entries(AuditAction::CrashKnowledgeImported).await.len(), 2);
}

#[tokio::test]
async fn a_file_past_its_limits_is_refused_whole() {
    let lab = Lab::new().await;
    let owner = lab.caller(&lab.owner().await).await;
    let notes = CrashNotes::new(lab.db.clone(), lab.clock.clone());
    let request = KnowledgeImportRequest {
        file: json!({ "format": "observer.crash-knowledge", "version": 1, "entries": [], "x": "y".repeat(rules::MAX_FILE_BYTES) }),
        take: Vec::new(),
    };
    assert_eq!(
        code(notes.import(&owner, request).await),
        ErrorCode::InvalidKnowledgeFile
    );
}
