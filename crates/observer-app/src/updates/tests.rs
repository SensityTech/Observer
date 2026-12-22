//! The updates service over a real database, with a local server in place of GitHub that serves a
//! release signed by the test key.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::SignedDuration;
use observer_artifacts::releases::fake::{FakeRelease, latest_path, test_key};
use observer_artifacts::test_server::{Reply, TestServer};
use observer_domain::audit::{ActorKind, AuditAction, AuditEntry, AuditFilter, Outcome};
use observer_domain::schedule::{RestartSource, ScheduleSettings, ScheduleStatus};
use observer_domain::updates::{SIGNATURE, UpdateFailure};
use observer_store::scratch::Scratch;

use super::*;
use crate::supervision::{ScheduledRefusal, ScheduledRestart};
use crate::{Accounts, AuditLog, Client, PasswordCost, Running, Servers, Setup};

const WAIT: Duration = Duration::from_secs(20);
const EXECUTABLE: &[u8] = b"the new Observer";

struct Lab {
    dir: Scratch,
    db: Database,
    clock: Clock,
    audit: AuditLog,
    owner: Caller,
    supervision: Supervision,
    updates: Updates,
    task: Option<UpdatesTask>,
    takeovers: mpsc::Receiver<Takeover>,
    server: TestServer,
    /// What the server lists as the latest release, which a test may replace.
    release: Arc<Mutex<FakeRelease>>,
    /// Held, as the schedule's engine holds it: an install that waits stops waiting once it goes.
    schedule: watch::Sender<ScheduleStatus>,
    _running: Running,
}

impl Lab {
    /// An Observer that runs `current`, with `release` on the server.
    async fn new(current: &str, release: FakeRelease) -> Self {
        Self::serving(current, release, false).await
    }

    async fn serving(current: &str, release: FakeRelease, slow: bool) -> Self {
        let release = Arc::new(Mutex::new(release));
        let listed = Arc::clone(&release);
        let server = TestServer::start(move |request, _| {
            let base = format!("http://{}", request.header("Host").unwrap_or_default());
            let answer = listed.lock().unwrap().answer(&request.path, &base);
            match answer {
                Some(body) if slow && request.path != latest_path() && body.len() > 1024 => {
                    Reply::ok(body).cut_after(16)
                }
                Some(body) => Reply::ok(body),
                None => Reply::status(404),
            }
        })
        .await;
        let dir = Scratch::new();
        let db = dir.database().await;
        let clock = Clock::manual("2026-11-09T09:00:00Z".parse().unwrap());
        let accounts = Accounts::new(db.clone(), clock.clone(), PasswordCost::TEST)
            .await
            .unwrap();
        let servers = Servers::new(db.clone(), clock.clone());
        let (supervision, running) = Supervision::start(
            Setup {
                db: db.clone(),
                clock: clock.clone(),
                accounts: accounts.clone(),
                servers,
                data_dir: dir.path().join("data"),
                panel: SocketAddr::from(([127, 0, 0, 1], 41976)),
                artifacts: dir.path().join("data/artifacts"),
                console_logs: dir.path().join("data/logs/console"),
                log: None,
            },
            |_| {},
        )
        .await
        .unwrap();
        let owner = owner(&accounts).await;
        let executable = dir.path().join("bin").join("observer");
        std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
        std::fs::write(&executable, b"the running Observer").unwrap();
        let (schedule, _) = watch::channel(no_schedule());
        let (updates, task, takeovers) = Updates::start(UpdatesSetup {
            db: db.clone(),
            clock: clock.clone(),
            data_dir: dir.path().join("data"),
            releases: Releases::local(server.port, Some(test_key())),
            executable,
            current: current.parse().unwrap(),
            development: false,
            supervision: supervision.clone(),
            schedule: schedule.subscribe(),
            runs_executable: false,
        })
        .await;
        Self {
            supervision,
            audit: AuditLog::new(db.clone(), clock.clone()),
            db,
            dir,
            clock,
            owner,
            updates,
            task: Some(task),
            takeovers,
            server,
            release,
            schedule,
            _running: running,
        }
    }

    fn publish(&self, release: FakeRelease) {
        *self.release.lock().unwrap() = release;
    }

    async fn auto_install(&self, on: bool) -> UpdatesView {
        self.updates
            .change_settings(&self.owner, UpdateSettings { auto_install: on })
            .await
            .unwrap()
    }

    /// The job once it reached `step`, or ended.
    async fn job_at(&self, step: UpdateStep) -> UpdateJob {
        tokio::time::timeout(WAIT, async {
            loop {
                if let Some(job) = self.updates.view().job
                    && (job.step == step || job.state != UpdateJobState::Running)
                {
                    return job;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the install never got there")
    }

    async fn install(&self, version: &str) -> Result<UpdatesView, Error> {
        self.updates
            .install(
                &self.owner,
                InstallUpdate {
                    version: version.to_owned(),
                    when: UpdateWhen::Now,
                },
            )
            .await
    }

    /// The restart that ada planned, once its time comes.
    async fn planned_restart(&self) -> Result<(), ScheduledRefusal> {
        self.supervision
            .restart_on_schedule(&ScheduledRestart {
                at: self.clock.now(),
                source: RestartSource::OneOff,
                by: "ada".to_owned(),
                planned_by: Some("ada".to_owned()),
                message: Some("Garage update".to_owned()),
                local: "10:00 Europe/Paris".to_owned(),
            })
            .await
    }

    async fn job_ended(&self) -> UpdateJob {
        tokio::time::timeout(WAIT, async {
            loop {
                let job = self.updates.view().job.unwrap();
                if job.state != UpdateJobState::Running {
                    return job;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the install never ended")
    }

    async fn entries(&self, action: AuditAction) -> Vec<AuditEntry> {
        self.clock.advance(SignedDuration::from_secs(2));
        let filter = AuditFilter {
            action: Some(action),
            ..AuditFilter::default()
        };
        self.audit.page(filter).await.unwrap().entries
    }
}

async fn owner(accounts: &Accounts) -> Caller {
    let client = Client::new(IpAddr::V4(Ipv4Addr::LOCALHOST), Some("test"));
    let token = accounts
        .create_setup_token(ActorKind::System)
        .await
        .unwrap()
        .unwrap()
        .token;
    let signed_in = accounts
        .complete_setup(&token, "ada", "correct horse battery staple".to_owned(), &client)
        .await
        .unwrap();
    accounts
        .authenticate(&signed_in.token, &signed_in.key, client)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_newer_release_is_offered_with_its_notes_and_an_older_one_is_not() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;

    let view = lab.updates.check().await;

    let release = view.available.unwrap();
    assert_eq!(view.current, "0.1.0");
    assert_eq!(release.version, "0.2.0");
    assert!(release.signed);
    assert!(release.notes.contains("## What's Changed"));
    assert_eq!(release.asset.unwrap().size, {
        let fake = FakeRelease::new("0.2.0", EXECUTABLE);
        fake.file(&fake.archive_name()).unwrap().len() as u64
    });
    assert!(view.checked_at.is_some());
    assert_eq!(view.blocked, None);

    let same = Lab::new("0.2.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    assert_eq!(same.updates.check().await.available, None);
}

#[tokio::test]
async fn a_verified_release_is_handed_over_with_a_backup_of_the_database() {
    let mut lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.updates.check().await;

    lab.install("0.2.0").await.unwrap();
    let takeover = tokio::time::timeout(WAIT, lab.takeovers.recv())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(takeover.from, "0.1.0");
    assert_eq!(takeover.to, "0.2.0");
    assert_eq!(std::fs::read(&takeover.staged).unwrap(), EXECUTABLE);
    assert_eq!(takeover.sha256, swap::sha256(&takeover.staged).unwrap());
    assert!(takeover.database_backup.exists());
    assert!(!takeover.fxserver);
    assert_eq!(takeover.scheduled, None);
    assert_eq!(lab.updates.view().job.unwrap().step, UpdateStep::Restart);
    let started = lab.entries(AuditAction::ObserverUpdateStarted).await;
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].actor_name.as_deref(), Some("ada"));
    assert_eq!(started[0].target.as_deref(), Some("0.2.0"));
    let refused = lab.updates.cancel(&lab.owner).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::UpdateRestarting));
}

#[tokio::test]
async fn a_release_whose_signature_fails_is_not_installed_and_the_failure_is_audited() {
    let mut release = FakeRelease::new("0.2.0", EXECUTABLE);
    release.set(SIGNATURE, vec![1; 64]);
    let mut lab = Lab::new("0.1.0", release).await;
    lab.updates.check().await;

    lab.install("0.2.0").await.unwrap();
    let job = lab.job_ended().await;

    assert_eq!(job.state, UpdateJobState::Failed);
    assert_eq!(job.failure, Some(UpdateFailure::BadSignature));
    assert!(lab.takeovers.try_recv().is_err());
    let finished = lab.entries(AuditAction::ObserverUpdateFinished).await;
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].outcome, Outcome::Failure);
    assert_eq!(finished[0].details["reason"]["code"], "badSignature");
}

#[tokio::test]
async fn only_the_release_found_can_be_installed_and_one_at_a_time() {
    let lab = Lab::serving("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE), true).await;

    let unchecked = lab.install("0.2.0").await.unwrap_err();
    assert_eq!(unchecked.code(), Some(ErrorCode::UpdateNotAvailable));
    lab.updates.check().await;
    let other = lab.install("0.3.0").await.unwrap_err();
    assert_eq!(other.code(), Some(ErrorCode::UpdateNotAvailable));

    lab.install("0.2.0").await.unwrap();
    let second = lab.install("0.2.0").await.unwrap_err();
    assert_eq!(second.code(), Some(ErrorCode::UpdateRunning));
    let at_restart = lab
        .updates
        .install(
            &lab.owner,
            InstallUpdate {
                version: "0.2.0".to_owned(),
                when: UpdateWhen::ScheduledRestart,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(at_restart.code(), Some(ErrorCode::NoScheduledRestart));
}

#[tokio::test]
async fn an_install_cancelled_during_its_download_hands_nothing_over() {
    let mut lab = Lab::serving("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE), true).await;
    lab.updates.check().await;
    lab.install("0.2.0").await.unwrap();

    let view = lab.updates.cancel(&lab.owner).await.unwrap();

    assert_eq!(view.job.unwrap().state, UpdateJobState::Cancelled);
    lab.task.take().unwrap().close().await;
    assert!(lab.takeovers.try_recv().is_err());
    let cancelled = lab.entries(AuditAction::ObserverUpdateCancelled).await;
    assert_eq!(cancelled.len(), 1);
    assert!(lab.updates.cancel(&lab.owner).await.is_err());
}

#[tokio::test]
async fn no_release_on_github_is_said_as_such() {
    let server = TestServer::start(|_, _| Reply::status(404)).await;
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    let (updates, _task, _takeovers) = Updates::start(UpdatesSetup {
        releases: Releases::local(server.port, Some(test_key())),
        ..lab_setup(&lab)
    })
    .await;

    let view = updates.check().await;

    assert_eq!(view.available, None);
    assert_eq!(view.check_failure, Some(CheckFailure::NoRelease));
}

#[tokio::test]
async fn a_development_build_is_told_it_cannot_install_a_release() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    let setup = lab_setup(&lab);
    let (updates, _task, _takeovers) = Updates::start(UpdatesSetup {
        development: true,
        ..setup
    })
    .await;
    updates.check().await;

    assert_eq!(updates.view().blocked, Some(UpdateBlock::DevelopmentBuild));
    let refused = updates
        .install(
            &lab.owner,
            InstallUpdate {
                version: "0.2.0".to_owned(),
                when: UpdateWhen::Now,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::UpdateBlocked));
}

#[tokio::test]
async fn a_release_does_not_install_by_itself_until_the_owner_turns_it_on() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;

    let view = lab.updates.check().await;

    assert!(!view.auto_install);
    assert_eq!(view.available.unwrap().version, "0.2.0");
    assert_eq!(view.job, None);
}

#[tokio::test]
async fn a_newer_stable_release_installs_by_itself_and_waits_for_a_scheduled_restart_even_with_fxserver_stopped()
 {
    let mut lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;

    let view = lab.auto_install(true).await;
    assert!(view.auto_install);
    assert_eq!(view.job, None, "nothing was found yet");
    lab.updates.check().await;
    let job = lab.job_at(UpdateStep::Wait).await;

    assert_eq!(job.state, UpdateJobState::Running);
    assert_eq!(job.step, UpdateStep::Wait);
    assert_eq!(job.when, UpdateWhen::ScheduledRestart);
    assert!(job.automatic);
    assert_eq!(
        job.restart_at, None,
        "no restart is planned while FXServer is stopped"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        lab.takeovers.try_recv().is_err(),
        "an install that began by itself only takes the place of a scheduled restart"
    );
    let changed = lab.entries(AuditAction::ObserverUpdateSettingsChanged).await;
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].actor_name.as_deref(), Some("ada"));
    assert_eq!(changed[0].details["autoInstall"], true);
    let started = lab.entries(AuditAction::ObserverUpdateStarted).await;
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].actor_kind, ActorKind::System);
    assert_eq!(started[0].target.as_deref(), Some("0.2.0"));
    assert_eq!(started[0].details["applies"], "scheduledRestart");
    assert_eq!(started[0].details["byItself"], true);
}

#[tokio::test]
async fn a_pre_release_never_installs_by_itself() {
    let mut release = FakeRelease::new("0.2.0-rc.1", EXECUTABLE);
    release.prerelease = true;
    let lab = Lab::new("0.1.0", release).await;
    lab.auto_install(true).await;

    let view = lab.updates.check().await;

    assert_eq!(view.available, None);
    assert_eq!(view.job, None);
    lab.publish(FakeRelease::new("0.2.0", EXECUTABLE));
    lab.updates.check().await;
    assert!(
        lab.updates.view().job.unwrap().automatic,
        "the stable release does"
    );
}

#[tokio::test]
async fn a_release_whose_install_failed_is_not_tried_again_by_itself_even_after_a_restart() {
    let mut release = FakeRelease::new("0.2.0", EXECUTABLE);
    release.set(SIGNATURE, vec![1; 64]);
    let lab = Lab::new("0.1.0", release).await;
    lab.auto_install(true).await;
    lab.updates.check().await;
    let failed = lab.job_ended().await;
    assert_eq!(failed.failure, Some(UpdateFailure::BadSignature));

    let view = lab.updates.check().await;

    assert_eq!(view.job, Some(failed.clone()), "no second attempt");
    assert_eq!(
        view.held_back,
        Some(HeldBack {
            version: "0.2.0".to_owned(),
            reason: HoldReason::Failed,
        })
    );
    let (restarted, _task, _takeovers) = Updates::start(lab_setup(&lab)).await;
    let view = restarted.check().await;
    assert!(view.auto_install);
    assert_eq!(view.job, None, "nor after Observer restarted");
    assert_eq!(view.held_back.unwrap().version, "0.2.0");
    lab.publish(FakeRelease::new("0.3.0", EXECUTABLE));
    let view = restarted.check().await;
    assert_eq!(view.job.unwrap().version, "0.3.0", "a newer release does");
}

#[tokio::test]
async fn a_release_that_came_back_is_not_tried_again_by_itself() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.auto_install(true).await;
    let returned = UpdateOutcome {
        from: "0.1.0".to_owned(),
        to: "0.2.0".to_owned(),
        at: lab.clock.now(),
        result: UpdateResult::RolledBack {
            reason: observer_domain::updates::RollbackReason::Crashed,
        },
    };
    record_outcome(&lab.db, &lab.clock, &lab.dir.path().join("data"), &returned).await;

    let (restarted, _task, _takeovers) = Updates::start(lab_setup(&lab)).await;
    let view = restarted.check().await;

    assert_eq!(view.available.unwrap().version, "0.2.0");
    assert_eq!(view.job, None);
    assert_eq!(view.held_back.unwrap().reason, HoldReason::RolledBack);
}

#[tokio::test]
async fn an_install_that_began_by_itself_and_was_cancelled_does_not_begin_again() {
    let lab = Lab::serving("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE), true).await;
    lab.auto_install(true).await;
    lab.updates.check().await;

    let view = lab.updates.cancel(&lab.owner).await.unwrap();

    assert_eq!(view.job.unwrap().state, UpdateJobState::Cancelled);
    assert_eq!(view.held_back.unwrap().reason, HoldReason::Cancelled);
    let view = lab.updates.check().await;
    assert_eq!(view.job.unwrap().state, UpdateJobState::Cancelled);
    let cancelled = lab.entries(AuditAction::ObserverUpdateCancelled).await;
    assert_eq!(cancelled[0].actor_name.as_deref(), Some("ada"));
}

#[tokio::test]
async fn turning_it_off_stops_the_install_that_began_by_itself_and_holds_nothing_back() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.auto_install(true).await;
    lab.updates.check().await;
    lab.job_at(UpdateStep::Wait).await;

    let view = lab.auto_install(false).await;

    assert!(!view.auto_install);
    assert_eq!(view.job.unwrap().state, UpdateJobState::Cancelled);
    assert_eq!(view.held_back, None);
    let cancelled = lab.entries(AuditAction::ObserverUpdateCancelled).await;
    assert_eq!(cancelled[0].details["autoInstallOff"], true);
    let view = lab.auto_install(true).await;
    assert_eq!(
        view.job.unwrap().state,
        UpdateJobState::Running,
        "turned on again, the release found begins at once"
    );
}

#[tokio::test]
async fn a_declined_release_stops_waiting_and_never_installs_by_itself_while_a_newer_one_does() {
    let lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.auto_install(true).await;
    lab.updates.check().await;
    lab.job_at(UpdateStep::Wait).await;

    let view = lab
        .updates
        .decline(
            &lab.owner,
            DeclineUpdate {
                version: "0.2.0".to_owned(),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.job.unwrap().state, UpdateJobState::Cancelled);
    assert_eq!(view.held_back.unwrap().reason, HoldReason::Declined);
    let view = lab.updates.check().await;
    assert_eq!(
        view.job.unwrap().state,
        UpdateJobState::Cancelled,
        "not begun again"
    );
    let declined = lab.entries(AuditAction::ObserverUpdateDeclined).await;
    assert_eq!(declined[0].actor_name.as_deref(), Some("ada"));
    assert_eq!(declined[0].details["step"], "wait");
    let unknown = lab
        .updates
        .decline(
            &lab.owner,
            DeclineUpdate {
                version: "0.9.0".to_owned(),
            },
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code(), Some(ErrorCode::UpdateNotAvailable));
    lab.publish(FakeRelease::new("0.3.0", EXECUTABLE));
    assert_eq!(lab.updates.check().await.job.unwrap().version, "0.3.0");
}

#[tokio::test]
async fn an_install_asked_now_hurries_the_one_waiting_for_the_scheduled_restart() {
    let mut lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.auto_install(true).await;
    lab.updates.check().await;
    lab.job_at(UpdateStep::Wait).await;

    lab.install("0.2.0").await.unwrap();
    let takeover = tokio::time::timeout(WAIT, lab.takeovers.recv())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(takeover.to, "0.2.0");
    assert_eq!(takeover.scheduled, None);
    assert_eq!(lab.updates.view().job.unwrap().when, UpdateWhen::Now);
}

#[tokio::test]
async fn an_install_in_the_place_of_a_planned_restart_carries_why_it_was_planned() {
    let mut lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    lab.auto_install(true).await;
    lab.updates.check().await;
    lab.job_at(UpdateStep::Wait).await;

    lab.planned_restart().await.unwrap();
    let takeover = tokio::time::timeout(WAIT, lab.takeovers.recv())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        takeover.scheduled,
        Some(ReplacedRestart {
            message: Some("Garage update".to_owned())
        })
    );
    assert!(takeover.fxserver);
}

#[tokio::test]
async fn a_planned_restart_happens_when_the_install_that_would_take_its_place_fails() {
    let mut lab = Lab::new("0.1.0", FakeRelease::new("0.2.0", EXECUTABLE)).await;
    std::fs::write(lab.dir.path().join("backups"), b"where the folder would go").unwrap();
    lab.auto_install(true).await;
    lab.updates.check().await;
    lab.job_at(UpdateStep::Wait).await;

    let restart = lab.planned_restart().await;

    // The restart itself, which the lab's lack of launch settings stops.
    assert_eq!(restart, Err(ScheduledRefusal::LaunchInvalid));
    assert_eq!(lab.job_ended().await.failure, Some(UpdateFailure::Io));
    assert!(lab.takeovers.try_recv().is_err());
}

#[test]
fn only_a_newer_stable_signed_release_above_the_one_held_back_installs_by_itself() {
    let fake = FakeRelease::new("0.2.0", EXECUTABLE);
    let archive = fake.archive_name();
    let asset = |name: &str| observer_artifacts::releases::Asset {
        name: name.to_owned(),
        size: 1,
        url: "https://github.com/a".parse().unwrap(),
        digest: None,
    };
    let release = |version: &str, assets: &[&str]| Published {
        version: version.parse().unwrap(),
        name: String::new(),
        notes: String::new(),
        url: String::new(),
        published_at: None,
        assets: assets
            .iter()
            .map(|name| asset(&name.replace("0.2.0", version)))
            .collect(),
    };
    let current: semver::Version = "0.1.0".parse().unwrap();
    let held = |version: &str| HeldBack {
        version: version.to_owned(),
        reason: HoldReason::Failed,
    };
    let full = [archive.as_str(), SIGNATURE];

    assert!(installs_by_itself(&release("0.2.0", &full), &current, None));
    assert!(!installs_by_itself(&release("0.2.0-rc.1", &full), &current, None));
    assert!(!installs_by_itself(&release("0.1.0", &full), &current, None));
    assert!(!installs_by_itself(
        &release("0.2.0", &[SIGNATURE]),
        &current,
        None
    ));
    assert!(!installs_by_itself(
        &release("0.2.0", &[archive.as_str()]),
        &current,
        None
    ));
    assert!(!installs_by_itself(
        &release("0.2.0", &full),
        &current,
        Some(&held("0.2.0"))
    ));
    assert!(!installs_by_itself(
        &release("0.2.0", &full),
        &current,
        Some(&held("0.3.0"))
    ));
    assert!(installs_by_itself(
        &release("0.3.0", &full),
        &current,
        Some(&held("0.2.0"))
    ));
}

#[test]
fn notes_are_cut_at_a_character_boundary() {
    assert_eq!(cut("short", 64), ("short".to_owned(), false));
    assert_eq!(cut("éé", 3), ("é".to_owned(), true));
}

fn no_schedule() -> ScheduleStatus {
    ScheduleStatus {
        settings: ScheduleSettings::default(),
        version: None,
        zone: "UTC".to_owned(),
        next: None,
        upcoming: Vec::new(),
        one_off: None,
    }
}

/// The setup of a second service beside the lab's, on the same database, server and schedule.
fn lab_setup(lab: &Lab) -> UpdatesSetup {
    UpdatesSetup {
        db: lab.db.clone(),
        clock: lab.clock.clone(),
        data_dir: lab.dir.path().join("data"),
        releases: Releases::local(lab.server.port, Some(test_key())),
        executable: lab.dir.path().join("bin").join("observer"),
        current: "0.1.0".parse().unwrap(),
        development: false,
        supervision: lab.updates.inner.supervision.clone(),
        schedule: lab.schedule.subscribe(),
        runs_executable: false,
    }
}
