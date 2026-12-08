use jiff::SignedDuration;
use observer_domain::audit::AuditAction;
use observer_domain::error::ErrorCode;
use observer_domain::files::{
    CreateServiceRequest, Depth, Effect, FileSettings, FileSettingsChange, Rights, RotateKeyRequest, Rule,
    ServiceAccess, ServiceChange,
};
use observer_domain::permissions::Permissions as P;

use crate::tests::{Lab, code};
use crate::{Caller, Grant, Login, Servers};

async fn pipeline(lab: &Lab, owner: &Caller) -> ServiceAccess {
    let rule = Rule {
        effect: Effect::Allow,
        folder: "resources".to_owned(),
        depth: Depth::Tree,
        names: vec!["*.ytd".to_owned()],
        rights: Rights::EDIT,
        max_file_size: None,
    };
    let group = lab
        .files
        .create_group(
            owner,
            Servers::DEFAULT,
            "Mappers".to_owned(),
            String::new(),
            vec![rule],
        )
        .await
        .unwrap();
    lab.files
        .create_service(
            owner,
            CreateServiceRequest {
                name: "deploy".to_owned(),
                groups: vec![group.row.id],
                networks: vec!["192.0.2.0/24".to_owned()],
                expires_in_days: Some(30),
            },
        )
        .await
        .unwrap()
        .access
}

fn change(of: &ServiceAccess) -> ServiceChange {
    ServiceChange {
        enabled: of.enabled,
        groups: of.groups.iter().map(|group| group.id).collect(),
        networks: of.networks.clone(),
        expires_at: None,
        max_rate: of.max_rate,
        daily_budget: of.daily_budget,
        version: of.version,
    }
}

#[tokio::test]
async fn a_manager_takes_from_a_pipeline_while_giving_it_more_stays_the_owners() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let manager = lab.user(&owner, "grace", P::FILES_MANAGE).await;
    let owner = lab.caller(&owner).await;
    let manager = lab.caller(&manager).await;
    let created = pipeline(&lab, &owner).await;
    let now = lab.clock.now();

    let narrowed = lab
        .files
        .update_service(
            &manager,
            created.id,
            ServiceChange {
                enabled: false,
                networks: vec!["192.0.2.0/25".to_owned()],
                max_rate: Some(1_000_000),
                daily_budget: Some(5_000_000),
                expires_at: Some(now + SignedDuration::from_hours(24)),
                ..change(&created)
            },
        )
        .await
        .unwrap();
    assert!(!narrowed.enabled);
    assert_eq!(narrowed.max_rate, Some(1_000_000));
    assert_eq!(
        narrowed.keys[0].expires_at,
        Some(now + SignedDuration::from_hours(24))
    );

    for given in [
        ServiceChange {
            enabled: true,
            ..change(&narrowed)
        },
        ServiceChange {
            networks: Vec::new(),
            ..change(&narrowed)
        },
        ServiceChange {
            max_rate: Some(2_000_000),
            ..change(&narrowed)
        },
        ServiceChange {
            daily_budget: None,
            ..change(&narrowed)
        },
        ServiceChange {
            expires_at: Some(now + SignedDuration::from_hours(48)),
            ..change(&narrowed)
        },
    ] {
        assert_eq!(
            code(lab.files.update_service(&manager, created.id, given).await),
            ErrorCode::OwnerOnly
        );
    }
    let denied = lab.entries(AuditAction::PermissionDenied).await;
    assert_eq!(denied.len(), 1, "the repeats a moment later are only counted");
    assert_eq!(denied[0].target.as_deref(), Some("+deploy"));
    assert_eq!(denied[0].details["refusal"], "owner_only");

    let enabled = lab
        .files
        .update_service(
            &owner,
            created.id,
            ServiceChange {
                enabled: true,
                max_rate: None,
                ..change(&narrowed)
            },
        )
        .await
        .unwrap();
    assert!(enabled.enabled);
    assert_eq!(enabled.max_rate, None);
    assert_eq!(
        code(
            lab.files
                .update_service(&owner, created.id, change(&narrowed))
                .await
        ),
        ErrorCode::Conflict,
        "saved over a change made since it was read"
    );
    let changed = lab.entries(AuditAction::ServiceAccessChanged).await;
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[0].target.as_deref(), Some("+deploy"));
    assert_eq!(changed[0].details["after"]["enabled"], true);
    assert_eq!(changed[0].details["before"]["maxRate"], 1_000_000);
}

#[tokio::test]
async fn a_pipeline_change_out_of_range_is_refused_with_its_field() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let owner = lab.caller(&owner).await;
    let created = pipeline(&lab, &owner).await;
    let now = lab.clock.now();

    for (wrong, field) in [
        (
            ServiceChange {
                max_rate: Some(0),
                ..change(&created)
            },
            "rate",
        ),
        (
            ServiceChange {
                daily_budget: Some(0),
                ..change(&created)
            },
            "budget",
        ),
        (
            ServiceChange {
                expires_at: Some(now + SignedDuration::from_hours(24 * 366)),
                ..change(&created)
            },
            "expiry",
        ),
        (
            ServiceChange {
                networks: vec!["not a network".to_owned()],
                ..change(&created)
            },
            "networks",
        ),
    ] {
        let Err(crate::Error::Refused(refusal)) = lab.files.update_service(&owner, created.id, wrong).await
        else {
            panic!("{field} was taken");
        };
        assert_eq!(refusal.code, ErrorCode::InvalidAccess);
        assert_eq!(refusal.params["field"], field);
    }
}

#[tokio::test]
async fn a_turned_over_key_replaces_the_old_one_and_only_the_owner_turns_it() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let manager = lab.user(&owner, "grace", P::FILES_MANAGE).await;
    let owner = lab.caller(&owner).await;
    let manager = lab.caller(&manager).await;
    let created = pipeline(&lab, &owner).await;
    let old = created.keys[0].fingerprint.clone();

    assert_eq!(
        code(
            lab.files
                .rotate_service_key(
                    &manager,
                    created.id,
                    RotateKeyRequest {
                        expires_in_days: None
                    }
                )
                .await
        ),
        ErrorCode::OwnerOnly
    );
    let turned = lab
        .files
        .rotate_service_key(
            &owner,
            created.id,
            RotateKeyRequest {
                expires_in_days: Some(10),
            },
        )
        .await
        .unwrap();
    assert_eq!(turned.access.keys.len(), 1);
    let new = turned.access.keys[0].fingerprint.clone();
    assert_ne!(new, old);
    assert!(turned.private_key.contains("OPENSSH PRIVATE KEY"));
    assert_eq!(
        turned.access.keys[0].expires_at,
        Some(lab.clock.now() + SignedDuration::from_hours(240))
    );
    let ip = "192.0.2.9".parse().unwrap();
    assert_eq!(
        lab.files
            .login("+deploy".to_owned(), old.clone(), ip)
            .await
            .unwrap(),
        Login::Refused
    );
    assert_eq!(
        lab.files
            .login("+deploy".to_owned(), new.clone(), ip)
            .await
            .unwrap(),
        Login::NoServer,
        "the new key is the pipeline's: only the server folder is missing here"
    );
    let rotated = lab.entries(AuditAction::ServiceAccessChanged).await;
    assert_eq!(rotated[0].details["keyRotated"]["revoked"][0], old);
    assert_eq!(rotated[0].details["keyRotated"]["fingerprint"], new);
    assert!(!rotated[0].details.to_string().contains("PRIVATE"));

    lab.files.revoke_service_key(&manager, created.id).await.unwrap();
    assert!(
        lab.files.accesses().await.unwrap().services[0].keys.is_empty(),
        "revoking takes away, which any manager may"
    );
    assert_eq!(
        lab.files.login("+deploy".to_owned(), new, ip).await.unwrap(),
        Login::Refused
    );
}

#[tokio::test]
async fn the_files_settings_are_the_owners_and_start_at_the_defaults_the_database_holds() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let manager = lab.user(&owner, "grace", P::FILES_MANAGE).await;
    let owner = lab.caller(&owner).await;
    let manager = lab.caller(&manager).await;

    let loaded = lab.files.load_settings().await.unwrap();
    assert_eq!(loaded, FileSettings::default());
    let wanted = FileSettingsChange {
        max_rate: None,
        disk_floor: 1_000,
        max_pending: 10,
        max_pending_per_network: 2,
        version: loaded.version,
    };
    assert_eq!(
        code(lab.files.change_settings(&manager, wanted).await),
        ErrorCode::OwnerOnly
    );
    for wrong in [
        FileSettingsChange {
            max_pending: 0,
            ..wanted
        },
        FileSettingsChange {
            max_pending_per_network: 11,
            ..wanted
        },
        FileSettingsChange {
            max_rate: Some(0),
            ..wanted
        },
    ] {
        assert_eq!(
            code(lab.files.change_settings(&owner, wrong).await),
            ErrorCode::InvalidFileSettings
        );
    }

    let saved = lab.files.change_settings(&owner, wanted).await.unwrap();
    assert_eq!(saved.version, loaded.version + 1);
    assert_eq!(lab.files.load_settings().await.unwrap(), saved);
    assert_eq!(*lab.files.settings_watch().borrow(), saved);
    assert_eq!(lab.files.upload_rate().get(), None);
    assert_eq!(
        code(lab.files.change_settings(&owner, wanted).await),
        ErrorCode::Conflict
    );
    let audited = lab.entries(AuditAction::FileSettingsChanged).await;
    assert_eq!(audited[0].details["after"]["maxPending"], 10);
}

#[tokio::test]
async fn a_budget_counts_the_days_uploads_and_a_new_day_starts_it_again() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let owner = lab.caller(&owner).await;
    let created = pipeline(&lab, &owner).await;
    lab.files
        .update_service(
            &owner,
            created.id,
            ServiceChange {
                daily_budget: Some(100),
                ..change(&created)
            },
        )
        .await
        .unwrap();

    assert!(lab.files.spend(created.id, 60).await.unwrap());
    assert!(lab.files.budget_left(created.id).await.unwrap());
    assert!(!lab.files.spend(created.id, 50).await.unwrap(), "110 of 100");
    assert!(!lab.files.budget_left(created.id).await.unwrap());
    assert_eq!(lab.files.accesses().await.unwrap().services[0].budget_used, 110);

    lab.clock.advance(SignedDuration::from_hours(24));
    lab.files.sweep().await.unwrap();
    assert!(lab.files.budget_left(created.id).await.unwrap());
    assert_eq!(lab.files.accesses().await.unwrap().services[0].budget_used, 0);
}

#[tokio::test]
async fn a_live_session_is_listed_until_it_drops_and_a_manager_closes_it_audited() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let manager = lab.user(&owner, "grace", P::FILES_MANAGE).await;
    let owner = lab.caller(&owner).await;
    let manager = lab.caller(&manager).await;
    let created = pipeline(&lab, &owner).await;
    let grant = Grant {
        access_id: created.id,
        key_id: created.keys[0].id,
        user_id: None,
        login: "+deploy".to_owned(),
        sites: Vec::new(),
        max_rate: Some(1_000),
        daily_budget: None,
        auth_epoch: None,
    };

    let live = lab.files.open_session(&grant, "192.0.2.9".parse().unwrap());
    live.counts.opened_to_read();
    live.counts.read(21);
    let listed = lab.files.sessions();
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].login.as_str(), listed[0].pipeline), ("+deploy", true));
    assert_eq!(listed[0].read.bytes, 21);

    assert_eq!(
        code(lab.files.close_session(&manager, live.id + 1).await),
        ErrorCode::NotFound
    );
    lab.files.close_session(&manager, live.id).await.unwrap();
    assert!(live.end.is_cancelled());
    let closed = lab.entries(AuditAction::FileSessionDisconnected).await;
    assert_eq!(closed[0].target.as_deref(), Some("+deploy"));
    assert_eq!(closed[0].details["read"]["bytes"], 21);

    drop(live);
    assert_eq!(lab.files.sessions(), []);
}

#[tokio::test]
async fn reading_the_files_settings_never_puts_an_older_version_back_in_force() {
    let lab = Lab::new().await;
    let owner = lab.owner().await;
    let owner = lab.caller(&owner).await;
    let loaded = lab.files.load_settings().await.unwrap();
    let saved = lab
        .files
        .change_settings(
            &owner,
            FileSettingsChange {
                max_rate: Some(1_000),
                disk_floor: 1_000,
                max_pending: 10,
                max_pending_per_network: 2,
                version: loaded.version,
            },
        )
        .await
        .unwrap();
    // What a read that began before the save would have seen.
    lab.db
        .write(move |tx| {
            observer_store::settings::set(tx, "files.version", &loaded.version.to_string())?;
            observer_store::settings::set(tx, "files.max_pending", "3")
        })
        .await
        .unwrap();

    assert_eq!(lab.files.settings().await.unwrap().max_pending, 3);
    lab.files.load_settings().await.unwrap();

    assert_eq!(*lab.files.settings_watch().borrow(), saved);
    assert_eq!(lab.files.upload_rate().get(), Some(1_000));
}
