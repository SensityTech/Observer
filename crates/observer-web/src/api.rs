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
mod logs;
mod maintenance;
mod map;
mod metrics;
mod moderation;
mod players;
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

pub(crate) struct Route {
    /// The handler already routes it; the tests that walk the table read it here.
    #[cfg_attr(not(test), expect(dead_code))]
    pub method: Method,
    /// Relative to `/api`.
    pub path: &'static str,
    pub gate: Gate,
    handler: MethodRouter<AppState>,
}

#[rustfmt::skip]
#[expect(clippy::too_many_lines, reason = "every route of the API, read best as one table")]
pub(crate) fn routes() -> Vec<Route> {
    use Gate::{Account, Owner, Permission, PermissionReadsAudited, Public, Reauthenticated, ReauthenticatedOwner, Session, Ticket, TicketPermission};
    use Method as M;
    use Permissions as P;

    // Listing accounts needs the permission; changing one needs the password again as well.
    let read_users = Permission(P::USERS_MANAGE);
    let change_users = Reauthenticated(P::USERS_MANAGE);
    let read_audit = Permission(P::AUDIT_VIEW);
    // The Discord application decides who outside Observer gets in, and with which roles: the
    // owner's alone, with the password again to change it or a role's links.
    let read_discord = Owner;
    let change_discord = ReauthenticatedOwner;
    // Groups decide which parts of the host are reachable, so they are the owner's to write, with
    // the launch settings' gate; a manager of file access gives and takes them away.
    let read_files = Permission(P::FILES_MANAGE);
    let change_files = Reauthenticated(P::FILES_MANAGE);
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
    // restart are operations, and so is a single restart, which is the server control's.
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
    // A crash's files hold FXServer's memory: the owner's alone, with the password again.
    let dumps = ReauthenticatedOwner;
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
    // to install one. Reading and checking reach GitHub only, with nothing of the owner's.
    let read_updates = Owner;
    let install_update = ReauthenticatedOwner;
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
        route(M::GET,    "/ws",                         Ticket,       live::open),
        route(M::POST,   "/account/password",           Account,      account::change_password),
        route(M::PUT,    "/account/language",           Session,      account::set_language),
        route(M::GET,    "/account/sessions",           Session,      account::sessions),
        route(M::GET,    "/account/files",              Session,      files::my_access),
        // A key added logs in as its holder: the password again first.
        route(M::POST,   "/account/files/keys",         Reauthenticated(P::NONE), files::add_key),
        route(M::DELETE, "/account/files/keys/{id}",    Session,      files::remove_key),
        route(M::DELETE, "/account/sessions/{id}",      Session,      account::revoke_session),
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
        route(M::GET,    "/servers/default/files/groups",      read_files,   files::groups),
        route(M::POST,   "/servers/default/files/groups",      edit_launch,  files::create_group),
        route(M::PUT,    "/servers/default/files/groups/{id}", edit_launch,  files::update_group),
        route(M::DELETE, "/servers/default/files/groups/{id}", edit_launch,  files::delete_group),
        route(M::PUT,    "/files/accesses/users/{id}",         change_files, files::set_user_groups),
        route(M::GET,    "/files/accesses",                    read_files,   files::accesses),
        route(M::POST,   "/files/services",                    edit_launch,  files::create_service),
        route(M::DELETE, "/files/services/{id}",               change_files, files::delete_service),
        route(M::GET,    "/servers/default/launch",     read_launch,  servers::launch_settings),
        route(M::PUT,    "/servers/default/launch",     edit_launch,  servers::change_launch_settings),
        route(M::GET,    "/servers/default/launch/cfg-convars", read_launch, servers::cfg_convars),
        route(M::GET,    "/convars",                    read_launch,  servers::convar_catalog),
        route(M::POST,   "/servers/default/setup/folder", read_launch, servers::check_folder),
        route(M::POST,   "/servers/default/setup/cfg",    read_launch, servers::check_cfg),
        route(M::POST,   "/servers/default/setup/folders",  read_launch, servers::list_folders),
        route(M::POST,   "/servers/default/setup/files",    read_launch, servers::list_files),
        route(M::POST,   "/servers/default/setup/cfg/text", read_launch, servers::cfg_text),
        route(M::PUT,    "/servers/default/setup/licence", edit_launch, servers::set_licence_key),
        route(M::POST,   "/servers/default/setup/discover", read_launch, servers::discover),
        route(M::GET,    "/servers/default/setup/prerequisites", read_launch, servers::prerequisites),
        route(M::POST,   "/servers/default/setup/new/check", read_launch, servers::check_new_server),
        route(M::POST,   "/servers/default/setup/new",    edit_launch, servers::create_server),
        route(M::PUT,    "/servers/default/setup",        edit_launch, servers::save_setup),
        route(M::GET,    "/servers/default/cfg",          read_launch, cfg::document),
        route(M::PUT,    "/servers/default/cfg",          edit_launch, cfg::save),
        route(M::POST,   "/servers/default/cfg/check",    read_launch, cfg::check),
        route(M::POST,   "/servers/default/cfg/diff",     read_launch, cfg::diff),
        route(M::GET,    "/servers/default/cfg/versions", read_launch, cfg::versions),
        route(M::GET,    "/servers/default/cfg/versions/{id}",         read_launch, cfg::version_diff),
        route(M::POST,   "/servers/default/cfg/versions/{id}/restore", edit_launch, cfg::restore),
        route(M::POST,   "/servers/default/start",      control,      servers::start),
        route(M::POST,   "/servers/default/start/extend", control,    servers::extend_start),
        route(M::GET,    "/servers/default/start/warnings", read_tools, servers::start_warnings),
        route(M::POST,   "/servers/default/stop",       control,      servers::stop),
        route(M::POST,   "/servers/default/stop/now",   control,      servers::stop_now),
        route(M::POST,   "/servers/default/restart",    control,      servers::restart),
        route(M::POST,   "/servers/default/console",    command,      servers::command),
        route(M::GET,    "/servers/default/console/words",       command, servers::console_words),
        route(M::GET,    "/servers/default/console/logs",        logs, servers::log_files),
        route(M::GET,    "/servers/default/console/findings",    read_console, servers::console_findings),
        route(M::GET,    "/servers/default/console/logs/{name}", logs, servers::download_log),
        route(M::POST,   "/servers/default/resources/start",   resources, resources::start),
        route(M::POST,   "/servers/default/resources/stop",    resources, resources::stop),
        route(M::POST,   "/servers/default/resources/restart", resources, resources::restart),
        route(M::POST,   "/servers/default/resources/rescan",  resources, resources::rescan),
        route(M::GET,    "/servers/default/resources/disk",    read_disk_resources, resources::disk),
        route(M::PUT,    "/servers/default/schedule",       edit_schedule, schedule::change),
        route(M::POST,   "/servers/default/schedule/skip",  plan,          schedule::skip),
        route(M::DELETE, "/servers/default/schedule/skip",  plan,          schedule::restore),
        route(M::POST,   "/servers/default/schedule/delay", plan,          schedule::delay),
        route(M::PUT,    "/servers/default/schedule/once",  control,       schedule::restart_once),
        route(M::DELETE, "/servers/default/schedule/once",  control,       schedule::cancel_once),
        route(M::GET,    "/metrics/series",             dashboard,    metrics::series),
        route(M::GET,    "/servers/default/artifacts/catalog",        builds,        artifacts::catalog),
        route(M::POST,   "/servers/default/artifacts/install",        change_builds, artifacts::install),
        route(M::POST,   "/servers/default/artifacts/import",         edit_launch,   artifacts::import),
        route(M::DELETE, "/servers/default/artifacts/job",            manage_builds, artifacts::cancel_job),
        route(M::PUT,    "/servers/default/artifacts/selection",      change_builds, artifacts::select),
        route(M::DELETE, "/servers/default/artifacts/pending",        manage_builds, artifacts::cancel_pending),
        route(M::DELETE, "/servers/default/artifacts/builds/{build}", change_builds, artifacts::delete),
        route(M::GET,    "/servers/default/artifacts/cleanup",        manage_builds, artifacts::cleanup_preview),
        route(M::POST,   "/servers/default/artifacts/cleanup",        change_builds, artifacts::cleanup),
        route(M::PUT,    "/servers/default/artifacts/settings",       change_builds, artifacts::change_settings),
        route(M::GET,    "/metrics/threads",            dashboard,    metrics::threads),
        route(M::GET,    "/metrics/growth",             dashboard,    metrics::growth),
        route(M::GET,    "/metrics/timeline",           dashboard,    metrics::timeline),
        route(M::GET,    "/metrics/events",             dashboard,    metrics::events),
        route(M::PUT,    "/metrics/links",              drops,        metrics::link),
        route(M::GET,    "/metrics/frames",             dashboard,    metrics::frames),
        route(M::GET,    "/metrics/hours",              dashboard,    metrics::hours),
        route(M::GET,    "/metrics/runs",               dashboard,    metrics::runs),
        route(M::GET,    "/metrics/starts",             dashboard,    metrics::starts),
        route(M::GET,    "/metrics/starts/{id}",        dashboard,    metrics::start),
        route(M::GET,    "/about",                      Session,      about::about),
        route(M::GET,    "/about/licences",             Session,      about::licences),
        route(M::GET,    "/docs/integration",           Session,      docs::integration),
        route(M::GET,    "/servers/default/crashes/{id}/files/{name}", dumps, diagnostics::download_file),
        route(M::DELETE, "/servers/default/crashes/{id}/files",        dumps, diagnostics::delete_files),
        route(M::GET,    "/servers/default/players",           players, players::page),
        route(M::GET,    "/servers/default/players/online",    players, players::online),
        route(M::GET,    "/servers/default/players/community", players, players::community),
        route(M::GET,    "/servers/default/players/settings",  Owner,   players::settings),
        route(M::PUT,    "/servers/default/players/settings",  erase,   players::change_settings),
        route(M::GET,    "/servers/default/players/import",    Owner,   players::import_status),
        route(M::POST,   "/servers/default/players/import",    erase,   players::import),
        route(M::GET,    "/servers/default/players/map",           map,        map::view),
        route(M::PUT,    "/servers/default/players/map/settings",  change_map, map::change_settings),
        route(M::GET,    "/servers/default/players/map/image",     map,        map::image),
        route(M::PUT,    "/servers/default/players/map/image",     map_image,  map::set_image),
        route(M::DELETE, "/servers/default/players/map/image",     map_image,  map::remove_image),
        route(M::GET,    "/servers/default/views",             watch,                  views::list),
        route(M::GET,    "/servers/default/views/{id}",        watch_player,           views::watch),
        route(M::GET,    "/servers/default/entities",          entities,               entities::page),
        route(M::GET,    "/servers/default/entities/map",      entities,               entities::map),
        route(M::POST,   "/servers/default/entities/delete",   delete_entities,        entities::delete),
        route(M::GET,    "/servers/default/entities/settings", read_entities_settings, entities::settings),
        route(M::PUT,    "/servers/default/entities/settings", change_entities,        entities::change_settings),
        route(M::GET,    "/servers/default/logs",          log_lines,          logs::page),
        route(M::GET,    "/servers/default/logs/channels", log_lines,          logs::channels),
        route(M::GET,    "/servers/default/logs/settings", read_logs_settings, logs::settings),
        route(M::PUT,    "/servers/default/logs/settings", change_logs,        logs::change_settings),
        route(M::GET,    "/servers/default/logs/export",   export_logs,        logs::export),
        // Each account's own, and those shared, which show only the lines their reader reads.
        route(M::GET,    "/servers/default/logs/searches",      log_lines, logs::searches),
        route(M::POST,   "/servers/default/logs/searches",      log_lines, logs::save_search),
        route(M::PUT,    "/servers/default/logs/searches/{id}", log_lines, logs::change_search),
        route(M::DELETE, "/servers/default/logs/searches/{id}", log_lines, logs::delete_search),
        route(M::GET,    "/servers/default/clothing",                                  read_clothing,   clothing::overview),
        route(M::POST,   "/servers/default/clothing",                                  change_clothing, clothing::create),
        route(M::GET,    "/servers/default/clothing/catalog",                          read_clothing,   clothing::catalog),
        route(M::GET,    "/servers/default/clothing/settings",                         read_clothing,   clothing::settings),
        route(M::GET,    "/servers/default/clothing/search",                           read_clothing,   clothing::search),
        route(M::PUT,    "/servers/default/clothing/settings",                         change_clothing, clothing::change_settings),
        route(M::POST,   "/servers/default/clothing/prune",                            change_clothing, clothing::prune),
        route(M::POST,   "/servers/default/clothing/store/check",                      change_clothing, clothing::check_store),
        route(M::GET,    "/servers/default/clothing/ped/{gender}",                     read_clothing,   clothing::ped),
        route(M::GET,    "/servers/default/clothing/ped/{gender}/body.glb",            read_clothing,   clothing::ped_body),
        route(M::POST,   "/servers/default/clothing/ped/{gender}/{upload}",            change_clothing, clothing::set_ped),
    route(M::POST,   "/servers/default/clothing/ped-clips/{upload}",               change_clothing, clothing::set_ped_clips),
        route(M::GET,    "/servers/default/clothing/candidates",                       change_clothing, clothing::candidates),
        route(M::POST,   "/servers/default/clothing/take-over",                        change_clothing, clothing::take_over),
        route(M::POST,   "/servers/default/clothing/uploads",                          change_clothing, clothing::new_upload),
        route(M::PUT,    "/servers/default/clothing/uploads/{upload}/files",           change_clothing, clothing::upload_file),
        route(M::PUT,    "/servers/default/clothing/uploads/{upload}/archive",         change_clothing, clothing::upload_part),
        route(M::POST,   "/servers/default/clothing/uploads/{upload}/archive/open",    change_clothing, clothing::open_archive),
        route(M::GET,    "/servers/default/clothing/{id}",                             read_clothing,   clothing::project),
        route(M::DELETE, "/servers/default/clothing/{id}",                             change_clothing, clothing::delete),
        route(M::POST,   "/servers/default/clothing/{id}/edits",                       change_clothing, clothing::edits),
        route(M::POST,   "/servers/default/clothing/{id}/undo",                        change_clothing, clothing::undo),
        route(M::POST,   "/servers/default/clothing/{id}/redo",                        change_clothing, clothing::redo),
        route(M::GET,    "/servers/default/clothing/{id}/versions",                    read_clothing,   clothing::versions),
        route(M::GET,    "/servers/default/clothing/{id}/versions/{version}",          read_clothing,   clothing::version),
        route(M::POST,   "/servers/default/clothing/{id}/versions/{version}/restore",  change_clothing, clothing::restore_version),
        route(M::GET,    "/servers/default/clothing/{id}/trash",                       read_clothing,   clothing::trash),
        route(M::POST,   "/servers/default/clothing/{id}/trash/{entry}/restore",       change_clothing, clothing::restore_from_trash),
        route(M::GET,    "/servers/default/clothing/{id}/deployments",                 read_clothing,   clothing::deployments),
        route(M::POST,   "/servers/default/clothing/{id}/rollback",                    deploy_clothing, clothing::rollback),
        route(M::GET,    "/servers/default/clothing/{id}/imports/{upload}",            change_clothing, clothing::analyse_import),
        route(M::POST,   "/servers/default/clothing/{id}/imports/{upload}/apply",      change_clothing, clothing::apply_import),
        route(M::GET,    "/servers/default/clothing/{id}/formats",                     read_clothing,   clothing::formats),
        route(M::POST,   "/servers/default/clothing/{id}/formats/preview",             read_clothing,   clothing::preview_format),
        route(M::POST,   "/servers/default/clothing/{id}/packs/plan",                  read_clothing,   clothing::plan_packs),
        route(M::POST,   "/servers/default/clothing/{id}/textures/optimise",           change_clothing, clothing::optimise_textures),
        route(M::POST,   "/servers/default/clothing/{id}/models/clean",                change_clothing, clothing::clean_models),
        route(M::POST,   "/servers/default/clothing/{id}/models/change",               change_clothing, clothing::change_models),
        route(M::POST,   "/servers/default/clothing/{id}/models/levels",               read_clothing,   clothing::preview_levels),
        route(M::POST,   "/servers/default/clothing/{id}/models/embedded/{upload}",    change_clothing, clothing::replace_embedded),
        route(M::GET,    "/servers/default/clothing/{id}/assets/{digest}/model.glb",   read_clothing,   clothing::model),
        route(M::GET,    "/servers/default/clothing/{id}/assets/{digest}/texture.png", read_clothing,   clothing::texture),
        route(M::GET,    "/servers/default/clothing/{id}/assets/{digest}/thumb.png",   read_clothing,   clothing::thumbnail),
        route(M::POST,   "/servers/default/clothing/{id}/items/{item}/enhanced/{upload}", change_clothing, clothing::attach_enhanced),
        route(M::POST,   "/servers/default/clothing/{id}/items/{item}/textures/{upload}", change_clothing, clothing::attach_textures),
        route(M::GET,    "/servers/default/clothing/{id}/assets/{digest}/file",        read_clothing,   clothing::asset_file),
        route(M::GET,    "/servers/default/clothing/{id}/items/{item}/vestfile",       read_clothing,   clothing::export_vestfile),
        route(M::GET,    "/servers/default/clothing/{id}/export.zip",                  read_clothing,   clothing::export_zip),
        route(M::POST,   "/servers/default/clothing/{id}/packages/{upload}",           change_clothing, clothing::import_packages),
        route(M::GET,    "/servers/default/players/{id}",      players, players::profile),
        route(M::GET,    "/servers/default/players/{id}/bans", bans,    bans::of_player),
        route(M::GET,    "/servers/default/bans",              bans,    bans::page),
        route(M::POST,   "/servers/default/bans",              ban,     bans::create),
        route(M::GET,    "/servers/default/bans/settings",     read_ban_settings,   bans::settings),
        route(M::PUT,    "/servers/default/bans/settings",     change_ban_settings, bans::change_settings),
        route(M::GET,    "/servers/default/bans/templates",    ban,     bans::templates),
        route(M::PATCH,  "/servers/default/bans/{code}",       edit_ban, bans::edit),
        route(M::POST,   "/servers/default/bans/{code}/lift",  lift,    bans::lift),
        route(M::POST,   "/servers/default/kicks",             kick,     moderation::kick),
        route(M::POST,   "/servers/default/kicks/all",         control,  moderation::kick_all),
        route(M::GET,    "/servers/default/kicks/settings",    read_ban_settings,   moderation::settings),
        route(M::PUT,    "/servers/default/kicks/settings",    change_ban_settings, moderation::change_settings),
        route(M::POST,   "/servers/default/announcements",     announce, moderation::announce),
        route(M::POST,   "/servers/default/messages",          message,  moderation::message),
        route(M::GET,    "/servers/default/allowlist/requests",                allowlist, allowlist::requests),
        route(M::POST,   "/servers/default/allowlist/requests/deny",           admit,     allowlist::deny_requests),
        route(M::POST,   "/servers/default/allowlist/requests/{code}/approve", admit,     allowlist::approve_request),
        route(M::DELETE, "/servers/default/allowlist/requests/{code}",         admit,     allowlist::deny_request),
        route(M::GET,    "/servers/default/allowlist/approved",                allowlist, allowlist::approved),
        route(M::POST,   "/servers/default/allowlist/approved",                admit,     allowlist::approve),
        route(M::DELETE, "/servers/default/allowlist/approved/{id}",           admit,     allowlist::remove_approval),
        route(M::GET,    "/servers/default/allowlist/settings",     read_ban_settings,   allowlist::settings),
        route(M::PUT,    "/servers/default/allowlist/settings",     change_ban_settings, allowlist::change_settings),
        route(M::GET,    "/servers/default/maintenance",                maintain,            maintenance::preview),
        route(M::PUT,    "/servers/default/maintenance",                maintain,            maintenance::set),
        route(M::GET,    "/servers/default/maintenance/settings",       read_ban_settings,   maintenance::settings),
        route(M::PUT,    "/servers/default/maintenance/settings",       change_ban_settings, maintenance::change_settings),
        route(M::GET,    "/servers/default/maintenance/passes",         read_ban_settings,   maintenance::passes),
        route(M::POST,   "/servers/default/maintenance/passes",         change_ban_settings, maintenance::add_pass),
        route(M::DELETE, "/servers/default/maintenance/passes/{id}",    change_ban_settings, maintenance::remove_pass),
        route(M::GET,    "/servers/default/drops/summary",     drops,   drops::summary),
        route(M::GET,    "/servers/default/drops/series",      drops,   drops::series),
        route(M::GET,    "/servers/default/drops/signatures",  drops,   drops::signatures),
        route(M::GET,    "/servers/default/drops/resources",   drops,   drops::resources),
        route(M::GET,    "/servers/default/drops/changes",     drops,   drops::changes),
        route(M::GET,    "/servers/default/drops/uptime",      drops,   drops::uptime),
        route(M::GET,    "/servers/default/drops/rates.csv",   drops,   drops::export_rates),
        route(M::GET,    "/servers/default/drops/crash",       drops,   drops::crash),
        route(M::GET,    "/servers/default/drops/sessions",    drops,   drops::sessions),
        route(M::GET,    "/servers/default/drops/effects",     drops,   drops::effects),
        route(M::GET,    "/servers/default/drops/log",         players, drops::log),
        route(M::GET,    "/servers/default/drops/log.csv",     players, drops::export_log),
        route(M::GET,    "/servers/default/drops/settings",    Owner,   drops::settings),
        route(M::PUT,    "/servers/default/drops/settings",    erase,   drops::change_settings),
        route(M::DELETE, "/servers/default/players/{id}",      erase,   players::forget),
        route(M::GET,    "/servers/default/crash-knowledge",                         drops,       crash_knowledge::list),
        route(M::POST,   "/servers/default/crash-knowledge",                         write_notes, crash_knowledge::create),
        route(M::GET,    "/servers/default/crash-knowledge/explain",                 drops,       crash_knowledge::explain),
        route(M::GET,    "/servers/default/crash-knowledge/export",                  write_notes, crash_knowledge::export),
        route(M::POST,   "/servers/default/crash-knowledge/import/preview",          write_notes, crash_knowledge::preview),
        route(M::POST,   "/servers/default/crash-knowledge/import",                  write_notes, crash_knowledge::import),
        route(M::PUT,    "/servers/default/crash-knowledge/{id}",                    write_notes, crash_knowledge::edit),
        route(M::DELETE, "/servers/default/crash-knowledge/{id}",                    write_notes, crash_knowledge::delete),
        route(M::GET,    "/servers/default/crash-knowledge/{id}/findings",           drops,       crash_knowledge::findings),
        route(M::POST,   "/servers/default/crash-knowledge/{id}/findings",           write_notes, crash_knowledge::add_finding),
        route(M::DELETE, "/servers/default/crash-knowledge/{id}/findings/{finding}", write_notes, crash_knowledge::delete_finding),
        route(M::GET,    "/servers/default/changes",          changes,  changes::compare),
        route(M::GET,    "/servers/default/changes/starts",   changes,  changes::starts),
        route(M::GET,    "/servers/default/changes/resource", changes,  changes::resource),
        route(M::GET,    "/servers/default/changes/history",  changes,  changes::history),
        route(M::POST,   "/servers/default/changes/check",    changes,  changes::check),
        route(M::GET,    "/servers/default/changes/diff",     contents, changes::diff),
        route(M::GET,    "/servers/default/changes/file",     contents, changes::file),
        route(M::GET,    "/servers/default/changes/settings", Owner,    changes::settings),
        route(M::PUT,    "/servers/default/changes/settings", ReauthenticatedOwner, changes::change_settings),
        route(M::POST,   "/servers/default/changes/verify",   ReauthenticatedOwner, changes::verify),
        route(M::DELETE, "/servers/default/changes/contents", ReauthenticatedOwner, changes::purge),
        route(M::GET,    "/tools",                                   read_tools,   tools::view),
        route(M::GET,    "/tools/enhanced-readiness",                read_tools,   tools::readiness),
        route(M::POST,   "/tools/enhanced-readiness/read",           read_tools,   tools::read_readiness),
        route(M::POST,   "/tools/duplicate-archetypes/scan",         read_tools,   tools::scan),
        route(M::POST,   "/tools/duplicate-archetypes/fix",          change_tools, tools::fix),
        route(M::POST,   "/tools/duplicate-archetypes/undo",         change_tools, tools::undo),
        route(M::POST,   "/tools/duplicate-archetypes/stage",        change_tools, tools::stage),
        route(M::DELETE, "/tools/duplicate-archetypes/stage",        change_tools, tools::unstage),
        route(M::PUT,    "/tools/duplicate-archetypes/settings",     change_tools, tools::change_settings),
        route(M::GET,    "/settings/observer",                       read_bootstrap, settings::observer),
        route(M::GET,    "/features",           read_features,   features::list),
        route(M::PUT,    "/features/{feature}", switch_features, features::switch),
        route(M::GET,    "/settings/sftp",      read_features,   features::sftp_listen),
        route(M::PUT,    "/settings/sftp",      switch_features, features::set_sftp_listen),
        route(M::GET,    "/debug/status",       read_debug,      debug::status),
        route(M::GET,    "/debug/events",       read_debug,      debug::events),
        route(M::GET,    "/debug/bags",         read_debug,      debug::bags),
        route(M::GET,    "/debug/http",         read_debug,      debug::http),
        route(M::GET,    "/debug/threads",      read_debug,      debug::threads),
        route(M::GET,    "/debug/costs",        read_debug,      debug::costs),
        route(M::GET,    "/debug/profiler",     read_debug,      debug::profiler),
        route(M::POST,   "/debug/profiler",     profile,         debug::record),
        route(M::GET,    "/debug/profiler/{id}", read_debug,     debug::profile),
        route(M::POST,   "/debug/http/known",   judge_hosts,     debug::know_host),
        route(M::GET,    "/servers/default/backups",                      read_backups,     backups::view),
        route(M::PUT,    "/servers/default/backups/settings",             change_backups,   backups::change_settings),
        route(M::POST,   "/servers/default/backups/source/test",          test_backups,     backups::test_source),
        route(M::POST,   "/servers/default/backups/destinations",         change_backups,   backups::create_destination),
        route(M::POST,   "/servers/default/backups/destinations/test",    test_backups,     backups::test_destination),
        route(M::PUT,    "/servers/default/backups/destinations/{id}",    change_backups,   backups::change_destination),
        route(M::DELETE, "/servers/default/backups/destinations/{id}",    change_backups,   backups::delete_destination),
        route(M::POST,   "/servers/default/backups/run",                  run_backups,      backups::run_now),
        route(M::DELETE, "/servers/default/backups/run",                  run_backups,      backups::cancel),
        route(M::GET,    "/servers/default/backups/runs",                 read_backups,     backups::runs),
        route(M::GET,    "/servers/default/backups/runs/{id}",            read_backups,     backups::run),
        route(M::DELETE, "/servers/default/backups/runs/{id}",            change_backups,   backups::delete_run),
        route(M::GET,    "/servers/default/backups/copies/{id}/download", download_backups, backups::download),
        route(M::GET,    "/servers/default/backups/restore",              read_backups,     backups::restore_view),
        route(M::POST,   "/servers/default/backups/restore",              restore_backups,  backups::restore),
        route(M::DELETE, "/servers/default/backups/restore",              restore_backups,  backups::cancel_restore),
        route(M::GET,    "/updates",         read_updates,   updates::view),
        route(M::POST,   "/updates/check",   read_updates,   updates::check),
        route(M::POST,   "/updates/install", install_update, updates::install),
        route(M::DELETE, "/updates/install", install_update, updates::cancel),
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
        feature: Feature::of_route(route.path),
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
