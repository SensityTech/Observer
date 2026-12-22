//! The API's route table. Every route declares its gate here, next to its handler, and nothing
//! else adds routes to the API: what the table says is what the server enforces. Clippy holds
//! everyone to it: `Router::route` and its kin are disallowed outside `add` and the `/api` mount.

mod about;
mod account;
mod allowlist;
mod artifacts;
mod audit;
mod auth;
mod backups;
mod bans;
mod build_archive;
mod cfg;
mod changes;
mod clothing;
mod crash_knowledge;
mod debug;
mod diagnostics;
mod discord;
mod docs;
mod drops;
mod entities;
mod features;
mod files;
mod livekit;
mod logs;
mod maintenance;
mod map;
mod metrics;
mod moderation;
mod nodes;
pub(crate) use nodes::who;
mod players;
mod recordings;
mod resources;
mod schedule;
mod servers;
mod settings;
mod setup;
mod tools;
mod updates;
mod users;
mod views;

use axum::extract::State;
use axum::handler::Handler;
use axum::http::Method;
use axum::routing::{MethodFilter, MethodRouter, on};
use axum::{Json, Router, middleware};
use observer_domain::api::{Health, HealthStatus};
use observer_domain::error::ErrorCode;
use observer_domain::features::Feature;
use observer_domain::permissions::Permissions;

use crate::AppState;
use crate::error::Failure;
use crate::gate::{self, Gate, Guard};
use crate::{live, security};

/// What a hub relays to one of its nodes, relative to `/api`.
pub(crate) const RELAY: &str = "/nodes/{node}/servers/{server}/{*rest}";

pub(crate) struct Route {
    /// The handler already routes it; the feature gate and the tests that walk the table read it.
    pub method: Method,
    /// Relative to `/api`.
    pub path: &'static str,
    pub gate: Gate,
    handler: MethodRouter<AppState>,
}

#[rustfmt::skip]
#[expect(clippy::too_many_lines, reason = "every route of the API, read best as one table")]
pub(crate) fn routes() -> Vec<Route> {
    use Gate::{Account, Owner, Permission, PermissionReadsAudited, Public, Reauthenticated, ReauthenticatedOwner, Session, StrictlyReauthenticated, StrictlyReauthenticatedOwner, Ticket, TicketPermission};
    use Method as M;
    use Permissions as P;

    // What gives or takes a way in that outlives a session (accounts, roles, Discord's sign-in, file
    // access and its keys, a hub's nodes and this node's hub, two-factor authentication and how long
    // the password entered again lasts) takes it within the last ten minutes, whatever the owner
    // chose for the rest: a panel left signed in is never enough for it.
    // Listing accounts needs the permission; changing one needs the password again as well.
    let read_users = Permission(P::USERS_MANAGE);
    let change_users = StrictlyReauthenticated(P::USERS_MANAGE);
    let read_audit = Permission(P::AUDIT_VIEW);
    // The Discord application decides who outside Observer gets in, and with which roles: the
    // owner's alone, with the password again to change it or a role's links.
    let read_discord = Owner;
    let change_discord = StrictlyReauthenticatedOwner;
    // The LiveKit server's secret signs who may watch a player: the owner's alone, with the
    // password again to change it.
    let read_livekit = Owner;
    let change_livekit = StrictlyReauthenticatedOwner;
    // Groups decide which parts of the host are reachable, so they are the owner's to write, with
    // the launch settings' gate; a manager of file access gives and takes them away.
    let read_files = Permission(P::FILES_MANAGE);
    let change_files = StrictlyReauthenticated(P::FILES_MANAGE);
    // A pipeline's new key logs in as the pipeline.
    let issue_file_keys = StrictlyReauthenticatedOwner;
    // Launch settings choose what the host runs: the owner's alone, and their password again to
    // change them. The setup's checks, its folder listing and its search for servers read the
    // host's folders, which is the owner's alone too: posted, so a path never goes in an address
    // and a refusal is audited. Writing a new server on the host takes the password again.
    let read_launch = Owner;
    let edit_launch = ReauthenticatedOwner;
    let control = Permission(P::SERVER_CONTROL);
    // A command that stops the server or runs what Observer cannot read also takes SERVER_CONTROL,
    // which the handler checks once it has read the line.
    let command = Permission(P::CONSOLE_WRITE);
    let read_console = Permission(P::CONSOLE_VIEW);
    let logs = Permission(P::LOGS_DOWNLOAD);
    // Starting, stopping and restarting a resource, and having FXServer read its folders again:
    // one permission of their own, less than the console's, which runs any command.
    let resources = Permission(P::RESOURCES_CONTROL);
    // While FXServer is stopped, the Resources page reads its folder: names and versions, as the
    // dashboard shows them while it runs.
    let read_disk_resources = Permission(P::DASHBOARD_VIEW);
    // The schedule's settings take the password again; skipping, restoring or delaying its next
    // restart are operations, and so is a single restart, which is the server control's. One in
    // place of the schedule's next restart also takes SCHEDULE_MANAGE, which the handler checks.
    let plan = Permission(P::SCHEDULE_MANAGE);
    let edit_schedule = Reauthenticated(P::SCHEDULE_MANAGE);
    let dashboard = Permission(P::DASHBOARD_VIEW);
    // The clothing projects: reading them, changing them (every change goes in place at the next
    // start), and putting back the resource before the latest deployment. Listing the server's
    // resources a project could take over reads the server folder: it takes the manage permission.
    let read_clothing = Permission(P::CLOTHING_VIEW);
    let change_clothing = Permission(P::CLOTHING_MANAGE);
    let deploy_clothing = Permission(P::CLOTHING_DEPLOY);
    // Builds are chosen among those Cfx.re signed or the owner imported; installing, choosing,
    // deleting and the settings take the password again, cancelling only goes back. Bringing a
    // folder of the host in is the owner's alone. `now` also takes SERVER_CONTROL, which the
    // handler checks: it restarts the server.
    let builds = Permission(P::ARTIFACTS_VIEW);
    let manage_builds = Permission(P::ARTIFACTS_MANAGE);
    let change_builds = Reauthenticated(P::ARTIFACTS_MANAGE);
    // A crash's files hold FXServer's memory: the owner's alone, with the password again. What the
    // console showed before it takes the console's permission too.
    let dumps = ReauthenticatedOwner;
    let crash_console = Permission(P::DIAGNOSTICS_VIEW | P::CONSOLE_VIEW);
    // Names, licences and play time; identifiers and linked accounts need PLAYER_IDENTIFIERS_VIEW
    // too, which the service checks on what is asked. Retentions and erasures are the owner's.
    let players = Permission(P::PLAYERS_VIEW);
    let erase = ReauthenticatedOwner;
    // Bans are seen, made, edited and lifted under four permissions. The refusal message is a text
    // Observer shows players, so changing it takes the settings' permission and the password again;
    // the templates are saved with it, and read by whoever bans.
    let bans = Permission(P::BANS_VIEW);
    let ban = Permission(P::PLAYERS_BAN);
    let edit_ban = Permission(P::BANS_EDIT);
    let lift = Permission(P::BANS_LIFT);
    let read_ban_settings = Permission(P::SETTINGS_VIEW);
    let change_ban_settings = Reauthenticated(P::SETTINGS_MANAGE);
    // A kick, an announcement and a message to a player are three permissions. Kicking everyone
    // empties the server as a restart does, so it is the server control's. The kick message is
    // shown to players as the bans' message is: the settings' permission and the password again.
    let kick = Permission(P::PLAYERS_KICK);
    let announce = Permission(P::PLAYERS_ANNOUNCE);
    let message = Permission(P::PLAYERS_MESSAGE);
    // The allowlist's lists hold names and licences, the players' own; answering a request,
    // approving a licence or taking an approval back is its own permission. Its switch and its
    // message go by the rule of the bans' message.
    let allowlist = Permission(P::PLAYERS_VIEW);
    let admit = Permission(P::ALLOWLIST_MANAGE);
    // Maintenance closes the server to players as a stop does: turning it on or off is the server
    // control's, and so is reading the message players will get before doing it. That message and
    // the list of those who still get in go by the rule of the bans' message.
    let maintain = Permission(P::SERVER_CONTROL);
    // Where players stand is its own permission. The image comes from a host path, which is the
    // owner's to read, with the password again; the calibration and colours are settings.
    let map = Permission(P::PLAYERS_MAP);
    let map_image = ReauthenticatedOwner;
    let change_map = Reauthenticated(P::SETTINGS_MANAGE);
    // The server's entities are seen under one permission and deleted under another. Who owns
    // one is told only to who also sees the live map, which the service checks. How often the
    // server lists them is a setting.
    // What a player sees, live: who may watch also sees who else does. The view itself is a
    // websocket, whose ticket stands in for the session key.
    let watch = Permission(P::PLAYERS_WATCH);
    let watch_player = TicketPermission(P::PLAYERS_WATCH);
    let entities = Permission(P::ENTITIES_VIEW);
    let delete_entities = Permission(P::ENTITIES_DELETE);
    let read_entities_settings = Permission(P::SETTINGS_VIEW);
    let change_entities = Reauthenticated(P::SETTINGS_MANAGE);
    // What marked players saw before a death: seeing the recordings and the marks is one
    // permission, marking, keeping and deleting another. How long the games keep their view and
    // how many recordings stay are settings.
    let recordings = Permission(P::RECORDINGS_VIEW);
    let manage_recordings = Permission(P::RECORDINGS_MANAGE);
    let read_recordings_settings = Permission(P::SETTINGS_VIEW);
    let change_recordings = Reauthenticated(P::SETTINGS_MANAGE);
    // The log channels under their permission; which lines of the private channels a caller
    // sees, the service decides from the same permissions. The retention and which channels are
    // private are settings.
    let log_lines = Permission(P::LOGS_VIEW);
    let export_logs = Permission(P::LOGS_EXPORT);
    let read_logs_settings = Permission(P::SETTINGS_VIEW);
    let change_logs = Reauthenticated(P::SETTINGS_MANAGE);
    // Statistics name nobody; the log, its export and reason groups are `PLAYERS_VIEW`'s.
    let drops = Permission(P::DROPS_VIEW);
    // The crash knowledge is read with the statistics; writing, importing and exporting it, which
    // shares the server's entries with others, take its own permission.
    let write_notes = Permission(P::CRASH_NOTES_WRITE);
    // What changed between starts: the history for its permission, the contents behind the critical
    // one, a refused read of them audited; the settings, the purge and a full verification are the
    // owner's, with the password again to change anything.
    let changes = Permission(P::CHANGES_VIEW);
    let contents = PermissionReadsAudited(P::CHANGES_CONTENT);
    // The server tools read the whole server folder, which is the owner's; a fix, an undo or the
    // settings write into it, now or at every start, so they take the password again.
    let read_tools = Owner;
    let change_tools = ReauthenticatedOwner;
    // `observer.toml` names the host's folders and addresses; the panel only reads it.
    let read_bootstrap = Owner;
    // A feature turned on may open a port or read the host's folders: the owner's alone, as the
    // launch settings are.
    let read_features = Permission(P::SETTINGS_VIEW);
    let read_debug = Permission(P::DIAGNOSTICS_VIEW);
    let judge_hosts = Owner;
    // A capture types the profiler's commands into the console, which whoever may type commands
    // could do by hand.
    let profile = Permission(P::CONSOLE_WRITE);
    let switch_features = ReauthenticatedOwner;
    // A backup is the whole game database. Seeing the backups and starting one are permissions;
    // taking one out takes the critical one and the password again. The settings and destinations
    // decide what is dumped and where the database goes, so they are the owner's, with the password
    // again to change them; their tests reach hosts anyone could name, the owner's alone too.
    let read_backups = Permission(P::BACKUPS_VIEW);
    let run_backups = Permission(P::BACKUPS_RUN);
    let download_backups = Reauthenticated(P::BACKUPS_DOWNLOAD);
    let test_backups = Owner;
    let change_backups = ReauthenticatedOwner;
    // A restore writes a backup over the whole game database: the critical permission and the
    // password again, to begin one or to stop it half-way.
    let restore_backups = Reauthenticated(P::BACKUPS_RESTORE);
    // A release replaces the executable the host runs: the owner's alone, with the password again
    // to install one, or to let newer ones install by themselves. Reading and checking reach
    // GitHub only, with nothing of the owner's.
    let read_updates = Owner;
    let install_update = ReauthenticatedOwner;
    // The build archive is Observer's: what a server's builds take, held on every server. Its
    // folder and the owner's archives and folders are host paths: the owner's, with the password
    // again, as an import into the artifacts folder is. Removing a build Cfx.re no longer offers
    // loses it for good: the password again.
    let read_archive = Permission(P::ARTIFACTS_VIEW);
    let manage_archive = Permission(P::ARTIFACTS_MANAGE);
    let remove_archived = Reauthenticated(P::ARTIFACTS_MANAGE);
    let change_archive = ReauthenticatedOwner;
    vec![
        route(M::GET,    "/health",                     Public,       health),
        route(M::GET,    "/setup",                      Public,       setup::status),
        route(M::POST,   "/setup",                      Public,       setup::complete),
        route(M::POST,   "/auth/login",                 Public,       auth::login),
        route(M::POST,   "/auth/logout",                Account,      auth::logout),
        route(M::GET,    "/auth/me",                    Account,      auth::me),
        route(M::POST,   "/auth/reauth",                Session,      auth::reauth),
        route(M::POST,   "/auth/ws-ticket",             Session,      auth::ws_ticket),
        // Signing in with Discord: the sign-in page asks whether it may, starts it, Discord sends
        // the browser back, and the page collects its session. A Discord account confirms who it
        // is through Discord where others enter their password.
        route(M::GET,    "/auth/discord",               Public,       discord::sign_in),
        route(M::POST,   "/auth/discord/start",         Public,       discord::start),
        route(M::GET,    "/auth/discord/callback",      Public,       discord::callback),
        route(M::POST,   "/auth/discord/finish",        Public,       discord::finish),
        route(M::POST,   "/auth/discord/reauth",        Session,      discord::reauth),
        route(M::GET,    "/settings/discord",           read_discord,   discord::settings),
        route(M::PUT,    "/settings/discord",           change_discord, discord::change_settings),
        route(M::DELETE, "/settings/discord",           change_discord, discord::remove_settings),
        route(M::GET,    "/settings/discord/roles",     read_discord,   discord::guild_roles),
        route(M::PUT,    "/roles/{id}/discord",         change_discord, discord::set_links),
        route(M::GET,    "/settings/livekit",           read_livekit,   livekit::settings),
        route(M::PUT,    "/settings/livekit",           change_livekit, livekit::change_settings),
        route(M::DELETE, "/settings/livekit",           change_livekit, livekit::remove_settings),
        route(M::GET,    "/ws",                         Ticket,       live::open),
        route(M::POST,   "/account/password",           Account,      account::change_password),
        route(M::PUT,    "/account/language",           Session,      account::set_language),
        route(M::GET,    "/account/sessions",           Session,      account::sessions),
        route(M::GET,    "/account/files",              Session,      files::my_access),
        // A key added logs in as its holder: the password again first.
        route(M::POST,   "/account/files/keys",         StrictlyReauthenticated(P::NONE), files::add_key),
        route(M::DELETE, "/account/files/keys/{id}",    Session,      files::remove_key),
        route(M::DELETE, "/account/sessions/{id}",      Session,      account::revoke_session),
        // Setting two-factor authentication up stays open to an account the owner asks to: it
        // asks for the password in its body. Turning it off and new recovery codes ask for the
        // password and a code: the password alone never stands for the phone.
        route(M::GET,    "/account/two-factor",         Account,      account::two_factor),
        route(M::POST,   "/account/two-factor/setup",   Account,      account::start_two_factor),
        route(M::POST,   "/account/two-factor/confirm", Account,      account::confirm_two_factor),
        route(M::POST,   "/account/two-factor/recovery-codes", Session, account::recovery_codes),
        route(M::POST,   "/account/two-factor/disable", Session,      account::disable_two_factor),
        route(M::GET,    "/settings/two-factor",        Owner,        account::two_factor_settings),
        route(M::PUT,    "/settings/two-factor",        StrictlyReauthenticatedOwner, account::change_two_factor_settings),
        route(M::GET,    "/settings/reauthentication",  Owner,        account::reauth_settings),
        route(M::PUT,    "/settings/reauthentication",  StrictlyReauthenticatedOwner, account::change_reauth_settings),
        route(M::GET,    "/permissions",                read_users,   users::catalog),
        route(M::GET,    "/users",                      read_users,   users::list),
        route(M::POST,   "/users",                      change_users, users::create),
        route(M::PATCH,  "/users/{id}",                 change_users, users::update),
        route(M::DELETE, "/users/{id}",                 change_users, users::delete),
        route(M::POST,   "/users/{id}/reset-password",  change_users, users::reset_password),
        route(M::POST,   "/users/{id}/revoke-sessions", change_users, users::revoke_sessions),
        route(M::GET,    "/roles",                      read_users,   users::roles),
        route(M::POST,   "/roles",                      change_users, users::create_role),
        route(M::PATCH,  "/roles/{id}",                 change_users, users::update_role),
        route(M::DELETE, "/roles/{id}",                 change_users, users::delete_role),
        route(M::GET,    "/audit",                      read_audit,   audit::page),
        route(M::GET,    "/audit/export.csv",           read_audit,   audit::export),
        route(M::GET,    "/audit/nodes",                read_audit,   nodes::audit),
        route(M::GET,    "/servers/{server}/files/groups",      read_files,   files::groups),
        route(M::POST,   "/servers/{server}/files/groups",      edit_launch,  files::create_group),
        route(M::PUT,    "/servers/{server}/files/groups/{id}", edit_launch,  files::update_group),
        route(M::DELETE, "/servers/{server}/files/groups/{id}", edit_launch,  files::delete_group),
        route(M::PUT,    "/files/accesses/users/{id}",         change_files, files::set_user_groups),
        route(M::GET,    "/files/accesses",                    read_files,   files::accesses),
        route(M::POST,   "/files/services",                    issue_file_keys, files::create_service),
        // Taking from a pipeline is any manager's; giving it more, a new key included, the
        // owner's, which the service checks on what changes. Its keys are revoked even while SFTP
        // is off.
        route(M::PATCH,  "/files/services/{id}",               change_files, files::update_service),
        route(M::DELETE, "/files/services/{id}",               change_files, files::delete_service),
        route(M::POST,   "/files/services/{id}/key",           issue_file_keys, files::rotate_service_key),
        route(M::DELETE, "/files/services/{id}/key",           change_files, files::revoke_service_key),
        // Who is logged in over SFTP now, and ending one of them: a manager of file access's.
        route(M::GET,    "/files/sessions",                    read_files,   files::sessions),
        route(M::DELETE, "/files/sessions/{id}",               change_files, files::close_session),
        // What every session shares: the upload rate, the disk floor, the connections before
        // login. The owner's, as the groups are.
        route(M::GET,    "/files/settings",                    read_files,   files::settings),
        route(M::PUT,    "/files/settings",                    edit_launch,  files::change_settings),
        // Every account sees which servers there are, to choose one in the panel. A server more
        // is code run on the host, as launch settings are: the owner's, with the password again.
        route(M::GET,    "/servers",                     Session,      servers::list),
        route(M::POST,   "/settings/servers",            edit_launch,  servers::add),
        route(M::PUT,    "/settings/servers",            edit_launch,  servers::reorder),
        route(M::PATCH,  "/settings/servers/{id}",       edit_launch,  servers::rename),
        route(M::DELETE, "/settings/servers/{id}",       edit_launch,  servers::remove),
        // A hub's nodes. Every account sees them, as it sees the servers; a node more or less is
        // code another host runs for this one: the owner's, with the password again. What goes to
        // a node's server is decided by the node, which runs the route's own gate there.
        route(M::GET,    "/nodes",                       Session,      nodes::list),
        route(M::POST,   "/nodes",                       StrictlyReauthenticatedOwner, nodes::add),
        route(M::POST,   "/nodes/{node}/pairing",        StrictlyReauthenticatedOwner, nodes::renew),
        route(M::DELETE, "/nodes/{node}",                StrictlyReauthenticatedOwner, nodes::remove),
        route(M::POST,   "/nodes/{node}/update",         ReauthenticatedOwner, nodes::request_update),
        route(M::GET,    RELAY,                          Session,      nodes::relay),
        route(M::POST,   RELAY,                          Session,      nodes::relay),
        route(M::PUT,    RELAY,                          Session,      nodes::relay),
        route(M::PATCH,  RELAY,                          Session,      nodes::relay),
        route(M::DELETE, RELAY,                          Session,      nodes::relay),
        // This Observer as a node: what its hub may do is the owner's, with the password again.
        route(M::GET,    "/settings/node",               Owner,        nodes::link),
        route(M::POST,   "/settings/node/pair",          StrictlyReauthenticatedOwner, nodes::pair),
        route(M::DELETE, "/settings/node/pair",          StrictlyReauthenticatedOwner, nodes::unpair),
        route(M::PUT,    "/settings/node",               StrictlyReauthenticatedOwner, nodes::change_settings),
        route(M::GET,    "/servers/{server}/launch",     read_launch,  servers::launch_settings),
        route(M::PUT,    "/servers/{server}/launch",     edit_launch,  servers::change_launch_settings),
        route(M::GET,    "/servers/{server}/launch/cfg-convars", read_launch, servers::cfg_convars),
        route(M::GET,    "/convars",                    read_launch,  servers::convar_catalog),
        route(M::POST,   "/servers/{server}/setup/folder", read_launch, servers::check_folder),
        route(M::POST,   "/servers/{server}/setup/cfg",    read_launch, servers::check_cfg),
        route(M::POST,   "/servers/{server}/setup/folders",  read_launch, servers::list_folders),
        route(M::POST,   "/servers/{server}/setup/files",    read_launch, servers::list_files),
        route(M::POST,   "/servers/{server}/setup/cfg/text", read_launch, servers::cfg_text),
        route(M::PUT,    "/servers/{server}/setup/licence", edit_launch, servers::set_licence_key),
        route(M::POST,   "/servers/{server}/setup/discover", read_launch, servers::discover),
        route(M::GET,    "/servers/{server}/setup/prerequisites", read_launch, servers::prerequisites),
        route(M::POST,   "/servers/{server}/setup/new/check", read_launch, servers::check_new_server),
        route(M::POST,   "/servers/{server}/setup/new",    edit_launch, servers::create_server),
        route(M::PUT,    "/servers/{server}/setup",        edit_launch, servers::save_setup),
        route(M::GET,    "/servers/{server}/cfg",          read_launch, cfg::document),
        route(M::PUT,    "/servers/{server}/cfg",          edit_launch, cfg::save),
        route(M::POST,   "/servers/{server}/cfg/check",    read_launch, cfg::check),
        route(M::POST,   "/servers/{server}/cfg/diff",     read_launch, cfg::diff),
        route(M::GET,    "/servers/{server}/cfg/versions", read_launch, cfg::versions),
        route(M::GET,    "/servers/{server}/cfg/versions/{id}",         read_launch, cfg::version_diff),
        route(M::POST,   "/servers/{server}/cfg/versions/{id}/restore", edit_launch, cfg::restore),
        route(M::POST,   "/servers/{server}/start",      control,      servers::start),
        route(M::POST,   "/servers/{server}/start/extend", control,    servers::extend_start),
        route(M::GET,    "/servers/{server}/start/warnings", read_tools, servers::start_warnings),
        route(M::POST,   "/servers/{server}/stop",       control,      servers::stop),
        route(M::POST,   "/servers/{server}/stop/now",   control,      servers::stop_now),
        route(M::POST,   "/servers/{server}/restart",    control,      servers::restart),
        route(M::POST,   "/servers/{server}/console",    command,      servers::command),
        route(M::GET,    "/servers/{server}/console/words",       command, servers::console_words),
        route(M::GET,    "/servers/{server}/console/logs",        logs, servers::log_files),
        route(M::GET,    "/servers/{server}/console/findings",    read_console, servers::console_findings),
        route(M::GET,    "/servers/{server}/console/logs/{name}", logs, servers::download_log),
        route(M::POST,   "/servers/{server}/resources/start",   resources, resources::start),
        route(M::POST,   "/servers/{server}/resources/stop",    resources, resources::stop),
        route(M::POST,   "/servers/{server}/resources/restart", resources, resources::restart),
        route(M::POST,   "/servers/{server}/resources/rescan",  resources, resources::rescan),
        route(M::GET,    "/servers/{server}/resources/disk",    read_disk_resources, resources::disk),
        route(M::PUT,    "/servers/{server}/schedule",       edit_schedule, schedule::change),
        route(M::POST,   "/servers/{server}/schedule/skip",  plan,          schedule::skip),
        route(M::DELETE, "/servers/{server}/schedule/skip",  plan,          schedule::restore),
        route(M::POST,   "/servers/{server}/schedule/delay", plan,          schedule::delay),
        route(M::PUT,    "/servers/{server}/schedule/once",  control,       schedule::restart_once),
        route(M::DELETE, "/servers/{server}/schedule/once",  control,       schedule::cancel_once),
        route(M::GET,    "/servers/{server}/metrics/series",             dashboard,    metrics::series),
        route(M::GET,    "/servers/{server}/artifacts/catalog",        builds,        artifacts::catalog),
        route(M::POST,   "/servers/{server}/artifacts/install",        change_builds, artifacts::install),
        route(M::POST,   "/servers/{server}/artifacts/import",         edit_launch,   artifacts::import),
        route(M::DELETE, "/servers/{server}/artifacts/job",            manage_builds, artifacts::cancel_job),
        route(M::PUT,    "/servers/{server}/artifacts/selection",      change_builds, artifacts::select),
        route(M::DELETE, "/servers/{server}/artifacts/pending",        manage_builds, artifacts::cancel_pending),
        route(M::DELETE, "/servers/{server}/artifacts/builds/{build}", change_builds, artifacts::delete),
        route(M::GET,    "/servers/{server}/artifacts/cleanup",        manage_builds, artifacts::cleanup_preview),
        route(M::POST,   "/servers/{server}/artifacts/cleanup",        change_builds, artifacts::cleanup),
        route(M::PUT,    "/servers/{server}/artifacts/settings",       change_builds, artifacts::change_settings),
        route(M::GET,    "/servers/{server}/metrics/threads",            dashboard,    metrics::threads),
        route(M::GET,    "/servers/{server}/metrics/growth",             dashboard,    metrics::growth),
        route(M::GET,    "/servers/{server}/metrics/timeline",           dashboard,    metrics::timeline),
        route(M::GET,    "/servers/{server}/metrics/events",             dashboard,    metrics::events),
        route(M::PUT,    "/servers/{server}/metrics/links",              drops,        metrics::link),
        route(M::GET,    "/servers/{server}/metrics/frames",             dashboard,    metrics::frames),
        route(M::GET,    "/servers/{server}/metrics/hours",              dashboard,    metrics::hours),
        route(M::GET,    "/servers/{server}/metrics/runs",               dashboard,    metrics::runs),
        route(M::GET,    "/servers/{server}/metrics/starts",             dashboard,    metrics::starts),
        route(M::GET,    "/servers/{server}/metrics/starts/{id}",        dashboard,    metrics::start),
        route(M::GET,    "/about",                      Session,      about::about),
        route(M::GET,    "/about/licences",             Session,      about::licences),
        route(M::GET,    "/docs/integration",           Session,      docs::integration),
        route(M::GET,    "/servers/{server}/crashes/{id}/console",      crash_console, diagnostics::console),
        route(M::GET,    "/servers/{server}/crashes/{id}/files/{name}", dumps,         diagnostics::download_file),
        route(M::DELETE, "/servers/{server}/crashes/{id}/files",        dumps,         diagnostics::delete_files),
        route(M::GET,    "/servers/{server}/players",           players, players::page),
        route(M::GET,    "/servers/{server}/players/online",    players, players::online),
        route(M::GET,    "/servers/{server}/players/community", players, players::community),
        route(M::GET,    "/servers/{server}/players/settings",  Owner,   players::settings),
        route(M::PUT,    "/servers/{server}/players/settings",  erase,   players::change_settings),
        route(M::GET,    "/servers/{server}/players/import",    Owner,   players::import_status),
        route(M::POST,   "/servers/{server}/players/import",    erase,   players::import),
        route(M::GET,    "/servers/{server}/players/map",                      map,        map::view),
        route(M::PUT,    "/servers/{server}/players/map/settings",             change_map, map::change_settings),
        route(M::GET,    "/servers/{server}/players/map/image",                map,        map::image),
        route(M::GET,    "/servers/{server}/players/map/tiles/{zoom}/{x}/{y}", map,        map::tile),
        route(M::PUT,    "/servers/{server}/players/map/image",                map_image,  map::set_image),
        route(M::DELETE, "/servers/{server}/players/map/image",                map_image,  map::remove_image),
        route(M::GET,    "/servers/{server}/views",             watch,                  views::list),
        route(M::GET,    "/servers/{server}/views/status",      watch,                  views::status),
        route(M::GET,    "/servers/{server}/views/{id}",        watch_player,           views::watch),
        route(M::GET,    "/servers/{server}/entities",          entities,               entities::page),
        route(M::GET,    "/servers/{server}/entities/map",      entities,               entities::map),
        route(M::POST,   "/servers/{server}/entities/delete",   delete_entities,        entities::delete),
        route(M::GET,    "/servers/{server}/entities/settings", read_entities_settings, entities::settings),
        route(M::PUT,    "/servers/{server}/entities/settings", change_entities,        entities::change_settings),
        route(M::GET,    "/servers/{server}/recordings",                   recordings,               recordings::list),
        route(M::GET,    "/servers/{server}/recordings/settings",          read_recordings_settings, recordings::settings),
        route(M::PUT,    "/servers/{server}/recordings/settings",          change_recordings,        recordings::change_settings),
        route(M::GET,    "/servers/{server}/recordings/marks",             recordings,               recordings::marks),
        route(M::PUT,    "/servers/{server}/recordings/marks/{license}",   manage_recordings,        recordings::mark),
        route(M::DELETE, "/servers/{server}/recordings/marks/{license}",   manage_recordings,        recordings::unmark),
        route(M::GET,    "/servers/{server}/recordings/{id}",              recordings,               recordings::get),
        route(M::DELETE, "/servers/{server}/recordings/{id}",              manage_recordings,        recordings::delete),
        route(M::PUT,    "/servers/{server}/recordings/{id}/kept",         manage_recordings,        recordings::set_kept),
        route(M::GET,    "/servers/{server}/recordings/{id}/{role}",       recordings,               recordings::part),
        route(M::GET,    "/servers/{server}/logs",          log_lines,          logs::page),
        route(M::GET,    "/servers/{server}/logs/channels", log_lines,          logs::channels),
        route(M::GET,    "/servers/{server}/logs/settings", read_logs_settings, logs::settings),
        route(M::PUT,    "/servers/{server}/logs/settings", change_logs,        logs::change_settings),
        route(M::GET,    "/servers/{server}/logs/export",   export_logs,        logs::export),
        // Each account's own, and those shared, which show only the lines their reader reads.
        route(M::GET,    "/servers/{server}/logs/searches",      log_lines, logs::searches),
        route(M::POST,   "/servers/{server}/logs/searches",      log_lines, logs::save_search),
        route(M::PUT,    "/servers/{server}/logs/searches/{id}", log_lines, logs::change_search),
        route(M::DELETE, "/servers/{server}/logs/searches/{id}", log_lines, logs::delete_search),
        route(M::GET,    "/servers/{server}/clothing",                                  read_clothing,   clothing::overview),
        route(M::POST,   "/servers/{server}/clothing",                                  change_clothing, clothing::create),
        route(M::GET,    "/servers/{server}/clothing/catalog",                          read_clothing,   clothing::catalog),
        route(M::GET,    "/servers/{server}/clothing/settings",                         read_clothing,   clothing::settings),
        route(M::GET,    "/servers/{server}/clothing/search",                           read_clothing,   clothing::search),
        route(M::PUT,    "/servers/{server}/clothing/settings",                         change_clothing, clothing::change_settings),
        route(M::POST,   "/servers/{server}/clothing/prune",                            change_clothing, clothing::prune),
        route(M::POST,   "/servers/{server}/clothing/store/check",                      change_clothing, clothing::check_store),
        route(M::GET,    "/servers/{server}/clothing/ped/{gender}",                     read_clothing,   clothing::ped),
        route(M::GET,    "/servers/{server}/clothing/ped/{gender}/body.glb",            read_clothing,   clothing::ped_body),
        route(M::POST,   "/servers/{server}/clothing/ped/{gender}/{upload}",            change_clothing, clothing::set_ped),
    route(M::POST,   "/servers/{server}/clothing/ped-clips/{upload}",               change_clothing, clothing::set_ped_clips),
        route(M::GET,    "/servers/{server}/clothing/candidates",                       change_clothing, clothing::candidates),
        route(M::POST,   "/servers/{server}/clothing/take-over",                        change_clothing, clothing::take_over),
        route(M::POST,   "/servers/{server}/clothing/uploads",                          change_clothing, clothing::new_upload),
        route(M::PUT,    "/servers/{server}/clothing/uploads/{upload}/files",           change_clothing, clothing::upload_file),
        route(M::PUT,    "/servers/{server}/clothing/uploads/{upload}/archive",         change_clothing, clothing::upload_part),
        route(M::POST,   "/servers/{server}/clothing/uploads/{upload}/archive/open",    change_clothing, clothing::open_archive),
        route(M::GET,    "/servers/{server}/clothing/{id}",                             read_clothing,   clothing::project),
        route(M::DELETE, "/servers/{server}/clothing/{id}",                             change_clothing, clothing::delete),
        route(M::POST,   "/servers/{server}/clothing/{id}/edits",                       change_clothing, clothing::edits),
        route(M::POST,   "/servers/{server}/clothing/{id}/undo",                        change_clothing, clothing::undo),
        route(M::POST,   "/servers/{server}/clothing/{id}/redo",                        change_clothing, clothing::redo),
        route(M::GET,    "/servers/{server}/clothing/{id}/versions",                    read_clothing,   clothing::versions),
        route(M::GET,    "/servers/{server}/clothing/{id}/versions/{version}",          read_clothing,   clothing::version),
        route(M::POST,   "/servers/{server}/clothing/{id}/versions/{version}/restore",  change_clothing, clothing::restore_version),
        route(M::GET,    "/servers/{server}/clothing/{id}/trash",                       read_clothing,   clothing::trash),
        route(M::POST,   "/servers/{server}/clothing/{id}/trash/{entry}/restore",       change_clothing, clothing::restore_from_trash),
        route(M::GET,    "/servers/{server}/clothing/{id}/deployments",                 read_clothing,   clothing::deployments),
        route(M::POST,   "/servers/{server}/clothing/{id}/rollback",                    deploy_clothing, clothing::rollback),
        route(M::GET,    "/servers/{server}/clothing/{id}/imports/{upload}",            change_clothing, clothing::analyse_import),
        route(M::POST,   "/servers/{server}/clothing/{id}/imports/{upload}/apply",      change_clothing, clothing::apply_import),
        route(M::GET,    "/servers/{server}/clothing/{id}/formats",                     read_clothing,   clothing::formats),
        route(M::POST,   "/servers/{server}/clothing/{id}/formats/preview",             read_clothing,   clothing::preview_format),
        route(M::POST,   "/servers/{server}/clothing/{id}/packs/plan",                  read_clothing,   clothing::plan_packs),
        route(M::POST,   "/servers/{server}/clothing/{id}/textures/optimise",           change_clothing, clothing::optimise_textures),
        route(M::POST,   "/servers/{server}/clothing/{id}/models/clean",                change_clothing, clothing::clean_models),
        route(M::POST,   "/servers/{server}/clothing/{id}/models/change",               change_clothing, clothing::change_models),
        route(M::POST,   "/servers/{server}/clothing/{id}/models/levels",               read_clothing,   clothing::preview_levels),
        route(M::POST,   "/servers/{server}/clothing/{id}/models/embedded/{upload}",    change_clothing, clothing::replace_embedded),
        route(M::GET,    "/servers/{server}/clothing/{id}/assets/{digest}/model.glb",   read_clothing,   clothing::model),
        route(M::GET,    "/servers/{server}/clothing/{id}/assets/{digest}/texture.png", read_clothing,   clothing::texture),
        route(M::GET,    "/servers/{server}/clothing/{id}/assets/{digest}/thumb.png",   read_clothing,   clothing::thumbnail),
        route(M::POST,   "/servers/{server}/clothing/{id}/items/{item}/enhanced/{upload}", change_clothing, clothing::attach_enhanced),
        route(M::POST,   "/servers/{server}/clothing/{id}/items/{item}/linked/{upload}",   change_clothing, clothing::attach_linked),
        route(M::POST,   "/servers/{server}/clothing/{id}/items/{item}/textures/{upload}", change_clothing, clothing::attach_textures),
        route(M::GET,    "/servers/{server}/clothing/{id}/assets/{digest}/file",        read_clothing,   clothing::asset_file),
        route(M::GET,    "/servers/{server}/clothing/{id}/items/{item}/vestfile",       read_clothing,   clothing::export_vestfile),
        route(M::GET,    "/servers/{server}/clothing/{id}/export.zip",                  read_clothing,   clothing::export_zip),
        route(M::POST,   "/servers/{server}/clothing/{id}/packages/{upload}",           change_clothing, clothing::import_packages),
        route(M::GET,    "/servers/{server}/players/{id}",      players, players::profile),
        route(M::GET,    "/servers/{server}/players/{id}/bans", bans,    bans::of_player),
        route(M::GET,    "/servers/{server}/bans",              bans,    bans::page),
        route(M::POST,   "/servers/{server}/bans",              ban,     bans::create),
        route(M::GET,    "/servers/{server}/bans/settings",     read_ban_settings,   bans::settings),
        route(M::PUT,    "/servers/{server}/bans/settings",     change_ban_settings, bans::change_settings),
        route(M::GET,    "/servers/{server}/bans/templates",    ban,     bans::templates),
        route(M::PATCH,  "/servers/{server}/bans/{code}",       edit_ban, bans::edit),
        route(M::POST,   "/servers/{server}/bans/{code}/lift",  lift,    bans::lift),
        route(M::POST,   "/servers/{server}/kicks",             kick,     moderation::kick),
        route(M::POST,   "/servers/{server}/kicks/all",         control,  moderation::kick_all),
        route(M::GET,    "/servers/{server}/kicks/settings",    read_ban_settings,   moderation::settings),
        route(M::PUT,    "/servers/{server}/kicks/settings",    change_ban_settings, moderation::change_settings),
        route(M::GET,    "/servers/{server}/moderation/counts", dashboard, moderation::counts),
        route(M::POST,   "/servers/{server}/announcements",     announce, moderation::announce),
        route(M::POST,   "/servers/{server}/messages",          message,  moderation::message),
        route(M::GET,    "/servers/{server}/allowlist/requests",                allowlist, allowlist::requests),
        route(M::POST,   "/servers/{server}/allowlist/requests/deny",           admit,     allowlist::deny_requests),
        route(M::POST,   "/servers/{server}/allowlist/requests/{code}/approve", admit,     allowlist::approve_request),
        route(M::DELETE, "/servers/{server}/allowlist/requests/{code}",         admit,     allowlist::deny_request),
        route(M::GET,    "/servers/{server}/allowlist/approved",                allowlist, allowlist::approved),
        route(M::POST,   "/servers/{server}/allowlist/approved",                admit,     allowlist::approve),
        route(M::DELETE, "/servers/{server}/allowlist/approved/{id}",           admit,     allowlist::remove_approval),
        route(M::GET,    "/servers/{server}/allowlist/settings",     read_ban_settings,   allowlist::settings),
        route(M::PUT,    "/servers/{server}/allowlist/settings",     change_ban_settings, allowlist::change_settings),
        route(M::GET,    "/servers/{server}/maintenance",                maintain,            maintenance::preview),
        route(M::PUT,    "/servers/{server}/maintenance",                maintain,            maintenance::set),
        route(M::GET,    "/servers/{server}/maintenance/settings",       read_ban_settings,   maintenance::settings),
        route(M::PUT,    "/servers/{server}/maintenance/settings",       change_ban_settings, maintenance::change_settings),
        route(M::GET,    "/servers/{server}/maintenance/passes",         read_ban_settings,   maintenance::passes),
        route(M::POST,   "/servers/{server}/maintenance/passes",         change_ban_settings, maintenance::add_pass),
        route(M::DELETE, "/servers/{server}/maintenance/passes/{id}",    change_ban_settings, maintenance::remove_pass),
        route(M::GET,    "/servers/{server}/drops/summary",     drops,   drops::summary),
        route(M::GET,    "/servers/{server}/drops/series",      drops,   drops::series),
        route(M::GET,    "/servers/{server}/drops/signatures",  drops,   drops::signatures),
        route(M::GET,    "/servers/{server}/drops/resources",   drops,   drops::resources),
        route(M::GET,    "/servers/{server}/drops/changes",     drops,   drops::changes),
        route(M::GET,    "/servers/{server}/drops/uptime",      drops,   drops::uptime),
        route(M::GET,    "/servers/{server}/drops/rates.csv",   drops,   drops::export_rates),
        route(M::GET,    "/servers/{server}/drops/crash",       drops,   drops::crash),
        route(M::GET,    "/servers/{server}/drops/sessions",    drops,   drops::sessions),
        route(M::GET,    "/servers/{server}/drops/effects",     drops,   drops::effects),
        route(M::GET,    "/servers/{server}/drops/log",         players, drops::log),
        route(M::GET,    "/servers/{server}/drops/log.csv",     players, drops::export_log),
        route(M::GET,    "/servers/{server}/drops/settings",    Owner,   drops::settings),
        route(M::PUT,    "/servers/{server}/drops/settings",    erase,   drops::change_settings),
        route(M::DELETE, "/servers/{server}/players/{id}",      erase,   players::forget),
        route(M::GET,    "/servers/{server}/crash-knowledge",                         drops,       crash_knowledge::list),
        route(M::POST,   "/servers/{server}/crash-knowledge",                         write_notes, crash_knowledge::create),
        route(M::GET,    "/servers/{server}/crash-knowledge/explain",                 drops,       crash_knowledge::explain),
        route(M::GET,    "/servers/{server}/crash-knowledge/export",                  write_notes, crash_knowledge::export),
        route(M::POST,   "/servers/{server}/crash-knowledge/import/preview",          write_notes, crash_knowledge::preview),
        route(M::POST,   "/servers/{server}/crash-knowledge/import",                  write_notes, crash_knowledge::import),
        route(M::PUT,    "/servers/{server}/crash-knowledge/{id}",                    write_notes, crash_knowledge::edit),
        route(M::DELETE, "/servers/{server}/crash-knowledge/{id}",                    write_notes, crash_knowledge::delete),
        route(M::GET,    "/servers/{server}/crash-knowledge/{id}/findings",           drops,       crash_knowledge::findings),
        route(M::POST,   "/servers/{server}/crash-knowledge/{id}/findings",           write_notes, crash_knowledge::add_finding),
        route(M::DELETE, "/servers/{server}/crash-knowledge/{id}/findings/{finding}", write_notes, crash_knowledge::delete_finding),
        route(M::GET,    "/servers/{server}/changes",          changes,  changes::compare),
        route(M::GET,    "/servers/{server}/changes/starts",   changes,  changes::starts),
        route(M::GET,    "/servers/{server}/changes/resource", changes,  changes::resource),
        route(M::GET,    "/servers/{server}/changes/history",  changes,  changes::history),
        route(M::POST,   "/servers/{server}/changes/check",    changes,  changes::check),
        route(M::GET,    "/servers/{server}/changes/diff",     contents, changes::diff),
        route(M::GET,    "/servers/{server}/changes/file",     contents, changes::file),
        route(M::GET,    "/servers/{server}/changes/settings", Owner,    changes::settings),
        route(M::PUT,    "/servers/{server}/changes/settings", ReauthenticatedOwner, changes::change_settings),
        route(M::POST,   "/servers/{server}/changes/verify",   ReauthenticatedOwner, changes::verify),
        route(M::DELETE, "/servers/{server}/changes/contents", ReauthenticatedOwner, changes::purge),
        route(M::GET,    "/servers/{server}/tools",                                   read_tools,   tools::view),
        route(M::GET,    "/servers/{server}/tools/enhanced-readiness",                read_tools,   tools::readiness),
        route(M::POST,   "/servers/{server}/tools/enhanced-readiness/read",           read_tools,   tools::read_readiness),
        route(M::POST,   "/servers/{server}/tools/duplicate-archetypes/scan",         read_tools,   tools::scan),
        route(M::POST,   "/servers/{server}/tools/duplicate-archetypes/fix",          change_tools, tools::fix),
        route(M::POST,   "/servers/{server}/tools/duplicate-archetypes/undo",         change_tools, tools::undo),
        route(M::POST,   "/servers/{server}/tools/duplicate-archetypes/stage",        change_tools, tools::stage),
        route(M::DELETE, "/servers/{server}/tools/duplicate-archetypes/stage",        change_tools, tools::unstage),
        route(M::PUT,    "/servers/{server}/tools/duplicate-archetypes/settings",     change_tools, tools::change_settings),
        route(M::POST,   "/servers/{server}/tools/heavy-textures/plan",               read_tools,   tools::plan_textures),
        route(M::POST,   "/servers/{server}/tools/heavy-textures/stage",              change_tools, tools::stage_textures),
        route(M::DELETE, "/servers/{server}/tools/heavy-textures/stage",              change_tools, tools::unstage_textures),
        route(M::POST,   "/servers/{server}/tools/heavy-textures/undo",               change_tools, tools::undo_textures),
        route(M::GET,    "/settings/observer",                       read_bootstrap, settings::observer),
        route(M::GET,    "/features",           read_features,   features::list),
        route(M::PUT,    "/features/{feature}", switch_features, features::switch),
        route(M::GET,    "/settings/sftp",      read_features,   features::sftp_listen),
        route(M::PUT,    "/settings/sftp",      switch_features, features::set_sftp_listen),
        route(M::GET,    "/servers/{server}/debug/status",       read_debug,      debug::status),
        route(M::GET,    "/servers/{server}/debug/events",       read_debug,      debug::events),
        route(M::GET,    "/servers/{server}/debug/bags",         read_debug,      debug::bags),
        route(M::GET,    "/servers/{server}/debug/http",         read_debug,      debug::http),
        route(M::GET,    "/servers/{server}/debug/threads",      read_debug,      debug::threads),
        route(M::GET,    "/servers/{server}/debug/costs",        read_debug,      debug::costs),
        route(M::GET,    "/servers/{server}/debug/profiler",     read_debug,      debug::profiler),
        route(M::POST,   "/servers/{server}/debug/profiler",     profile,         debug::record),
        route(M::GET,    "/servers/{server}/debug/profiler/{id}", read_debug,     debug::profile),
        route(M::POST,   "/servers/{server}/debug/http/known",   judge_hosts,     debug::know_host),
        route(M::GET,    "/servers/{server}/backups",                      read_backups,     backups::view),
        route(M::PUT,    "/servers/{server}/backups/settings",             change_backups,   backups::change_settings),
        route(M::POST,   "/servers/{server}/backups/source/test",          test_backups,     backups::test_source),
        route(M::POST,   "/servers/{server}/backups/destinations",         change_backups,   backups::create_destination),
        route(M::POST,   "/servers/{server}/backups/destinations/test",    test_backups,     backups::test_destination),
        route(M::PUT,    "/servers/{server}/backups/destinations/{id}",    change_backups,   backups::change_destination),
        route(M::DELETE, "/servers/{server}/backups/destinations/{id}",    change_backups,   backups::delete_destination),
        route(M::POST,   "/servers/{server}/backups/run",                  run_backups,      backups::run_now),
        route(M::DELETE, "/servers/{server}/backups/run",                  run_backups,      backups::cancel),
        route(M::GET,    "/servers/{server}/backups/runs",                 read_backups,     backups::runs),
        route(M::GET,    "/servers/{server}/backups/runs/{id}",            read_backups,     backups::run),
        route(M::DELETE, "/servers/{server}/backups/runs/{id}",            change_backups,   backups::delete_run),
        route(M::GET,    "/servers/{server}/backups/copies/{id}/download", download_backups, backups::download),
        route(M::GET,    "/servers/{server}/backups/restore",              read_backups,     backups::restore_view),
        route(M::POST,   "/servers/{server}/backups/restore",              restore_backups,  backups::restore),
        route(M::DELETE, "/servers/{server}/backups/restore",              restore_backups,  backups::cancel_restore),
        route(M::GET,    "/build-archive",                         read_archive,    build_archive::view),
        route(M::POST,   "/build-archive/look",                    manage_archive,  build_archive::look),
        route(M::PUT,    "/build-archive/settings",                change_archive,  build_archive::change_settings),
        route(M::POST,   "/build-archive/import",                  change_archive,  build_archive::import),
        route(M::PUT,    "/build-archive/{program}/{build}",       manage_archive,  build_archive::pin),
        route(M::POST,   "/build-archive/{program}/{build}/remove", remove_archived, build_archive::remove),
        route(M::GET,    "/updates",          read_updates,   updates::view),
        route(M::POST,   "/updates/check",    read_updates,   updates::check),
        route(M::POST,   "/updates/install",  install_update, updates::install),
        route(M::DELETE, "/updates/install",  install_update, updates::cancel),
        route(M::POST,   "/updates/decline",  install_update, updates::decline),
        route(M::PUT,    "/updates/settings", install_update, updates::change_settings),
    ]
}

fn route<H, T>(method: Method, path: &'static str, gate: Gate, handler: H) -> Route
where
    H: Handler<T, AppState>,
    T: 'static,
{
    let filter = MethodFilter::try_from(method.clone()).expect("the table only uses standard methods");
    Route {
        method,
        path,
        gate,
        handler: on(filter, handler),
    }
}

pub(crate) fn router(state: &AppState) -> Router<AppState> {
    routes()
        .into_iter()
        .fold(Router::new(), |router, route| add(router, route, state))
        // Without this, unknown API paths would fall through to the panel's index page.
        .fallback(|| async { Failure::from(ErrorCode::NotFound) })
        .layer(middleware::from_fn_with_state(state.clone(), security::api))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the one place a route joins the API, behind its gate"
)]
fn add(router: Router<AppState>, route: Route, state: &AppState) -> Router<AppState> {
    let guard = Guard {
        state: state.clone(),
        gate: route.gate,
        path: route.path,
        feature: Feature::of_route(route.method.as_str(), route.path),
    };
    let handler = route
        .handler
        .route_layer(middleware::from_fn_with_state(guard, gate::enforce));
    router.route(route.path, handler)
}

async fn health(State(state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: HealthStatus::Ok,
        version: state.build.version.to_owned(),
    })
}
