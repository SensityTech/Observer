use std::collections::BTreeSet;

use jiff::Timestamp;
use observer_domain::audit::AuditAction;
use observer_domain::error::ErrorCode;
use observer_domain::recordings::{RecordingRole, RecordingsSettings};
use observer_fxserver::views::{RecordKind, encode_record};

use super::pending::{Finished, Party};
use super::{Recordings, RecordingsSetup};
use crate::tests::{Lab, code};
use crate::{Features, FeaturesSetup};

const KAITO: &str = "license:00000000000000000000000000000000000000a1";
const MIRA: &str = "license:00000000000000000000000000000000000000b2";

async fn recordings(lab: &Lab) -> Recordings {
    let features = Features::load(FeaturesSetup {
        db: lab.db.clone(),
        clock: lab.clock.clone(),
        host_off: BTreeSet::new(),
        sftp: None,
        hub: None,
        data_dir: lab.dir.path().to_path_buf(),
    })
    .await
    .unwrap();
    Recordings::new(RecordingsSetup {
        db: lab.db.clone(),
        clock: lab.clock.clone(),
        server: "default".into(),
        data_dir: lab.dir.path().join("data"),
        features,
    })
    .await
    .unwrap()
}

/// Two minutes of a view: its settings, a key frame, then a frame a second.
fn records(seconds: i64) -> Vec<u8> {
    let mut bytes = encode_record(RecordKind::Settings, 0, br#"{"codec":"vp8"}"#);
    bytes.extend(encode_record(RecordKind::KeyFrame, 0, &[1; 32]));
    for second in 1..=seconds {
        bytes.extend(encode_record(RecordKind::Frame, second * 1_000_000, &[2; 16]));
    }
    bytes
}

fn party(net_id: u32, license: &str, name: &str) -> Party {
    Party {
        net_id,
        license: Some(license.to_owned()),
        name: Some(name.to_owned()),
    }
}

fn death(id: &str, second: i64, parts: Vec<(RecordingRole, Vec<u8>)>) -> Finished {
    Finished {
        id: id.to_owned(),
        at: Timestamp::from_second(1_800_000_000 + second).unwrap(),
        victim: party(3, KAITO, "Kaito"),
        killer: Some(party(12, MIRA, "Mira")),
        cause: Some("453432689".to_owned()),
        parts,
        complete: true,
    }
}

#[tokio::test]
async fn a_recording_of_a_victim_and_a_killer_is_written_and_each_read_is_audited() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let recordings = recordings(&lab).await;
    let live = recordings.live();
    let victim = records(120);
    let mut killer = records(90);
    // A part cut short in its last record keeps its whole records.
    let whole = killer.len();
    killer.extend(&encode_record(RecordKind::Frame, 91_000_000, &[3; 16])[..20]);

    recordings
        .inner
        .write(death(
            "r1",
            0,
            vec![
                (RecordingRole::Victim, victim.clone()),
                (RecordingRole::Killer, killer.clone()),
            ],
        ))
        .await;

    assert!(live.has_changed().unwrap());
    let list = recordings.list().await.unwrap();
    assert_eq!(list.keep, 100);
    let recording = &list.recordings[0];
    assert_eq!(recording.id, "r1");
    assert_eq!(recording.victim.name.as_deref(), Some("Kaito"));
    assert_eq!(recording.victim.license.as_deref(), Some(KAITO));
    assert_eq!(
        recording
            .killer
            .as_ref()
            .and_then(|killer| killer.name.as_deref()),
        Some("Mira")
    );
    assert_eq!(recording.parts, [RecordingRole::Victim, RecordingRole::Killer]);
    assert_eq!(recording.seconds, 120);
    assert_eq!(recording.bytes, (victim.len() + whole) as u64);
    assert_eq!(list.used_bytes, recording.bytes);
    assert!(recording.complete);
    assert!(!recording.kept);

    assert_eq!(recordings.part(&caller, "r1", "victim").await.unwrap(), victim);
    assert_eq!(
        recordings.part(&caller, "r1", "killer").await.unwrap(),
        killer[..whole]
    );
    assert_eq!(
        code(recordings.part(&caller, "r1", "witness").await),
        ErrorCode::RecordingNotFound
    );
    assert_eq!(
        code(recordings.part(&caller, "r2", "victim").await),
        ErrorCode::RecordingNotFound
    );
    let made = lab.entries(AuditAction::RecordingMade).await;
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].target.as_deref(), Some("Kaito"));
    assert_eq!(made[0].server.as_deref(), Some("default"));
    assert_eq!(lab.entries(AuditAction::RecordingViewed).await.len(), 2);
}

#[tokio::test]
async fn a_death_of_which_nothing_came_leaves_no_recording() {
    let lab = Lab::new().await;
    let recordings = recordings(&lab).await;

    recordings.inner.write(death("r1", 0, Vec::new())).await;
    recordings
        .inner
        .write(death("r2", 0, vec![(RecordingRole::Victim, vec![7; 5])]))
        .await;

    assert_eq!(recordings.list().await.unwrap().recordings, []);
    assert!(!lab.dir.path().join("data/recordings/r2").exists());
}

#[tokio::test]
async fn the_retention_spares_the_kept_recordings_and_removes_the_oldest_others_with_their_files() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let recordings = recordings(&lab).await;
    let settings = RecordingsSettings {
        keep: 10,
        ..RecordingsSettings::default()
    };
    recordings.change_settings(&caller, settings).await.unwrap();
    for second in 0..10 {
        let id = format!("r{second}");
        recordings
            .inner
            .write(death(&id, second, vec![(RecordingRole::Victim, records(2))]))
            .await;
    }
    let kept = recordings.set_kept(&caller, "r0", true).await.unwrap();
    assert!(kept.kept);
    assert_eq!(lab.entries(AuditAction::RecordingKept).await.len(), 1);

    recordings
        .inner
        .write(death("r10", 10, vec![(RecordingRole::Victim, records(2))]))
        .await;

    let ids: Vec<String> = recordings
        .list()
        .await
        .unwrap()
        .recordings
        .into_iter()
        .map(|recording| recording.id)
        .collect();
    assert_eq!(ids.len(), 10);
    assert!(ids.contains(&"r0".to_owned()), "the kept one stays");
    assert!(!ids.contains(&"r1".to_owned()), "the oldest not kept goes");
    let folder = lab.dir.path().join("data/recordings");
    assert!(folder.join("r0/victim.pov").exists());
    assert!(!folder.join("r1").exists());
    let removed = lab.entries(AuditAction::RecordingDeleted).await;
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].target.as_deref(), Some("r1"));

    recordings.delete(&caller, "r0").await.unwrap();
    assert!(!folder.join("r0").exists());
    assert_eq!(
        code(recordings.delete(&caller, "r0").await),
        ErrorCode::RecordingNotFound
    );
}

#[tokio::test]
async fn a_mark_is_set_by_its_licence_then_taken_off() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let recordings = recordings(&lab).await;

    let mark = recordings
        .mark(
            &caller,
            "00000000000000000000000000000000000000A1",
            Some("  rams people  ".to_owned()),
        )
        .await
        .unwrap();
    assert_eq!(mark.license, KAITO);
    assert_eq!(mark.marked_by, "ada");
    assert_eq!(mark.note.as_deref(), Some("rams people"));
    assert!(recordings.inner.state().marks.contains(KAITO));
    let changed = recordings.mark(&caller, KAITO, None).await.unwrap();
    assert_eq!(changed.note, None);
    assert_eq!(recordings.marks().await.unwrap().len(), 1);
    assert_eq!(
        code(recordings.mark(&caller, "license:12", None).await),
        ErrorCode::InvalidRequest
    );

    recordings.unmark(&caller, KAITO).await.unwrap();
    assert_eq!(recordings.marks().await.unwrap(), []);
    assert!(!recordings.inner.state().marks.contains(KAITO));
    assert_eq!(code(recordings.unmark(&caller, KAITO).await), ErrorCode::NotFound);
    assert_eq!(lab.entries(AuditAction::RecordingMarkSet).await.len(), 2);
    assert_eq!(lab.entries(AuditAction::RecordingMarkRemoved).await.len(), 1);
}

#[tokio::test]
async fn settings_out_of_their_ranges_are_refused() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let caller = lab.caller(&owner).await;
    let recordings = recordings(&lab).await;

    let refused = recordings
        .change_settings(
            &caller,
            RecordingsSettings {
                minutes: 6,
                ..RecordingsSettings::default()
            },
        )
        .await;

    assert_eq!(code(refused), ErrorCode::InvalidRecordingsSettings);
    assert_eq!(recordings.settings(), RecordingsSettings::default());
}
