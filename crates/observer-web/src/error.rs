use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use observer_app::Error;
use observer_domain::error::{ApiError, ErrorCode};
use tracing::error;

/// A failed API request, answered as `{ "code": ..., "params": {...} }` with the status the code
/// calls for. Observer's own failures are logged and reach the client as `internal`, without detail.
#[derive(Debug)]
pub(crate) struct Failure(Error);

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self(error)
    }
}

impl From<ErrorCode> for Failure {
    fn from(code: ErrorCode) -> Self {
        Self(code.into())
    }
}

impl Failure {
    /// What the client is told: the refusal, or `internal` for Observer's own failures, logged.
    pub(crate) fn told(self) -> ApiError {
        match self.0 {
            Error::Refused(refusal) => refusal,
            failure => {
                error!(error = %failure, "an API request failed");
                ApiError::new(ErrorCode::Internal)
            }
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let body = self.told();
        let retry_after = body.params.get("retryAfter").and_then(serde_json::Value::as_u64);

        let mut response = (status(body.code), Json(body)).into_response();
        if let Some(seconds) = retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}

#[expect(clippy::too_many_lines, reason = "one arm per status, read best as one table")]
fn status(code: ErrorCode) -> StatusCode {
    match code {
        ErrorCode::Unauthenticated
        | ErrorCode::InvalidCredentials
        | ErrorCode::TemporaryPasswordExpired
        | ErrorCode::TwoFactorRequired
        | ErrorCode::InvalidTwoFactorCode => StatusCode::UNAUTHORIZED,
        ErrorCode::PasswordChangeRequired
        | ErrorCode::TwoFactorSetupRequired
        | ErrorCode::ReauthRequired
        | ErrorCode::WrongPassword
        | ErrorCode::Forbidden
        | ErrorCode::OwnerOnly
        | ErrorCode::SelfEdit
        | ErrorCode::OwnerProtected
        | ErrorCode::DefaultServerKept
        | ErrorCode::Escalation
        | ErrorCode::Hierarchy
        | ErrorCode::InvalidSetupToken
        | ErrorCode::OriginMismatch
        | ErrorCode::ContentHidden
        | ErrorCode::FeatureLocked
        | ErrorCode::SftpListenPinned
        | ErrorCode::DiscordNoRole
        | ErrorCode::DiscordOtherAccount
        | ErrorCode::DiscordTwoFactorRequired
        | ErrorCode::NodeCapped
        | ErrorCode::PairingRefused
        | ErrorCode::HubIdentityMismatch => StatusCode::FORBIDDEN,
        ErrorCode::DiscordUnavailable | ErrorCode::LivekitUnavailable | ErrorCode::HubUnreachable => {
            StatusCode::BAD_GATEWAY
        }
        ErrorCode::NodeTimeout => StatusCode::GATEWAY_TIMEOUT,
        ErrorCode::NodeRelayTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        ErrorCode::NotFound
        | ErrorCode::ServerNotFound
        | ErrorCode::NodeNotFound
        | ErrorCode::CfgVersionNotFound
        | ErrorCode::BuildNotListed
        | ErrorCode::ArchivedBuildNotFound
        | ErrorCode::CrashNotFound
        | ErrorCode::CrashFileNotFound
        | ErrorCode::StartNotFound
        | ErrorCode::PlayerNotFound
        | ErrorCode::BanNotFound
        | ErrorCode::ResourceNotFound
        | ErrorCode::AllowlistRequestNotFound
        | ErrorCode::ApprovalNotFound
        | ErrorCode::PassNotFound
        | ErrorCode::NoMapImage
        | ErrorCode::CrashNoteNotFound
        | ErrorCode::RecordingNotFound
        | ErrorCode::FeatureDisabled => StatusCode::NOT_FOUND,
        ErrorCode::ContentNotKept => StatusCode::GONE,
        ErrorCode::Conflict
        | ErrorCode::NameTaken
        | ErrorCode::ServerIdTaken
        | ErrorCode::ServerNameTaken
        | ErrorCode::NodeIdTaken
        | ErrorCode::NodeNameTaken
        | ErrorCode::NodeOutdated
        | ErrorCode::NodeAlreadyPaired
        | ErrorCode::NodeNotPaired
        | ErrorCode::NodeUpToDate
        | ErrorCode::BanFromHub
        | ErrorCode::EndpointTaken
        | ErrorCode::AlreadySetUp
        | ErrorCode::LaunchNotConfigured
        | ErrorCode::ClothingRevisionMoved
        | ErrorCode::ClothingNothingToRollBack
        | ErrorCode::ClothingNotExportable
        | ErrorCode::ClothingPedUnavailable
        | ErrorCode::CrashNoteChanged
        | ErrorCode::ServerRunning
        | ErrorCode::ServerNotRunning
        | ErrorCode::ServerStopping
        | ErrorCode::ServerNotStarting
        | ErrorCode::StopNotHeld
        | ErrorCode::EntitiesNotListed
        | ErrorCode::EntitiesChanged
        | ErrorCode::EntitiesOutOfDate
        | ErrorCode::EntitiesDeleting
        | ErrorCode::CfgNotEditable
        | ErrorCode::CfgChanged
        | ErrorCode::NothingToSkip
        | ErrorCode::AlreadySkipped
        | ErrorCode::NothingToRestore
        | ErrorCode::NothingToDelay
        | ErrorCode::NoOneOff
        | ErrorCode::JobRunning
        | ErrorCode::NoJob
        | ErrorCode::JobCommitting
        | ErrorCode::AlreadyInstalled
        | ErrorCode::BuildNotInstalled
        | ErrorCode::BuildBroken
        | ErrorCode::NoScheduledRestart
        | ErrorCode::AlreadySelected
        | ErrorCode::NoPending
        | ErrorCode::BuildProtected
        | ErrorCode::ArchivedBuildProtected
        | ErrorCode::ArchiveBusy
        | ErrorCode::AlreadyKept
        | ErrorCode::BuildInUse
        | ErrorCode::KeyInUse
        | ErrorCode::CheckRunning
        | ErrorCode::PlanChanged
        | ErrorCode::ServerNotStopped
        | ErrorCode::ToolNotAvailable
        | ErrorCode::TexturesNotMeasured
        | ErrorCode::BackupRunning
        | ErrorCode::BackupNotConfigured
        | ErrorCode::BackupCopyUnavailable
        | ErrorCode::RestoreRunning
        | ErrorCode::RestoreNeedsStop
        | ErrorCode::RestoreUnavailable
        | ErrorCode::BanNotActive
        | ErrorCode::PlayerNotConnected
        | ErrorCode::ViewsNotStarted
        | ErrorCode::AlreadyApproved
        | ErrorCode::PassExists
        | ErrorCode::UpdateNotAvailable
        | ErrorCode::UpdateRunning
        | ErrorCode::NoUpdate
        | ErrorCode::UpdateRestarting
        | ErrorCode::UpdateBlocked
        | ErrorCode::ResourcesNotListed
        | ErrorCode::ResourceNameRefused
        | ErrorCode::ResourceBusy
        | ErrorCode::ResourceChanged
        | ErrorCode::DiscordNotConfigured
        | ErrorCode::LivekitNotConfigured
        | ErrorCode::DiscordWrongAddress
        | ErrorCode::DiscordAccount
        | ErrorCode::TwoFactorAlreadyEnabled
        | ErrorCode::TwoFactorNotEnabled
        | ErrorCode::TwoFactorEnforced => StatusCode::CONFLICT,
        ErrorCode::LaunchFailed
        | ErrorCode::DelayTooLong
        | ErrorCode::OneOffTooLate
        | ErrorCode::NotDownloadable
        | ErrorCode::EndOfLife
        | ErrorCode::KvpRollback
        | ErrorCode::NoBuildSelected
        | ErrorCode::CrashFileTooLarge
        | ErrorCode::SetupBlocked
        | ErrorCode::NewServerRefused
        | ErrorCode::InvalidRule
        | ErrorCode::InvalidPublicKey
        | ErrorCode::TooManyKeys
        | ErrorCode::TooManyPasses
        | ErrorCode::InvalidAccess
        | ErrorCode::InvalidFileSettings
        | ErrorCode::DiffTooLarge
        | ErrorCode::InvalidPlayersFile
        | ErrorCode::InvalidMapImage
        | ErrorCode::InvalidDropsSettings
        | ErrorCode::TooManyCrashNotes
        | ErrorCode::InvalidKnowledgeFile
        | ErrorCode::EditionInSetupOnly
        | ErrorCode::RestoreNotConfirmed => StatusCode::UNPROCESSABLE_ENTITY,
        ErrorCode::JsonRequired => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ErrorCode::UnknownHost => StatusCode::MISDIRECTED_REQUEST,
        ErrorCode::InvalidUsername
        | ErrorCode::PasswordTooShort
        | ErrorCode::PasswordTooLong
        | ErrorCode::PasswordUnchanged
        | ErrorCode::UnknownPermissions
        | ErrorCode::InvalidRoleName
        | ErrorCode::UnknownRoles
        | ErrorCode::InvalidDiscordSettings
        | ErrorCode::InvalidLivekitSettings
        | ErrorCode::InvalidDiscordLinks
        | ErrorCode::DiscordFlowExpired
        | ErrorCode::DiscordCancelled
        | ErrorCode::InvalidLaunchSettings
        | ErrorCode::CommandRefused
        | ErrorCode::InvalidRequest
        | ErrorCode::InvalidCfgText
        | ErrorCode::InvalidLicenceKey
        | ErrorCode::InvalidSftpListen
        | ErrorCode::InvalidSchedule
        | ErrorCode::InvalidArtifactSettings
        | ErrorCode::InvalidArchiveSettings
        | ErrorCode::InvalidImportFolder
        | ErrorCode::InvalidGlob
        | ErrorCode::AddressSearch
        | ErrorCode::InvalidSearch
        | ErrorCode::InvalidPlayersSettings
        | ErrorCode::InvalidBan
        | ErrorCode::InvalidBansSettings
        | ErrorCode::InvalidKick
        | ErrorCode::InvalidKickSettings
        | ErrorCode::InvalidMessage
        | ErrorCode::InvalidApproval
        | ErrorCode::InvalidAllowlistSettings
        | ErrorCode::InvalidPass
        | ErrorCode::InvalidMaintenanceSettings
        | ErrorCode::InvalidMapSettings
        | ErrorCode::TooManyEntities
        | ErrorCode::InvalidEntitiesSettings
        | ErrorCode::InvalidRecordingsSettings
        | ErrorCode::InvalidLogQuery
        | ErrorCode::InvalidCrashNote
        | ErrorCode::InvalidLogsSettings
        | ErrorCode::InvalidLogSearch
        | ErrorCode::LogSearchesFull
        | ErrorCode::InvalidClothingSettings
        | ErrorCode::ClothingEditRefused
        | ErrorCode::ClothingResourceUnreadable
        | ErrorCode::ClothingUploadRefused
        | ErrorCode::InvalidBackupSettings
        | ErrorCode::InvalidBackupDestination
        | ErrorCode::InvalidServerId
        | ErrorCode::InvalidServerName
        | ErrorCode::InvalidNodeId
        | ErrorCode::InvalidNodeName
        | ErrorCode::InvalidPairing
        | ErrorCode::LimitedObserverPermissions => StatusCode::BAD_REQUEST,
        ErrorCode::TooManyAttempts
        | ErrorCode::TooManySockets
        | ErrorCode::TooManyViews
        | ErrorCode::TooManyViewers
        | ErrorCode::TooManyCommands
        | ErrorCode::CheckTooSoon => StatusCode::TOO_MANY_REQUESTS,
        ErrorCode::Busy
        | ErrorCode::ShuttingDown
        | ErrorCode::CatalogUnavailable
        | ErrorCode::CatalogUnreadable
        | ErrorCode::ChangesUnavailable
        | ErrorCode::NodeOffline => StatusCode::SERVICE_UNAVAILABLE,
        ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
