<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/observer-dark.svg">
    <img src=".github/assets/observer-light.svg" alt="Observer" width="440">
  </picture>
</h1>

<p align="center"><strong>A server manager for FiveM and RedM, written in Rust.</strong></p>

<p align="center">
  <a href="#install-on-windows">Install</a> ·
  <a href="#first-run">First run</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#reference">Reference</a> ·
  <a href="resource/CONTRACT.md">Integration contract</a> ·
  <a href="#building-from-source">Building from source</a>
</p>

<p align="center">
  Windows and Linux · FiveM Legacy, Enhanced and RedM · One executable · English and French
</p>

Observer starts and supervises FXServer, installs its builds and serves a web panel for your staff,
from one executable that keeps its state in SQLite. It never shows anything to players, but for what
you write yourself: the refusal messages for bans, for maintenance and for the allowlist, the kick
message, and the name your server takes in the server list during maintenance. It raises documented
server events, and your own resources decide what to do with them.

> **Status: 1.2.** A change to the integration contract raises its version, and
> [`resource/CONTRACT.md`](resource/CONTRACT.md) says what each version changed; [`CHANGELOG.md`](CHANGELOG.md)
> says what each release changed. Observer is tested against a fake FXServer that behaves as a real one was
> measured to. Some parts have never run on a real server with real players yet: cfx-server for FiveM
> Enhanced (measured on build 180 without players), the Windows service at boot and at shutdown,
> `start-observer.bat` at a real sign-in, Discord sign-in, a clothing pack loaded in the game, and a hub
> with its nodes on other hosts. Their sections say so.

## What it does

### Run the server

- **Supervision.** Start, stop and restart with a graceful stop, which waits for the resources that
  ask it to until they have saved. Crashes and hangs are detected and recovered from, a crash loop
  stops the retries (5 failures within 10 minutes, or 5 starts in a row that never got ready), and
  FXServer's whole process tree stops with it. A server stuck for 6 minutes is restarted; the delay
  can be raised, or hang detection turned off.
- **Live console.** Search and filters, commands gated by permission, secrets masked, daily log files.
- **Resources.** Every resource of the running server with its state, live, and a start, a stop or a
  restart of each, the resources that stop with it named before you confirm.
- **Scheduled restarts.** Fixed times or an interval in the time zone you choose, with warnings to your
  resources, skip, delay and one-off restarts. From the top of every page, one press restarts FXServer
  in a few minutes instead of at its next scheduled restart, with a reason your resources can show the
  players. Optionally, a restart that comes while no one is online is skipped, and FXServer's memory
  past a limit, in a run up an hour, plans a restart ten minutes ahead.
- **FXServer builds.** The Cfx.re catalog, verified downloads, a switch at the next start or restart,
  probation, and a return to the last healthy build. Optionally, the latest build is followed.
- **Three editions.** The setup picks FiveM Legacy, FiveM for GTAV Enhanced or RedM, finds a server
  folder or writes a new one, and checks the cfg and the build for that edition. **Enhanced readiness**
  lists, resource by resource, what a Legacy server must change to run on Enhanced.
- **Several servers.** One Observer can run more than one game server on its host, each with its own
  folder, FXServer, schedule and records, picked at the top of the panel's rail. Off until the owner
  turns it on.
- **Windows service.** Observer starts with Windows, whether or not anyone signs in, and can run FXServer
  as an account of its own.

### See what happens

- **Statistics and diagnostics.** Players, tick times, CPU and memory of FXServer and the host,
  FXServer's threads and connections, crash dumps and hangs, each crash with the last 200 lines of
  the console before it. The Overview sums up the last day or
  week: players and newcomers, session length, ping, unexpected drops and the share of crashes,
  kicks and bans by the staff, the share of time online, how long the server ran degraded and why,
  and what got worse.
- **Live map.** Where the connected players stand, over Rockstar's map of GTA V or an image you add,
  coloured by play time, a click away from their profile, a message, a kick and a ban.
- **Entities.** The server's vehicles, peds and objects, each with the resource that created it and
  the player whose game simulates it, found on the live map and deleted one at a time or a hundred.
- **Player views.** What a connected player sees, live, opened from their profile, the players column,
  the Players page, the Logs or the live map. Their game sends its view to a LiveKit server of your own,
  where the panel watches it. Off until the owner turns it on and sets up the server.
- **Debug.** What each resource sends and receives, writes into state bags and calls over HTTP, and
  how long its Lua threads run, counted inside the resources: the event that floods the clients, the
  client that sends far more than the others, the resource that calls a host it never called, the
  thread that was running when the server's tick came late. Off until the owner turns it on.
- **Logs.** What the server's resources write through the bridge and what Observer sees, by channel,
  live and searchable, with channels by role, retention, alert rules and export: the place of the
  Discord webhooks.
- **Crash knowledge.** What a crash signature means, written by the staff and shown on every crash of
  it, shared between servers as a JSON file. Off until the owner turns it on.
- **Notifications.** A crash, a hang, a restart that failed, a backup that failed, a disk nearly full or
  an alert rule, in the browser of each member of the staff who asks for it.

### Moderate

- **The same menu wherever a player is named.** Their profile, a message, their view, a kick or a ban, from
  the players column, the Players page, the live map, a profile or a line of the logs. Who just left stays
  at the foot of the column for half an hour, a press away from a ban.
- **Bans.** A ban holds a player's licence, other identifiers and hardware tokens, for a time or for
  good. The server refuses a banned player at connection with your message, and drops one banned while
  playing.
- **Kicks, announcements and messages.** The staff kicks a connected player, or everyone, with a reason
  and your kick message. An announcement to the server and a message to one player are server events,
  which your resources show.
- **Allowlist.** Open the server to approved players only: a refused player reads your message with
  the ID of their request, which the staff approves or denies in the panel.
- **Maintenance mode.** One switch closes the server to everyone but the players you list, with your
  message, through restarts, until someone ends it.

### Build and keep

- **Clothing.** Clothing resources for the freemode peds, managed in the panel the way Vestium does on a
  desktop: imports, packs, checks, versions, a 3D preview and levels of detail, and a build swapped in
  before the next start, with a way back if FXServer cannot start it.
- **Server tools.** Problems FXServer does not report, such as duplicate archetypes, found in the
  resources and repaired where they can be.
- **Database backups.** The game server's MariaDB or MySQL database dumped before restarts or at fixed
  times, kept in a folder, on SFTP or on S3, and restored from the panel.

### Run it your way

- **Accounts and audit.** An owner and sub-users with fine-grained permissions, two-factor
  authentication that the owner can require, and an audit log of every action.
- **Updates.** A newer release shows in the panel with its notes; the owner installs it in one click,
  now or at the next scheduled restart, or lets newer stable releases install by themselves at the
  next scheduled restart. Observer restarts into it, or back into the previous version if the new one
  does not start.
- **Discord.** The staff signs in with Discord, and Discord roles give panel roles, read again every
  2 minutes.
- **English and French.** Each account picks the panel's language; English is the default. The status
  window follows Windows' language.
- **Features off.** Every optional part can be turned off by the owner, or kept off by the host in
  `observer.toml`: off, it runs no code, opens no port and keeps no database.

## Install on Windows

Windows 10 or Windows Server 2016 and later, x64.

1. From the release, download `observer-<version>-windows-x86_64.zip` and `SHA256SUMS`, and check the
   archive: `Get-FileHash .\observer-<version>-windows-x86_64.zip` must print the hash written next to
   its name in `SHA256SUMS`.
2. Extract it into a folder of its own, such as `C:\Observer`. It holds `observer.exe`,
   `start-observer.bat` and `THIRD-PARTY-LICENCES.txt`. Keep the path short: FXServer fails on paths over 260 characters, and its
   deepest files sit 125 characters below the build folders Observer keeps under `data\artifacts\`.
3. Start `observer.exe` from that folder. Observer reads `observer.toml` from the folder it is started
   from, or the file `--config` names, and keeps `data\` next to it: from a terminal elsewhere, run
   `C:\Observer\observer.exe --config C:\Observer\observer.toml`.

The executable is not signed: on its first run, SmartScreen says "Windows protected your PC". Choose
**More info**, then **Run anyway**.

Observer then shows three things:

- **The console window**, with Observer's log. Ctrl+C in it stops FXServer gracefully, then Observer.
  Closing it stops both too, but Windows leaves only a few seconds, so FXServer quits at once.
- **The status window**: the server's state, players, build, next restart and the panel's address, with
  Start, Stop, Restart, **Open the panel** and **Open the data folder**. Until the owner account exists,
  it also holds the setup link. Closing the window leaves Observer running.
- **The tray icon**, whose menu reopens the window and has the same controls. **Quit Observer…** asks for
  confirmation, then stops FXServer and Observer.

The window and the tray sign nobody in: whoever uses the Windows session already holds the data folder,
and with it every account. The audit log shows their actions as **Host window**, and the events your
resources receive name them `local`.

`observer.exe run --no-window` starts Observer without the window and the tray, for a host where nobody
watches the desktop. The panel listens on every interface by default: allow Observer through the
firewall only on the networks your staff use, or see [HTTPS](#https).

To start FXServer with Windows, whether or not anyone signs in, install Observer as a
[Windows service](#windows-service). Without the service, `start-observer.bat` starts Observer again
after an update and after a crash: see [Keep it running](#keep-it-running).

### Keep it running

Observer runs on Windows in one of three ways:

| | `observer.exe` in a console | `start-observer.bat` | [Windows service](#windows-service) |
|---|---|---|---|
| Starts | when you start it | when you start it, or as you sign in | with Windows, whether or not anyone signs in |
| Once it has installed a release | starts again in the same console; a terminal gets its prompt back while Observer goes on in it | starts again in the same console | Windows starts it again |
| When Observer itself crashes | stays stopped | starts again 5 seconds later, up to 5 crashes in 2 minutes | Windows starts it again 5 seconds later |
| Stops for good on | **Quit Observer**, Ctrl+C, closing the console, signing out | **Quit Observer**, Ctrl+C, closing the console, signing out | `net stop Observer`, `observer service uninstall` |
| Status window and tray icon | yes | yes | no: `observer.exe` started in a session shows an icon that opens the panel |
| Needs | nothing | nothing | a terminal run as administrator, once |

In all three, Observer restarts FXServer after FXServer's own crashes; the table is about Observer.

`start-observer.bat` sits next to `observer.exe` and runs `observer.exe run --keep-running` from its
own folder. `--keep-running` starts Observer as a process of its own in the same console, and watches
it:

- Once Observer has installed a release, it exits with 75, and the new executable starts at once. When
  the new release does not start, the previous one comes back as usual (see [Updates](#updates)).
- When Observer crashes, it starts again 5 seconds later. After 5 crashes in 2 minutes it stays
  stopped, and the console says so; `data\logs\` has the reason.
- **Quit Observer…**, Ctrl+C and closing the console stop FXServer gracefully, then Observer, as
  always, and nothing starts it again. After Ctrl+C, the console asks `Terminate batch job (Y/N)?`:
  Observer has stopped already, and either answer closes the console.

To start Observer as you sign in, put a shortcut to the script in the Startup folder: press Win+R,
run `shell:startup`, and drag `start-observer.bat` into the folder that opens with Alt held, which
makes a shortcut. A copy of the script would look for `observer.toml` in the Startup folder. Task
Scheduler does the same with a task that runs the script **At log on** of your account. Either way,
Observer runs only while that account is signed in; to run it with nobody signed in, install the
service.

## Install on Linux

x86_64 with glibc 2.35 or later (Ubuntu 22.04, Debian 12 and later).

```sh
sha256sum -c --ignore-missing SHA256SUMS      # where the archive and SHA256SUMS were downloaded
mkdir -p ~/observer
tar -xzf observer-<version>-linux-x86_64.tar.gz -C ~/observer
cd ~/observer
./observer
```

The archive holds `observer` and `THIRD-PARTY-LICENCES.txt`. Run Observer as the account that owns the
server folder, not as root: FXServer runs as the same account. As on Windows, `observer.toml` is read
from the folder Observer is started from, unless `--config` names it, and `data/` sits next to it.

`./observer` is short for `./observer run`. It runs in the foreground: Ctrl+C, SIGTERM and SIGHUP (a
closed SSH session) stop FXServer gracefully, then Observer. A server that must stay up runs under
[systemd](#systemd).

## First run

On its first start, Observer prints the link that creates the owner account:

```text
Create the owner account within 30 minutes, from this link:
http://localhost:40125/setup#<token>
```

- The link goes to the terminal only, never to the log files: whoever holds it can take the server. On
  Windows, the status window shows it too, with **Open the setup page** and **Copy the link**.
- It works once, within 30 minutes. While no account exists, `observer setup-link` prints a new one once
  Observer has started a first time, even while it runs. Under systemd nobody sees the terminal, so it is
  the only way there.
- When Observer listens on every interface, the link names `localhost`, which only a browser on the host
  itself reaches. From another machine, put the host's address in its place and keep the rest:
  `http://192.0.2.10:40125/setup#<token>`.
- The API answers to addresses and `localhost`. A name such as `panel.example.com` must be listed in
  `http.hosts`: until it is, the panel says Observer does not answer to this name.

Once the owner exists, the panel opens the server setup. Other accounts are added under **Settings →
Users and permissions**, each with its roles and a temporary password that works for 72 hours and is
changed at the first sign-in.

A role is a set of permissions given to several accounts at once. A new role starts with nothing
ticked, from a copy of another role, or from a ready-made one, to adjust before it is created:
**Support** sees who is online, writes to a player and reads the logs; **Moderator** also kicks, bans,
follows the players on the map and watches their view; **Administrator** also runs the server day to
day; **Developer** reads the console, the crashes and what changed, and restarts a resource. None of
the four holds a permission the panel marks Critical, such as sending console commands: those are
ticked by hand. An account gives only the permissions it holds itself.

The panel's pages are grouped by what one comes for: **Players** (the players, the live map, the
bans), **Server** (restarts, the cfg, builds, backups, file changes), **Insights** (statistics, drops,
entities, diagnostics) and **Maintenance** (tools, the audit log). The search button beside the logo,
or Ctrl K (⌘ K on a Mac) from any page, opens a search of the pages, of the settings by their name, of
the events and exports the **Documentation** page describes (see [Integrations](#integrations)), and
of the connected players by name or ID. Each account finds only what it may open.

From the host, even while Observer runs:

```sh
observer user list                    # accounts, roles and permissions
observer user reset-password <name>   # a temporary password, and the account's sessions end; the owner too
observer user unlock <name>           # lift the login locks on an account
observer user reset-two-factor <name> # two-factor authentication off, for a lost phone; the owner too
```

### Two-factor authentication

An account with a password turns it on in **My account › Two-factor authentication**: its password
again, then the QR code to scan in an authenticator app (2FAS, Aegis, Google Authenticator, a password
manager), or the key to type, and a first code from the app. The codes follow RFC 6238: 6 digits, a new
one every 30 seconds, SHA-1.

- Ten recovery codes are shown once, when it is turned on. Each signs in once in place of the app's
  code. **New recovery codes** makes ten more and the old ones stop working.
- Signing in then asks for a code after the password, and so does the panel each time it asks for the
  password again. A code works once: the same code is refused a second time, even within its 30 seconds.
  A wrong code counts as a wrong password for the login locks.
- Turning it off, and **New recovery codes**, ask for the password and a code again: the password
  alone never stands for the phone.
- The owner can require it in **Settings › Users and permissions**, once it is on for their own
  account. An account with a password and without it can then only set it up, from the page the panel
  opens on, and the API refuses everything else until it does. Its live connections close at once.
- **Accounts that sign in with Discord need it on in Discord itself** while the owner requires it.
  Discord says whether it is on each time they sign in or confirm who they are with Discord, and only
  then: without it, Discord's sign-in is refused, and an account already signed in can only sign out,
  to sign in again once it is on. Turning it off in Discord later shows at the next Discord sign-in.
  The users list marks each account Discord said has it.
- A lost phone: sign in with a recovery code, or run `observer user reset-two-factor <name>` on the
  host. It turns two-factor authentication off, ends the account's sessions and lifts its login locks;
  it works for the owner too. Each change, and each recovery code used, is in the audit log.

### Asking for the password again

Sensitive actions ask for the password again, and for the code of an account with two-factor
authentication, once 10 minutes have passed since it was last entered; signing in counts. The owner
can make that **1 hour**, **8 hours** or **Only at sign-in** in **Settings › Users and permissions**,
for every account, with the password again; each change is in the audit log. With **Only at sign-in**,
a signed-in panel is never asked again until its session ends (12 hours unused, or 7 days): anyone who
reaches it can then change settings, builds, backups and restarts, and on the owner's session the launch
settings and the server.cfg, without the password.

Whatever the owner chooses, what gives or takes a way in that outlives a session still asks for it after
10 minutes: accounts and roles, the Discord sign-in and its role links, file access, SSH keys and
pipeline keys, a hub's nodes and this node's hub, the two-factor requirement and this setting.
Changing one's own password or two-factor authentication asks for the password every time. A hub
vouches to its nodes only for a password entered in the last 10 minutes, whatever either owner chose.

## The server setup page

Observer runs an existing server in place, or [writes a new one](#a-new-server) in an empty folder. The
setup opens by itself for the owner while nothing is configured, and again from **Server → Run the
setup**. It has four steps:

1. **Server folder.** The full path on the host of the folder that holds `resources` and the cfg, such
   as `C:\FXServer\server-data` or `/srv/fxserver/server-data`. Network paths are not supported.
   FXServer runs from this folder. Observer copies nothing into it, and writes there only what people
   upload over [SFTP](#file-access-over-sftp), the fixes of the [server tools](#server-tools) the
   owner runs or turns on, which the **Tools** page lists each with its backup, and the cfg when the
   owner saves it from the [server.cfg page](#editing-servercfg) or gives the setup a licence key.
2. **Config file.** The cfg FXServer executes, relative to the folder, such as `server.cfg`. The setup
   reads it and the cfgs it runs in turn, changes none of them but for the licence key below, and
   lists what it finds with file and line: blocking problems, warnings and notes, and what the cfg sets
   (game, endpoints, slots, OneSync, hostname, whether a licence key is set). Fix your files, then
   **Check again**; only a blocking problem stops the setup. A cfg without a working licence key gets
   a field for one, with a link to the [Cfx.re portal](https://portal.cfx.re/servers/registration-keys):
   the key is written in the chosen cfg, whose previous text joins its versions, and goes nowhere else,
   not even the audit log.
3. **Build.** Install the build Cfx.re recommends, or import a folder of FXServer you already have. On
   Windows, `FXServer.exe` must carry a valid Rockstar Games signature, and so must `cfx-server.exe`
   for [FiveM Enhanced](#fivem-for-gtav-enhanced). **Skip for now** leaves it to the **FXServer builds** page.
4. **Start.** OneSync, **Start FXServer with Observer**, **Send txAdmin's events too**, and a summary.
   **Save and start** (**Save and restart** when FXServer runs) saves the settings and starts FXServer,
   and the **First launch** checklist follows it: started, port open, licence accepted, Observer bridge
   connected, server ready. Without a build, **Save only** keeps the settings for later.

### A new server

At the **Server folder** step, **A new server** writes one from nothing in place of a server found. It
asks for the folder, empty or not there yet inside a folder that is, the port players connect on over
TCP and UDP (30120 at first), and the players (48 at first). Observer writes two things in that
folder, and nothing outside it:

- `server.cfg`: `endpoint_add_tcp` and `endpoint_add_udp` on the port, `sv_maxclients`,
  `set gamename rdr3` for RedM, `ensure chat` (FXServer's and cfx-server's builds carry the chat) and
  `ensure observer_example`. OneSync stays with the launch settings.
- [`resource/observer_example`](resource/observer_example), under `resources/[local]/`: it prints the
  events Observer raises, for your own resources to follow. Remove it once they do.

It refuses a folder that holds anything, a link, a folder whose parent is missing, and Observer's own
folders; a write that fails takes back what it wrote. The setup then goes on with the new folder as
with one it found: the **Config file** step asks for the licence key, as for any cfg without one, and
writes it in `server.cfg`. Observer downloads nothing for a new server: Cfx.re's `cfx-server-data` is
archived and carries no licence, so a map, a spawn and a game mode come with the resources or the
framework you add.

The **Server** page holds the same settings, [hang detection](#hang-detection), and convars that go on
the command line as `+set <name> <value>`. A name field suggests the convars FXServer declares, from a
catalog read in its sources, and a convar picked there starts at its default; one the catalog does not
know is passed as typed. FXServer applies every `+set` before it runs the cfg, wherever it stands on the
command line, so a convar the cfg sets too keeps the cfg's value, OneSync's included: the page says
where the cfg sets it and which value applies, and lists what only the cfg sets. It refuses secrets on
the command line, since anyone on the host can read it: `sv_licenseKey`, passwords and connection
strings belong in the cfg.

Builds go to `data/artifacts/<build>/`, and builds of cfx-server, the server of FiveM Enhanced, to
`data/artifacts/cfx-server/<build>/`: the two are numbered apart, and a probation never goes back from
one to the other. The **FXServer builds** page lists the catalog, installs and imports
builds, chooses the one FXServer runs, and cleans up old ones. A new build is on probation: until it has
stayed up 10 minutes once ready, a crash or a hang sends FXServer back to the last healthy build. A
server whose heartbeat or HTTP is late when those minutes end passes only once it answers again, so a
hang that began within them fails the probation however long the [hang delay](#hang-detection). With
hang detection off, only a crash fails it, and a silent server still waits to answer before it passes.

**Follow the latest build** (Settings → FXServer builds, off by default) has Observer look for the
newest build Cfx.re lists every hour. It downloads it, as Observer in the audit log, and sets it to wait
for the next scheduled restart, where it starts on probation as any new build. A build that already ran
here, one that failed its probation included, is never taken again. Without a scheduled restart ahead,
nothing is downloaded.

Since the end of 2026 Cfx.re links FXServer's Windows builds as `server.7z` on its download page, and
has a `server.zip` for the recommended and latest builds only: Observer installs those two from Cfx.re,
and the others from its build archive once it keeps them. Linux builds all come as `fx.tar.xz`.

#### The build archive

Cfx.re only offers the builds under its support policy: a build past it can no longer be downloaded
anywhere. Observer keeps a copy of each build's archive, as Cfx.re served it, from the moment Cfx.re
offers it, so that a build stays installable after Cfx.re drops it. The archive is Observer's, shared by
every server, and set in Settings → FXServer builds, by the owner:

- **Builds to keep**: *Current and installed*, the default, keeps the recommended and latest builds and
  every build installed here; *Every build* keeps every build Cfx.re offers for the host's system;
  *Off* downloads nothing. It keeps the builds of the editions the servers run, FiveM Legacy's and
  FiveM Enhanced's (cfx-server), and looks at the catalog a minute after Observer starts, then every
  hour, through the same catalog the servers read.
- **Disk budget**: 20 GB by default, 0 for no limit. Past it, the oldest builds go first, but never
  a build a server runs or waits for, a server's last healthy build, a pinned build, or a build Cfx.re
  no longer offers: that copy is the last one, and only the owner removes it, after a confirmation.
- **Download rate**: 5 MB/s by default, one build at a time. A download stops with Observer.
- **Folder**: `data/build-archive/` unless the owner names another, on another disk for instance,
  taken at Observer's next start. It may be neither one of Observer's own folders nor a server's
  folder, and neither SFTP nor the server tools reach it.

A kept archive passed the checks of an install: a Cfx.re host, its length, the checksum Cfx.re
publishes, the fingerprint of the build's first install, then a trial extraction into the archive's
own staging folder and its signature on Windows. It is hashed again before a build is installed from
it. A build installed here that Cfx.re no longer offers is downloaded again from where it came, and
copied from its folder when that is gone.

The FXServer builds page marks the builds the archive keeps, lists them with whether Cfx.re still
offers them and the end of support it last gave, and installs a build from the archive when Cfx.re no
longer has it, or has it as `server.7z` alone. There the owner pins a build, removes one, or imports an
archive (`server.zip` or `server.7z` on Windows, `fx.tar.xz` on Linux) or a build folder they already
have. Every download, removal and import is in the audit log. Each kept build is a folder,
`<program>-<system>/<build>/`, with the archive and an `archive.json` that says what it holds: a folder
moved into the archive by hand with its `archive.json` is found at the next look.

The catalog reads Cfx.re's versions document first, the one txAdmin reads since 8.1.3: it names the
recommended and latest builds for each platform, and cfx-server's build with the SHA-256 of its
archive. When it gives a checksum, a download that does not match it is refused. The download page,
the changelogs API and the branch listings are read too, and each one stands in for another that
fails; when one does, the Artifacts page says which sources the builds came from.

### Following a start

While FXServer starts, the Overview shows how far it has come: how many resources are up, the
command of the cfg it is at (`ensure [clothes]`, `server.cfg` line 226, 12 of its 150 resources
up), the last resource started and how long ago, the resources that did not start, and the five
slowest so far. The status bar above every page counts them too.

Observer reads this from FXServer's own console: FXServer prints `Started resource <name>` once a
resource is up, and nothing while it starts one. The command it is at is worked out from the
resources each `ensure` and `start` of the cfg starts, a category being every resource under the
folder of that name. When Observer cannot read every command of the cfg, as when it executes a
file inside a resource, the page says so rather than guess.

Once no resource has started for half a minute, the card says how long Observer still waits
before it takes the start for stuck (see hang detection below). Whoever may start and stop the
server can give that start 15 minutes more, as often as needed; the audit log keeps who did. The
hang delay itself is not changed.

### Console findings

The **Console findings** page, under Insights, lists what the console showed since FXServer last
started that points at a fault: script errors with the file and line they came from, scripts not
loaded, resources that did not start or were not found, commands registered twice, files no runtime
reads, state bags past the size FXServer advises, deprecated natives and wrong arguments, cfg lines
FXServer refused, a server list that cannot reach the server, a missing licence key. Each finding
counts its lines, names the resource when the line does, and keeps the last line as the console
showed it. The count starts again at each start, and Observer keeps at most 2,000 findings of one
start.

Observer reads these lines in the shapes FXServer prints them for FiveM Legacy and RedM, and
cfx-server for FiveM Enhanced; a line no rule knows is left alone. The page takes **View the
console**.

### Hang detection

Observer watches two signals while FXServer runs: the heartbeat of its bridge resource, which only
comes while the main loop turns, and FXServer's HTTP endpoints. Once the server is up, one of them
silent for 10 seconds marks it degraded. Silent for the delay under **Server → Hang detection**, 6
minutes by default, the server is hung: Observer writes a dump of it (a report of its threads on Linux),
kills its process tree and starts it again.

A start gives no heartbeat: FXServer runs its cfg before any thread of a resource, the bridge's included.
Until the cfg has run, each resource FXServer starts counts in its place, so a start is hung once it has
started no resource for the delay, however long it takes in all, and the console names the last resource
it started. One resource alone can take minutes on a big server's first start, such as a clothing pack
whose files are read for the first time. Raise the delay, from 1 to 60 minutes, or turn hang detection
off: FXServer is then left running however long it stays silent, until someone restarts it. Either change
applies at once, to a server already starting too, and the delay then counts from the change: turning
detection back on never kills a server that was silent before. A crash is another matter: whenever
FXServer's process exits on its own, Observer restarts it, whatever these settings say, until a crash loop
stops the retries.

### After a crash

While FXServer is down, stuck or starting again after a failure, the status bar above every page says
why: what the crash dump tells, such as an access violation in `citizen-scripting-lua.dll`, or how the
process ended. It counts down to the moment Observer starts FXServer again. **See the crash and the
console before it** opens the crash on the Diagnostics page: the last 200 lines the console printed, the
threads, the files it left. On the Overview, **Needs attention** and **Recent** lead there too. The
address of an open crash can be sent to someone else on the staff.

Each tab of the browser is named after its page and the server, such as `Logs · Los Santos`. From a crash
until FXServer runs again it reads `Crash · Los Santos`, which shows from another tab.

Opening a crash takes **View diagnostics**, and the lines of the console **View the console** as well.

### Stops that wait for your resources

Before FXServer quits, Observer raises `observer:shuttingDown` in your resources, waits 5 seconds,
then sends `quit`. A resource that saves for longer can hold the stop: it calls the bridge's
`holdShutdown` export once, as it starts, and `releaseShutdown` each time it has saved. Observer then
sends `quit` once every resource that holds the stop has released it. The
[integration contract](resource/CONTRACT.md#holding-a-stop) has the two calls and each case.

The wait has a limit, **Server → Wait for resources at a stop**: 60 seconds by default, from 5
seconds to 10 minutes, the owner's to set, applied from the next stop. Past it FXServer quits
anyway, and the console and the audit log name the resources that had not released the stop. Set
to 5 seconds, no resource is waited for longer than before.

While a stop waits, the status bar above every page names the resources it waits for and how long
is left, and whoever may start and stop the server can have FXServer **Quit now**; the audit log
keeps who did, with the resources left behind. The launch settings list which resources of the
running server hold its stops.

This holds for every graceful stop: a stop or a restart from the panel or the host's window, the
schedule's restarts and the single ones someone planned, a build applied by a restart, and Observer
stopping, for an update or by itself. It does not hold when there is no one to wait for or no time:
after a crash, on a server that stopped responding, and when Windows closes Observer's console or
ends the session, which leaves a few seconds only.

### Restarting in a few minutes

**Next restart**, at the top of every page, opens what plans a restart and moves the schedule's. The
question **Restart** asks before it disconnects everyone offers the same with **In a few minutes…**. On
a phone, it is **Plan a restart…** in the **Actions** menu.

**Restart in** 5, 10, 15 or 30 minutes, or an hour, plans a single restart in one press. It takes the
place of the schedule's next restart: plan one at 17:00 for five minutes later, and FXServer restarts at
17:05 and not at 18:00. Cancel it before its time and 18:00 comes back. It does too when FXServer stops,
or starts again on its own, before the planned time, unless the schedule skips a restart that comes so
soon after a start. Turn **Instead of the next one** off to keep both, however soon the next one comes
after yours; when it comes first, it drops yours. With an interval there is nothing to choose: it counts
again from the single restart. **Another time…** takes any number of minutes, or a time of day. The next
restart of the schedule can also move by 5 minutes to an hour, or be skipped, and a skipped one comes
back with **Restore**.

Your resources hear of all of it, and warn the players: `observer:restartScheduled` at once when the
restart comes inside the schedule's warnings, then at each one. With the default warnings, a restart
five minutes ahead is announced at 5, 4, 3, 2 and 1 minutes. When a restart they had heard of no longer
happens, or moves, they get `observer:restartSkipped` or `observer:restartRescheduled`. Observer itself
shows nothing in game: [Integrations](#integrations) says how a resource does.

**Reason, for the players** tells them why, on one line, such as a garage update. It goes to your
resources in the `message` of `observer:restartScheduled`, `observer:restartRescheduled` and
`observer:shuttingDown`, for them to show. Type it before you press an amount, or once the restart is
planned: **Save** then changes the reason and leaves the time. The restart keeps it when you move it. The
restarts of the schedule carry none; one that Observer plans for the memory carries none until someone
gives it one.

Planning a single restart, and saying why, takes the permission **Start and stop the server**. Moving or
skipping a restart of the schedule, taking the place of the next one included, takes **Manage the
schedule**: for an account without it, the next restart happens as well, unless the schedule skips a
restart that comes so soon after a start. The panel says which. The audit log keeps who planned what,
and which restart it took the place of.

## FiveM for GTAV Enhanced

FiveM for GTAV Enhanced is in early access at Cfx.re. It runs on a server of its own, `cfx-server`,
with builds of its own and a numbering of its own: build 182 in December 2026, when the FXServer
build Cfx.re recommended was 38435. Observer runs one edition per server, which the owner picks in
the setup: FiveM Legacy, FiveM Enhanced or RedM. Only the setup changes it, and only while the
server is stopped when the new edition runs another program.

What Observer does differently for Enhanced, from Cfx.re's
[What's Changed in FiveM for GTAV Enhanced](https://docs.fivem.net/docs/developers/legacy-vs-enhanced/):

- OneSync is `on`, its only mode.
- Builds come from the `enhanced` lists of Cfx.re's download page, one per platform. On Windows,
  `cfx-server.exe` must carry Rockstar Games' signature, as `FXServer.exe` does. On Linux, Observer does
  not install cfx-server builds yet: what their archive holds was never checked.
- An import of a cfx-server folder copies what Cfx.re's archive holds and nothing else, so that a
  folder that also holds the server's resources and cfg brings none of them.
- The setup says when the cfg's `gamename` is not the edition's game, and, for Enhanced, what
  cfx-server reads otherwise: convars that do nothing or are gone (`sv_protectServerEntities`,
  `sv_useAccurateSends`, `sv_requestParanoia`…), a second endpoint of one protocol, a game build other
  than 1, and `increase_pool_size` of a pool cfx-server does not grow. The convar catalog lists
  `sv_syncTickRate`, `sv_resourceFileDownloadTimeout` and `sv_devMode`.
- A server id passes to the next player as soon as one leaves. Kicks, the drop of a banned player and
  direct messages name the player's licence too, and the bridge acts only while the player under that
  id holds it ([contract 9](resource/CONTRACT.md#version)). The statistics close a session whose id
  FXServer's list gives to another licence.
- Debug counts nothing: a cfx-server build keeps no Lua scheduler Observer could hook.
- The player drops count a `Client crashed` as a crash, though it carries no crash text to sign: it
  is the whole reason cfx-server gives a player's crash. A crash text that names `GTA5_Enhanced.exe`
  is signed under that one module, with no game build; no such text has been seen yet.
- The [Enhanced readiness](#enhanced-readiness) report says what in a server's resources and cfg
  will not pass as is, before the move or after it.

What was checked on a real cfx-server, build 180 on Windows, on 2026-12-06: the layout of its
archive, the signature of `cfx-server.exe`, and the lines its log wrote for a FiveM Legacy cfg; then,
run by Observer from a server folder apart from its build, its console as Observer reads it, the
start of the bridge, `/info.json`, `/dynamic.json` and `/players.json`, and a graceful stop, which
ends with exit code 0. A start refused for a missing licence key ends with 0 too, and Observer reads
it as a refused licence, not as a crash. cfx-server writes its `cache`, `crashes`, `logs` and
`local-database` folders in the server folder, never in its build. Not verified yet: `/perf/`, which
hang detection reads, a player connecting, and so the bridge's actions on a player and the player
drops, a crash or a hang of cfx-server, and anything on Linux.

## systemd

`observer service print-unit` prints a unit that runs this binary with this configuration, as the
account that runs the command. Run it as the account meant to own the server: it writes nothing, and
prints on stderr the commands that install the unit, with the binary's and the configuration's full
paths, such as:

```sh
/home/fivem/observer/observer --config /home/fivem/observer/observer.toml service print-unit | sudo tee /etc/systemd/system/observer.service
sudo systemctl daemon-reload && sudo systemctl enable --now observer
/home/fivem/observer/observer --config /home/fivem/observer/observer.toml setup-link
```

The unit:

- is `Type=notify`: systemd counts Observer as started once the panel answers, whatever FXServer does;
- runs `<binary> --config <observer.toml> run` as that account, from the configuration's folder;
- restarts Observer on failure, after 5 seconds, and once it exits with 75 after installing an
  update (`RestartForceExitStatus=75`, `SuccessExitStatus=75`); a unit printed before updates
  existed restarts it too, as a failure;
- on stop, sends SIGTERM to Observer alone, which stops FXServer gracefully, then the rest of the
  group (`KillMode=mixed`, `TimeoutStopSec=45`). While resources hold the stop, Observer asks
  systemd for the time it waits (`EXTEND_TIMEOUT_USEC`, systemd 236 or later), so a unit already
  installed needs no change; an older systemd ends the stop after its 45 seconds;
- makes `/usr`, `/boot`, `/efi` and `/etc` read-only (`ProtectSystem=full`), with a private `/tmp`:
  keep Observer's folder and the server's elsewhere, such as `/srv` or a home folder.

Printed as root, it warns that Observer and FXServer would run as root.

### FXServer as an account of its own under systemd

`sudo observer service print-unit --fxserver-account [<name>]` prints a unit that runs FXServer as a local
account apart from Observer, `observer-fxserver` unless named. A resource then can no longer read
Observer's database or its configuration, or change its executable:

- the account comes first, made by `useradd` as the command prints it: a system account with a home of
  its own under `/var/lib/` and no shell, which no one logs in as;
- Observer runs as root, with only the powers it needs (`CapabilityBoundingSet=`): to start FXServer as
  that account, with its home and its name in `HOME`, `USER` and `LOGNAME`; to stop it and read its
  processes; and to reach and set the rights of the files of both. Its files are its own (`UMask=0077`);
- at each start, Observer keeps the account out of its data folder, `observer.toml`, its executable and a
  build archive kept elsewhere, by POSIX access lists, and lets it change the builds' folder,
  `data/artifacts/`, where FXServer runs from. It refuses to start from an executable, or a folder of
  it, that an account other than root may change: keep Observer in a folder only root can change, such
  as `/opt/observer`;
- the account may change the folder of each server the panel names, and loses it once no server names it,
  as on [Windows](#fxserver-as-an-account-of-its-own). A folder above one of them that would keep the
  account out lets it pass through, and nothing more. A server folder that is one of Observer's folders,
  lies inside one or holds one is never given;
- as on Windows, Observer reaches the server folder without following any link where it writes there,
  and copies a clothing resource's files rather than linking them to its own.

The file system must keep access lists, as ext4, XFS and btrfs do. A file moved into a server folder keeps
the access list it had, as `mv` keeps it: copy it in, or upload it over SFTP.

Not verified on a real Linux install yet.

```sh
systemctl status observer      # Status: "FXServer online · 12 / 64 players"
journalctl -u observer -f      # the log, without colour codes
sudo systemctl stop observer   # FXServer stops gracefully first
```

Under systemd the setup link is never printed at start: while no account exists, the log says to run
`observer setup-link`.

## Windows service

`observer service install`, from a terminal opened with **Run as administrator**, installs Observer as a
Windows service for this executable and this configuration, then starts it:

```powershell
C:\Observer\observer.exe --config C:\Observer\observer.toml service install
```

The service:

- starts with Windows, shortly after the services Windows starts first, whether or not anyone signs in:
  signing out no longer stops FXServer;
- runs as `NT SERVICE\Observer`, an account Windows manages, with no password and few rights. The
  install lets it change the executable's folder (where an update writes), the data folder and the
  folder of each server, and read the configuration's folder. FXServer runs as the same account;
- counts as started once the panel answers, whatever FXServer does;
- on a stop (`net stop Observer`, the Services window, `observer service uninstall`), stops FXServer
  gracefully, as Ctrl+C does; while resources hold the stop, it asks Windows for the time they take;
- as Windows shuts down, has two minutes to stop FXServer gracefully;
- starts again 5 seconds after a failure, and once it has installed a release;
- logs to `data\logs\` as always. When it cannot start, the reason is also in the Application event log,
  from the source `Observer`.

Nobody sees a terminal: the setup link is never printed at start, and `observer setup-link` prints one.
The service has no window either. `observer.exe`, started in a session while the service runs, opens the
panel and keeps an icon in the notification area that opens it again; **Close this icon** leaves the
service running.

The install gives the account the folder of each server whose launch settings name one. Installed before
the server setup, or once the panel adds a server or names another folder, run `observer service install`
again: it stops the service, FXServer first, and installs it again with the rights it needs, and takes
back those on a folder no server names any longer. With FXServer as an account of its own, the service
follows the panel by itself.

```powershell
observer service status               # whether it runs, as which account, where it logs
observer service install --dry-run    # what the install would set up, from any terminal
observer service uninstall            # FXServer stops gracefully, then the service and its rights go
```

`--no-start` installs without starting it. Without an elevated terminal, `install` and `uninstall`
refuse and say so; `--dry-run` needs none. `uninstall` leaves Observer's data and the server as they are.

### FXServer as an account of its own

`observer service install --fxserver-account [<name>]` runs FXServer as a local account apart from
Observer, `observer-fxserver` unless named. A resource then can no longer read Observer's database or
its configuration, or change its executable:

- Observer creates the account in the Users group with a password nobody types or sees: it is kept as
  an LSA secret, which only administrators and the system read, and goes on no command line and in no
  log. The account may log on as a service and in no other way, not at the console, over RDP or the
  network, and the sign-in screen leaves it out.
- Observer runs as LocalSystem, with only the privileges it needs to start FXServer as that account,
  with the account's own profile and variables.
- The account may change the builds' folder, `data\artifacts\`, where FXServer writes its crash dumps
  and TLS files, and the folder of each server. While the service runs, it is given the folder of a
  server the panel adds or names another folder for, within a minute, and loses one no server names any
  longer; the folders given are kept in `data\fxserver-folders.txt`, which `uninstall` reads to take them
  back. It may not reach the rest of the data folder, the executable's folder or `observer.toml`.
- Since a resource can then plant a junction in the server folder that Observer, as LocalSystem, would
  follow, Observer reaches that folder without following any link or junction wherever
  [clothing](#clothing) writes or reads there: the deployments, which prepare, put in place and put
  back a resource; the take-over of a resource, and the list of the resources it offers; the store's
  repair from the deployed resource; and the drop folder. A junction met on the way stops the step and
  leaves everything as it was, and a take-over reads no file behind one. Nor does a take-over keep a
  file that another hard link leads to from outside the server folder, unless the store holds that file
  already: such a link may name any file of the host, which the panel would then serve. A clothing
  resource's files are copied into the server folder, as in every mode, never linked to Observer's
  own, which the account may not read. Crash dumps are not taken from a build's `crashes\` that is a junction.
- Since the service runs as LocalSystem, the install refuses an executable that Users, Authenticated
  Users or Everyone can change, and warns when another account can: keep Observer in a folder only
  administrators can change, such as `C:\Program Files\Observer`. It also refuses a server folder that is
  one of Observer's own, lies inside one or holds one; while the service runs, such a folder is never
  given, and the log says why.

`observer service uninstall` deletes the account, with its profile. An account of that name Observer
did not create is never used.

Not verified on a real install yet: the start at boot and the stop at shutdown, and FXServer as an
account of its own.

## Configuration

Observer reads `observer.toml` from the folder it is started in, or the file `--config` names; the
option works with every command. A missing file means the defaults. An unknown key stops Observer with
an error rather than being ignored. Observer reads the file at start only: restart it after a change.
Everything else, such as the launch settings, the schedule and the accounts, is set in the panel and
kept in the database.

Every key, with its default:

```toml
# The database, its backups, the logs and the FXServer builds. A relative path is resolved against
# the folder of observer.toml.
data_dir = "data"

[http]
# The panel's address and port. 40120 and 40122 stay free for txAdmin.
listen = "0.0.0.0:40125"
# The names the panel is reached by, without a port, such as "panel.example.com". Addresses and
# localhost always work; the API refuses any other name, which a stranger's page could point at
# this host.
hosts = []
# The reverse proxies whose X-Forwarded-For and X-Forwarded-Proto are believed: addresses and CIDR
# blocks, IPv4 or IPv6, such as "127.0.0.1" or "172.18.0.0/16". An invalid entry stops Observer
# with an error that names it.
trusted_proxies = []

[log]
# A tracing filter, such as "debug" or "info,observer_web=debug".
level = "info"

# Where SFTP listens. Without this section the owner gives the address in the panel instead; with
# it, the panel cannot change it (see "File access over SFTP").
# [sftp]
# listen = "0.0.0.0:40126"

# The port a hub's nodes connect to, apart from the panel's (see "Nodes and a hub"). Without this
# section the hub feature stays off.
# [hub]
# listen = "0.0.0.0:40131"
# How nodes dial the hub. Without it, the pairing string names the host the panel was reached by.
# url = "wss://hub.example.com:40131"
# "own": a certificate the hub draws itself, pinned by each node. "none": plain websockets, on a
# loopback address only, for a TLS proxy on the same host.
# tls = "own"

# Optional features the host keeps off, which the panel cannot turn on (see "Turning features off").
# [features]
# sftp = "off"
```

Two environment variables apply to the log of `observer run` and `observer fxserver run`:

- `OBSERVER_LOG` replaces `log.level`, with a filter of the same form.
- `NO_COLOR`, set to anything but an empty value, turns off colour codes in the terminal. There are none
  when the log does not go to a terminal anyway, and never in the log files.

## Reference

### Data folder

```text
data/
├── observer.sqlite3       the state: accounts, sessions, audit log, settings, schedule, builds
├── metrics.sqlite3        the statistics, never backed up
├── changes.sqlite3        what each start of FXServer ran from, never backed up
├── logs.sqlite3           the lines of the log channels, never backed up
├── observer.lock          held by the Observer that uses this folder
├── backups/               observer-<UTC time>-<kind>.sqlite3
├── logs/
│   ├── observer.<date>.log           Observer's log, one file a day, the last 14 kept
│   └── console/console-<date>.log    FXServer's console, 14 days and 2 GiB at most
├── artifacts/
│   ├── <build>/           a build of FXServer
│   ├── cfx-server/<build>/ a build of cfx-server, for FiveM Enhanced
│   ├── .staging/          downloads and extractions in progress
│   └── .trash/            deleted builds on their way out
├── build-archive/         the build archive, unless the owner names another folder
│   ├── fxserver-<system>/<build>/   an archive Cfx.re served, or a build folder's copy, and archive.json
│   ├── cfx-server-<system>/<build>/ the same for cfx-server
│   ├── .staging/          downloads and trial extractions in progress
│   └── .trash/            removed builds on their way out
├── crashes/               FXServer's crash dumps and hang snapshots: the last 10, 20 GiB at most
├── map/                   the live map's image, as the owner gave it, and the tiles it is cut into
├── tools/backups/         the originals of the files the server tools changed, each with a .json
├── database-backups/.work/ the game database's backup or restore under way, emptied at every start
├── database-backups/restore.json while a restore runs, for the next start to say one was cut short
├── updates/               the release being installed (staging/), how the last install ended
│                          (last.json), and while one restarts Observer, handover.json
├── clothing/              the clothing projects: their files by digest (blobs/), their versions,
│                          trash, builds and deployments (projects/<id>/), deleted ones (trash/)
├── servers/<id>/          each server past the first: its own metrics, changes and logs databases,
│                          console logs, crash dumps, tools' backups and clothing projects
├── servers/.removed/      the folders of removed servers, set aside as <id>-<UTC time>
├── hub/                   a hub's key and the certificate of its nodes' port
├── node/node-key          a node's key, outside the database and its backups
├── fxserver-folders.txt   the server folders FXServer's own account was given, when it runs apart
└── fxserver.pid           Linux: the running FXServer, which the next start ends if Observer died
```

While Observer runs, each database also has its `-wal` and `-shm` files. A console log file past 256 MiB
goes on in `console-<date>.<n>.log`.

The last 200 lines of the console before a crash or a hang, 64 KB at most, are kept with its record in
`observer.sqlite3`, their secrets masked as everywhere: for 14 days, as the console's own files, and for
the 50 latest crashes. The Diagnostics page shows them to an account that has both **View diagnostics**
and **View the console**.

The backups are complete snapshots of the state database:

| Kind | When | Kept |
|---|---|---|
| `daily` | at start when none is younger than a day, then once a day | 7 |
| `pre-migration` | before a new version changes the database's schema | 3 |
| `manual` | `observer db backup`, while Observer is stopped | 10 |
| `pre-update` | just before an update swaps Observer's executable | 3 |

### Ports

| Port | What |
|---|---|
| 40125/TCP (`http.listen`) | The panel, its API and its websocket (`/api/ws`). |
| 40126/TCP, or the port the owner gives | File access over SFTP. Closed until the owner gives its address in the panel or `[sftp]` names it in `observer.toml`, and while SFTP is [turned off](#turning-features-off). |
| 40131/TCP, or the port `[hub]` names | A hub's nodes, over TLS: closed unless `[hub]` names it and the hub feature is on. See [Nodes and a hub](#nodes-and-a-hub). |
| The cfg's endpoints, such as 30120 TCP and UDP | FXServer's own. Observer reads FXServer's HTTP endpoint (`/dynamic.json`, `/info.json`, `/perf/`, `/players.json`) on the cfg's first `endpoint_add_tcp`, through loopback when that one listens on every interface. The games of watched players post there the state of the [player views](#player-views) and the clips of the [death recordings](#death-recordings), which Observer takes through the same endpoint. |

### Outbound connections

Observer itself talks to Cfx.re, over HTTPS on port 443, when someone lists or installs builds from
the panel, the setup or `observer artifacts`, and every hour for the [build archive](#the-build-archive)
unless its mode is off, and to GitHub, every 6 hours and when the owner checks
or installs an update, unless [updates](#updates) are turned off. It follows redirects only to the
same hosts and ignores proxy settings. Once the owner sets up signing in with Discord, it talks to
Discord at each Discord sign-in and every 2 minutes, following no redirect. FXServer's own traffic
is FXServer's. The database backups reach the database server and the SFTP hosts and S3 endpoints
the owner adds as destinations, nothing else. A [node](#nodes-and-a-hub) connects to its hub's
address, the one its pairing string names. Once the owner sets up a LiveKit server for the
[player views](#player-views), Observer calls its room API at that address, over HTTPS for a
`wss://` address, following no redirect: as the key is saved, as a view ends, and as a member of the
staff stops watching.

| Host | For |
|---|---|
| `txapi.cfx-services.net` | Cfx.re's versions document, `GET /versions/v1/all`: recommended and latest builds, cfx-server's with a checksum. txApi also takes txAdmin's telemetry; Observer sends it nothing |
| `docs.fivem.net` | the download page: recommended and latest builds, and cfx-server's |
| `changelogs-live.fivem.net` | recommended and latest builds, end of support and end of life |
| `runtime.fivem.net` | the build listings of test branches, and the archives of older builds, which the build archive downloads again for a build installed here |
| `cfx-downloads.akamaized.net`, `downloads.cfx-services.net` | the archives Cfx.re has linked since the end of 2026 |
| `api.github.com` | Observer's latest release, without an account: 60 checks an hour per address |
| `github.com`, `release-assets.githubusercontent.com`, `objects.githubusercontent.com` | a release's archive, its checksums and their signature |
| `discord.com` | a Discord sign-in: the code traded for a token, who the user is, the token revoked at once; through the bot, the server's roles and each Discord account's roles, every 2 minutes |

The panel, in the browser, loads everything from Observer, with two exceptions: the [live map](#live-map)
loads Rockstar's map of GTA V from `s.rsg.sc` unless its settings say **My image** or **Grid**, which
Observer itself never talks to, and a [player's view](#player-views) plays from the LiveKit server the
owner set up.

Cfx.re's [Platform License Agreement](https://fivem.net/terms) covers the server builds you download.

### Command line

| Command | |
|---|---|
| `observer [run]` | Run Observer in the foreground. `--no-window` on Windows: no status window, no tray. `--keep-running` on Windows: start it again in the same console once it has installed a release, and after a crash, see [Keep it running](#keep-it-running). `--fxserver-account <name>` on Linux, as root: FXServer runs as that local account, see [FXServer as an account of its own under systemd](#fxserver-as-an-account-of-its-own-under-systemd). |
| `observer setup-link` | A new link that creates the owner, while no account exists. |
| `observer user list` | Accounts, roles and permissions. |
| `observer user reset-password <name>` | A temporary password, and the account's sessions end. |
| `observer user unlock <name>` | Lift the login locks on an account, from every network. |
| `observer user reset-two-factor <name>` | Turn off an account's two-factor authentication, end its sessions and lift its login locks. |
| `observer node pair` | Pair this Observer with a hub: paste the hub's pairing string on standard input. See [Nodes and a hub](#nodes-and-a-hub). |
| `observer node unpair` | Forget the hub and this node's key. |
| `observer artifacts list` | This platform's builds with channel, dates and support. `--platform windows\|linux`, `--branch <name>` for a test branch, `--all` for old builds only the support policy names. |
| `observer artifacts install <build>` | Download, verify and install a build into `data/artifacts/`. `--branch <name>`, `--allow-end-of-life`. |
| `observer db check` | The database's integrity and schema version, while Observer is stopped. |
| `observer db backup` | A manual backup, while Observer is stopped. |
| `observer fxserver run --build <folder> --data <folder>` | FXServer under the supervisor in the foreground, without the panel or the database, while Observer is stopped. `--cfg`, `--onesync`, `--port`, `--set NAME=VALUE`, `--hang-timeout <minutes>` from 1 to 60 (6 by default) or `--no-hang-detection`, see [Hang detection](#hang-detection). |
| `observer service install` | Windows: install the service and start it, from an elevated terminal. `--fxserver-account [<name>]`, `--no-start`, `--dry-run`. See [Windows service](#windows-service). |
| `observer service uninstall` | Windows: stop FXServer gracefully, then remove the service and its rights. `--dry-run`. |
| `observer service status` | Windows: whether the service runs, as which account, and where it logs. |
| `observer service print-unit` | Linux: the systemd unit, see [systemd](#systemd). `--fxserver-account [<name>]`, printed with sudo. |
| `observer tools run duplicate-archetypes` | Find duplicate archetypes and print the report. `--fix` while Observer is stopped, `--json`, `--data <folder>`, `--cfg <file>` or `--all-resources`. Exits with 2 while duplicates are left, 1 on an error. See [Server tools](#server-tools). |
| `observer tools undo duplicate-archetypes` | Put back what fixes took out, while Observer is stopped: `--run <id>` or `--all`, and `--data <folder>`. |
| `observer tools readiness` | Report what will not pass as is on FiveM for GTAV Enhanced: `--json`, `--data <folder>`, `--cfg <file>`. Reads only. Exits with 2 while something blocks, 1 on an error. See [Enhanced readiness](#enhanced-readiness). |
| `observer tools config duplicate-archetypes` | Print the tool's settings, or change them: `--at-start`, `--differences`, `--escrowed`, `--exclude <name>`, `--include <name>`. |

The `user`, `setup-link`, `node` and `artifacts` commands, `tools run` without `--fix` and `tools config` work
while Observer runs. `--version` names the commit a release was built from. `fxserver run` and the
`tools` commands work on the first server unless `--server <id>` names another, by the id
**Settings › Servers** shows; an id Observer does not have is refused.

## HTTPS

Observer serves plain HTTP and no TLS of its own. Passwords and console commands cross the network in
clear text unless the panel stays on the host, sits behind a reverse proxy that terminates HTTPS, or is
reached over a VPN.

- At start, when `listen` is not a loopback address and no proxy is trusted, Observer logs: `the panel
  is served over plain HTTP on 0.0.0.0:40125; put it behind an HTTPS proxy or reach it over a VPN`.
- Opened over plain HTTP at a name other than `localhost` or a name under it, such as
  `observer.localhost`, an address in `127.0.0.0/8` or `[::1]`, the panel shows a warning that cannot
  be dismissed: **Unencrypted connection.** It goes once the page is served over HTTPS.

Behind a proxy, set three keys:

```toml
[http]
listen = "127.0.0.1:40125"           # the proxy on the same host: no direct plain-HTTP access
hosts = ["panel.example.com"]        # the public name
trusted_proxies = ["127.0.0.1"]      # the proxy, as Observer sees it
```

- `trusted_proxies` holds the proxy's address as Observer sees it: `127.0.0.1` for a proxy on the same
  host. When Traefik runs in Docker and Observer on the host, it is the Docker network's block, such as
  `172.18.0.0/16` (`docker network inspect` shows it); Observer must then listen on an address the
  container reaches, with the port closed to the outside. Trust nothing wider.
- Trusting `127.0.0.1` trusts every process on the host, FXServer's resources included
  (`PerformHttpRequest`): any of them can claim any client address, which weakens the login throttling
  by address and the address in the audit log. A proxy in Docker, trusted by its network's block,
  avoids this.
- `X-Forwarded-For` and `X-Forwarded-Proto` are read from trusted peers only, and the client's address
  is the first entry from the right that is not a trusted proxy. The proxy must write those headers
  itself, not pass on the client's. `X-Forwarded-Host` and `Forwarded` are never read.
- The proxy must pass the browser's `Host` unchanged: Observer accepts a change, and the websocket's
  opening, only from the origin `<scheme>://<Host>`, exactly.
- Behind HTTPS, the session cookie gets `Secure`, and every response carries
  `Strict-Transport-Security: max-age=31536000`, without `includeSubDomains`. A proxy that adds its own
  sends the header twice.
- A browser that saw that header reaches the name over HTTPS only, on every port, for a year. Give the
  panel a name of its own, which no plain-HTTP service shares: txAdmin on port 40120 under the same name
  would no longer open in that browser.
- The setup link names the `listen` address. Behind the proxy, open the same path and fragment on the
  public name: `https://panel.example.com/setup#<token>`.
- Browser notifications need HTTPS too, or a panel opened on the host itself. Each person turns them
  on under **Settings → My account → Browser notifications**, for the browser they use: while the
  panel is open in a tab they are not looking at, the browser tells them FXServer crashed, hung, did
  not start again, stopped answering, that a new build failed its trial, that a backup of the database
  failed or missed a destination, that the disk is nearly full, or that an alert rule of the log
  channels matched a line they read. Over HTTPS, a phone can add the panel to its home screen from the
  browser's menu.

### Traefik

Traefik passes the original `Host` (`passHostHeader`, on by default: leave it on), sets
`X-Forwarded-For` and `X-Forwarded-Proto`, and upgrades the websocket by itself. It drops the
`X-Forwarded-*` headers a client sends unless the entry point trusts it: never set
`forwardedHeaders.insecure`. A router in the file provider's dynamic configuration:

```yaml
http:
  routers:
    observer:
      rule: Host(`panel.example.com`)
      entryPoints: [websecure]
      service: observer
      tls:
        certResolver: letsencrypt
  services:
    observer:
      loadBalancer:
        servers:
          - url: http://127.0.0.1:40125
```

### nginx

```nginx
# In the http block.
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}

server {
    listen 443 ssl;
    server_name panel.example.com;
    ssl_certificate     /etc/letsencrypt/live/panel.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/panel.example.com/privkey.pem;

    location / {
        proxy_pass http://127.0.0.1:40125;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
    }
}
```

When the public address carries a port, such as `https://panel.example.com:8443`, use
`proxy_set_header Host $http_host;`: `$host` drops the port, and the origin would no longer match.
Observer pings the websocket every 20 seconds, well within nginx's default 60-second
`proxy_read_timeout`. The panel opens `wss://` by itself when the page is HTTPS.

## Editing server.cfg

**Server → server.cfg**, for the owner alone, edits the cfg of the launch settings in two views of the
same text.

- **Guided** gives a field to the lines most servers change: the server name, the project name and
  description, the tags, the language, the slots, the game build, the game address, the licence key
  and the Steam Web API key. Each field names the line it is written on, or says that a save adds
  one. Below them, every line that starts a resource or a category has a switch: off comments the
  line out, on puts it back, and the order stays the order of the file. A line that starts something
  neither the server folder nor the build holds is flagged.
- **File** is the whole text, with line numbers, and the checks of the [server setup](#the-server-setup-page)
  read again as you type: what blocks a start, what FXServer will skip, with the file and the line.

A save rewrites only what you changed: comments, blank lines, order, line ends and a byte order mark stay
as they were. It asks for your password, applies at the next start of FXServer, and is refused when the
file on disk is no longer the one you started from. **See the changes** shows the lines a save would
change before you save. Ctrl S (⌘ S on a Mac) saves too, here and on every page of the Settings, and
leaving either with something not saved asks first, whether for another page or another server, to sign
out or to close the tab. What is typed in a dialog, such as a new role or a ban template, goes with it
without a question. So do a new password, a hub's pairing string, a server's new name, and whatever is
typed but not added yet, such as a server, a node or an SSH key.

Secrets never reach the browser. The values of `sv_licenseKey`, `mysql_connection_string`,
`rcon_password`, `sv_tebexSecret`, `steam_webApiKey`, a Discord webhook's token and anything else the
[file changes](#what-changed-since-the-last-start) hide stand in the text as `<<secret-1>>`,
`<<secret-2>>`. A save puts each one back where its mark still is; typing over a mark replaces the
secret. The comparisons show them as `[REDACTED]`.

Before each save, Observer keeps the file as it was in its own database: the latest 20 versions,
with who replaced each and when, secrets included as the file held them. **Earlier versions** compares
any of them with the file and puts one back, which keeps the current file as a version too. The audit
log records each save and each version put back with the number of lines added and removed, never
their text.

The page edits a plain UTF-8 file of at most 512 KiB. It refuses a link, a read-only file, a file in
another encoding, which a save would damage, and the files the cfg runs with `exec`: those are edited on the host,
and the checks still read them.

## Resources

The **Resources** page lists every resource FXServer knows while the server runs: the server's own
under their category folder (`[core]/[ox]`), then those of the build (`system_resources`). Each has
its state, its manifest's version and what last happened to it since the start: started, stopped or
restarted, how long ago, by whom when it was asked on this page, and with which resource when
FXServer stopped it along with another. A resource FXServer said it could not start is marked **Did
not start**. One it warned about as it started it carries the count of its warnings, and says what
they were: streamed files that are heavy or oversized, files its manifest names and does not hold.
The filters count each kind, the search narrows the list by name, a folder folds under the line that
counts what it has started, which the browser remembers, and the page follows the server as it goes:
nothing to reload.

The list is FXServer's own. The bridge reports it once the cfg has run, and again after each rescan:
while the server starts, the page says how many resources are up so far.

While FXServer is stopped, the page reads the server folder instead, as FXServer would at its next
start: the `[category]` folders opened in turn and every other folder a resource, as
`ServerResourceList::ScanResources` walks `resources/`, then the cfg's `start`, `ensure`, `stop` and
`restart` replayed with each manifest's dependencies, as `ServerResources.cpp` runs them. Every
resource there is marked **Not running**, with what the next start makes of it: it starts with the cfg,
the cfg does not start it, FXServer refuses its manifest, it has no `fxmanifest.lua` or
`__resource.lua`, or another folder has its name and FXServer loads the one it finds first. The page
also names what the cfg starts that no folder holds, once a build is selected, and says when the cfg
runs a file Observer could not read. **Read again** reads the folder anew. The build's own
`system_resources` show once FXServer runs, and RedM's folders are not read.

With **Start and stop resources**, each row gets **Start**, or **Restart** and **Stop**, and the page
gets **Rescan**. Each is FXServer's own console command, `start`, `stop`, `restart` or `refresh`,
which Observer writes with the name FXServer listed. The line shows in the live console under the
account's name, and every order is in the audit log. Until FXServer has answered an order, its row
says who asked for it, to everyone who has the page open, and takes no other.

- **What stops with a resource.** Before it stops a resource, FXServer stops every started resource
  that depends on it, by the `dependency` and `dependencies` of their manifests, and it starts none
  of them again. A restart is a stop and a start, so it does the same. The page names them before a
  stop or a restart that takes others along, and a restart offers to start them again once the
  resource is back, which Observer does with one `start` each.
- **Start** starts what the resource depends on first, as FXServer does.
- **Rescan** has FXServer read its resource folders again: a folder added since the start becomes a
  resource, a manifest that changed is read again. Nothing starts or stops, and the page says what
  FXServer found.
- **Until the next restart.** What is started or stopped here lasts as long as the run: the cfg
  decides what starts with the server (see [Editing server.cfg](#editing-servercfg)).

Whoever has **View the dashboard** or **Start and stop resources** reads the page; the folder read
while FXServer is stopped takes the first. Its buttons take
the second, a permission of its own, and sensitive: a stopped resource is gone for every player.

**Limits.**

- **Names the console cannot take.** An order is a console line, so Observer only writes a name made
  of letters, digits, `_`, `-` and `.`, 64 characters at most. A resource named otherwise is listed
  with **Console only** in place of its buttons.
- **Observer's bridge is not listed,** and no order reaches it: it is how Observer hears the server.
- **A folder deleted while the server runs** stays listed until the server restarts, since FXServer
  keeps the resource it read. A folder whose manifest is missing or broken is no resource to
  FXServer, and is not listed.
- **The first 5,000 resources** are listed; the page says so when FXServer knows more.

## File access over SFTP

Observer can let people and CI pipelines read and change chosen parts of the server folder over SFTP,
the file transfer of SSH. Its port stays closed until it has an address to listen on, which the owner
gives in the panel, under **Settings → File access**, with the password again: every address of the
host, the host itself only (for a tunnel), or one of its addresses, and a port. The port opens, moves
and closes at once, without a restart of Observer or of FXServer, and each change is in the audit log.
A port that does not open, because another program holds it for one, never stops Observer: the panel
says what the host answered, and SFTP waits until the address is given again or changed.

A host that wants the address out of the panel's reach names it in `observer.toml`:

```toml
[sftp]
listen = "0.0.0.0:40126"
```

The panel then shows that address and cannot change it; it is read at Observer's start, which stops if
the port is taken. `GET /api/settings/sftp` (**View settings**) says where SFTP listens, whether the
file names the address, whether the port is open and the fingerprint of its host key;
`PUT /api/settings/sftp` is the owner's.

The first time the port opens, Observer makes the server's SSH host key. Its fingerprint is beside the
address in the panel and in the log (`SFTP listening ... fingerprint=SHA256:...`); clients compare it on
their first connection. Expose the port directly: behind a TCP proxy every client would share the
proxy's address, which the lockouts and the pipelines' allowed networks rely on. Allow the port in the
firewall only for the networks that need it.

In the panel, under **Files**:

- **Groups** say what is reachable, folder by folder: allow or deny rules with rights (list, read,
  create, modify, rename, delete, make and remove folders), name filters such as `*.ytd`, and an
  optional largest file. A deny always wins. Each group shows its reach: **Read**, **Assets** (changes
  only textures, models, images, audio and fonts) or **Code** (anything else, which runs code on the
  host). Only the owner writes groups.
- **People** log in with their username and SSH keys they add themselves under **My account**
  (Ed25519 or ECDSA; `ssh-keygen -t ed25519` makes one). The owner, or someone with the permission to
  manage file access, gives them groups; Code groups stay the owner's to give.
- **Pipelines** log in as `+name` with a key Observer makes and shows once, valid 90 days by default
  and 365 at most, optionally from allowed networks only. Store the private key in the CI's secrets;
  a deploy step then runs, for example:

  ```sh
  sftp -b deploy.txt -P 40126 -i deploy.key -o StrictHostKeyChecking=yes +deploy-main@panel.example.com
  ```

  A pipeline is edited in place: switched off, its groups, its allowed networks, its key's end, a rate
  for each of its sessions and a daily upload budget (UTC days). Taking from it is for anyone who
  manages file access; giving it more (on again, a group, a wider network, a higher cap, a later end)
  is the owner's. **New key** makes a new pair, shows its private key once and revokes the old one at
  once; **Revoke the key** leaves the pipeline without a key until it gets a new one.

Groups belong to a server: each reaches that server's folder. A login whose groups are all on one
server lands in its folder; with groups on several, its root holds a folder per server, named by the
server's id (`/default/resources/…`, `/test/resources/…`), each under the rules of its own groups,
and a file never moves from one to another. While the `servers` feature is off, only the first
server's folder is served.

**Live sessions** lists who is logged in now, from which address, on which servers, and the files and
bytes each read and wrote; closing one ends its transfers (an unfinished upload is thrown away), and
it may log in again until its access is taken away. Each session's opening and end are in the audit
log, the end with what it read and wrote. **Transfer limits**, the owner's, apply at once: the upload
rate every session shares (50 MB/s by default), the free space an upload must leave on the server
folder's disk (2 GiB), and the connections that have not logged in yet, 64 at once and 8 from one
network (an IPv4 address or an IPv6 /64): one more is closed as it comes, and each has a minute to log
in. A session ends at once when a server it reaches is removed or its folder moves.

While SFTP is off, its routes refuse except what revokes a leaked key: each person still removes their
own keys under **My account**, and a manager of file access still revokes a pipeline's key or deletes
the pipeline. No port opens for it.

Whatever the groups say, no one reaches the files the server's cfg runs: the cfg of the launch
settings and every file its `exec` lines reach, there or not yet, whatever their extension. They hold
the licence key and the database string, and run with every right on the console. Observer reads that
chain again as soon as one of its files changes, and an upload that would land on one of them is
refused when it ends. While part of the chain cannot be read (an `exec @resource/…`, a file over 1 MiB,
a chain too deep or too long, a path on another host), every `*.cfg` file is refused; any other `.cfg`
file is an ordinary file. Nor does anyone reach `cache/`, Observer's own folders and `observer.toml`,
the folder of another server lying inside this one, `.git`, `.env` files and key files. Every change is
in the audit log; uploads are written to a temporary file and swapped in only when complete, so
FXServer never reads half a file. Observer never restarts a resource after an upload: restart it on the
[Resources](#resources) page, or let your own resource react to `observer:filesChanged`, which tells the
server's resources what each login changed, a few seconds of it at a time
([contract 11](resource/CONTRACT.md#observerfileschanged)).

A folder renames or moves with everything in it, within one server's folder. Observer first walks it
while no upload, folder change or tool write lands: each entry below must be renamable where it is and
creatable where it goes, under no deny rule at either path, gaining no right there, and none of the
files refused above. A link, a junction or a mount point inside refuses the move, and so does a folder
of more than 10,000 entries; Windows also refuses it while a file inside is open, by FXServer or by an
upload under way. A folder never moves into itself or over another entry. The audit log has one entry
for the move, with the number of entries it carried, and **File changes** credits whoever moved it for
every file below.

## What changed since the last start

At each start of FXServer, Observer records what the server runs from: the build and the game build,
the launch settings, the cfg files `exec` reaches, and every resource under `resources/` with its
manifest's version, its git head, its npm packages and a digest of each file. The server never waits
for it: the folder is listed as FXServer boots, and the files that changed are read once the server
is online, at 64 MB/s at most. The first start reads everything once, in the background; later starts
read only what changed.

The **File changes** page compares the last two starts, any two, or the last start with the disk now
(**Check the disk**: what the next restart will apply). When a restart cut the previous start's reading
short, the last start is compared with the latest one that was read in full. It shows what txAdmin cannot: a resource whose
files changed while its version did not. Text files (Lua, JS, JSON, cfg, YAML and the like, up to
1 MiB) get line diffs; escrow-encrypted, binary and minified files are compared by size and hash.

- **Secrets.** Contents are masked before they are stored: convar secrets, webhook URLs, bot tokens,
  API keys, private keys, `Authorization` headers, credentials in connection strings and values given
  to names such as `password` or `token` (in code, JSON, YAML, TOML or XML) become `[REDACTED]`, and the diff only says when one changed. `.env`, key files and
  `txData` are never stored. A secret in a shape no rule knows stays visible to whoever may read
  contents, so the owner can hide more files with patterns and purge what a file left in the history.
- **Who sees what.** *View changes* shows the history, versions, files and counts; *Read changed
  files* adds the diffs and whole files and is critical: it is the server's code. Reading contents is
  in the audit log. The cfg files and the launch configuration stay the owner's alone, as they are in
  the launch settings.
- **Storage.** `changes.sqlite3` keeps starts 180 days and 2 GB of compressed text by default, the
  oldest contents dropped first; it is never in the daily backup, and a copy that cannot be read is set
  aside and started again, as the statistics are. Every file is read again once a week to catch a copy
  that kept both size and time.
- **For resources.** `observer:startChanges` tells your resources what changed once a start's files are
  read: post it to your staff's channel your way (see the contract).

## Clothing

Observer manages clothing resources for the freemode peds, `mp_m_freemode_01` and
`mp_f_freemode_01`, the way Vestium does on a desktop: the projects live in Observer's data folder,
and each builds one resource of the server folder. **Clothing view** reads them, **Clothing manage**
changes them, and **Clothing deploy** puts back the resource before the latest deployment. Every change
is in the audit log.

- **A project and its packs.** A project builds one resource, under `resources/` and the category
  folders it names, such as `[clothes]`. It holds one pack or more; each pack is a collection, either
  one of the project's own (`c_my_pack`) or one that takes the place of a Rockstar collection
  (`mp2024_01`). A garment's place in its slot is its rank among the garments and dummies of the same
  pack, gender and slot: a dummy holds a place so that the ones after it keep theirs. A slot holds 128
  places, or 255 with **Extended slots** for recent FiveM servers; past that, a pack either refuses or
  goes on in further collections (`c_my_pack2`) when it is set to split. A pack whose name ends with a
  digit goes on in `c_pack_01_2`, `c_pack_01_3`, so that `c_pack_012` does not read as a pack of its
  own; a further collection already built or deployed as `c_pack_012` keeps that name, since players'
  saved outfits point to it, and only those made from now on take the new form.
- **Taking over a resource.** A resource of the server that streams clothing becomes a project: one
  pack per collection, every garment at the place its file name gives, dummies in the holes, and what
  the file names do not say read from its YMT files and its `pedalternatevariations.meta` (texture
  counts, heels, flags, what a mask does to the hair, hat hair). The places Rockstar keeps for the
  consoles in a replaced collection come from the resource's own `gen9_reserved.json`, since a server
  holds no game to scan. Nothing in the resource changes until the project is deployed.
- **Importing.** Files, folders or a zip go up from the panel, are read by their names
  (`jbib_000_u.ydd`, `jbib_diff_000_a_uni.ytd`, `_1` for first person, `.yld` for physics), and the
  garments go to the pack asked for, or the next one with room. What the names do not resolve waits
  for a decision. A file sent is 64 MB at most, a zip is read entry by entry with its sizes counted as
  it inflates, and an entry whose path leaves the archive is refused.
- **Every change is a version.** Undo and Redo move between versions, which every account sees;
  restoring an earlier version makes a new one. A deleted garment leaves a dummy in its place when
  the project says so, and goes to the trash, from where it comes back. A deleted project goes to the
  trash whole; its resource stays in the server folder. **Freeze** keeps the places where they are: a
  deletion always leaves a dummy, and nothing moves to another place, slot or pack.
- **Findings.** Vestium's checks, with their severity: a slot past its limit, more than 26 textures,
  a prop count past 255 in one YMT, the YMT files a game build has room for, the same model twice,
  textures that are not powers of two, have no mipmaps or are larger than needed, a file past the
  16 MB the game streams. An error holds the build back; the version built before stays ready.
- **The build.** After every change, Observer builds the project in the background as Vestium
  does, with the same file names, the same YMT values and the same metas, and prepares it beside the
  server's resource. The resource holds its own copies of the project's files: an editor, `cp` or an
  SFTP server that writes one of them in place changes that file alone, never a version of the
  project. The first deployment copies the whole pack into the server folder, which then holds it a
  second time on the disk; the ones after copy only the files that changed. Before the next start of
  FXServer, two renames swap it in, and the resource it
  replaces is kept whole. If FXServer then says it could not start the resource, the one before goes
  back at the start after; **Roll back** asks for that by hand. A start that comes during a long change
  of the projects, such as a take-over or a check of the store, waits for it 15 seconds at most: the
  build then goes in place at the start after, while a resource that must go back always waits.
- **Beside a running server.** Builds, texture conversions, deployments and imports take a few
  threads at once, a quarter of the machine's processors and at most eight unless **Threads for the
  clothing work** says otherwise, and each of them runs below FXServer: the lowest priority of its
  class on Windows, nice 10 on Linux. While FXServer reports hitches, and for 30 seconds after the
  last one, the work goes on one thread.
- **What the resource exposes.** The generated resource carries `observer_clothing.lua`, which
  exports `GetHiddenIndexes()`, `GetDump()` and `GetCollections()` on the server and on the clients:
  `exports['<resource>']:GetHiddenIndexes()` returns the places a clothing shop must not offer, keyed
  by sex (1 male, 2 female), then by collection, then `components` or `props`, then slot and index.
  The data is written by the same build as the streamed files.
- **Output formats.** Templates the build renders into the resource, in Jinja (`minijinja`, with no
  file and no network reachable from a template). Two come with every project, as Vestium writes them:
  `clothes_hidden_indexes.lua` and `clothes_dump.json`. An owner changes them or adds their own, with
  a preview; a format whose output is not valid JSON, or whose Lua leaves a string, a bracket or a
  block open, is refused.
- **FiveM for GTAV Enhanced.** A project set to Enhanced, or to both, also writes `stream_enhanced/`,
  which Enhanced streams in place of `stream/`. Textures are converted from Legacy by OpenRage; models
  are not, since converting one without the game's shader data drops its shader parameters: each
  garment takes its Gen9 model beside the Legacy one, and the findings name those missing.
- **Previews.** Each garment's model as a binary glTF and each texture as PNG, both read from the
  game files by OpenRage, without a game install. With **pedPreview**, off by default, the garment is
  worn by the freemode ped, built from the ped's files the owner sends once from their own install;
  with **pedAnimations** too, it moves with the `.ycd` clips they send.
- **Textures and levels of detail.** A texture comes from a `.ytd` or from an image (PNG, JPEG, TGA,
  BMP, TIFF, DDS or PSD), converted on the server. A model's missing levels of detail, or one level
  again, are made from its high level by OpenRage's decimator, with the triangles before and after
  shown first; every change is a version.

The game files are read and written by OpenRage's `or-io` and `or-interchange` (MIT), a submodule
pinned on a commit. The rules that number, check and build a project are ported from Vestium.

## Server tools

Server tools look in the server's resources for problems FXServer does not report, or reports where
nobody reads, and repair those they can without changing what players see. A tool runs when the
owner asks, on the **Tools** page or from the [command line](#command-line), and before every start
of FXServer once the owner turns that on. Nothing is written into the server folder until the owner
runs a fix, stages one or turns fixes on.

The **Tools** page, the owner's, gives each tool a card: what it found last, when, and the way in.
**Needs attention** and **Never run** filter them. Beside the cards:

- **Staged for the next restart**: the fix that waits for the next start of FXServer, with the way
  to drop it.
- **Before each start**: what each tool does before FXServer starts, changed in place.
- **Latest runs**: the last run of each tool; every run that wrote is in the audit log.

Five tools are listed:

- **Duplicate archetypes**, below, which scans, fixes and undoes.
- **cfg check**: the checks of the [server.cfg page](#editing-servercfg), counted, with the way to
  the editor.
- **Enhanced readiness**, below: what will not pass as is on FiveM for GTAV Enhanced, and what to
  do.
- **Heavy assets**: the streamed models and textures FXServer warned about as it last started their
  resource, heaviest first, with the size it measured and whether it called them oversized. The
  texture dictionaries among them can be made lighter: see [Heavy textures](#heavy-textures).
- **Missing files**: the files a manifest names that its resource does not hold, with the manifest
  and the line that name each.

The last two are read from FXServer's console as it starts its resources, and kept in memory
until the next start: they are empty until Observer has started FXServer once. FXServer prints
these warnings before the line that says a resource started, which is how each is given its
resource.

### Duplicate archetypes

An archetype is the definition of a prop, a vehicle, a weapon or a ped model, which the FiveM client
registers by the hash of its name. When a resource defines one that is already registered, the client
logs, once per archetype and session:

```text
Duplicate Archetype 'prop_gift_box' (F032591F), seen in 'gift_props2.ytyp' and 'gift_props.ytyp'
```

The line goes to the client's log, on the player's machine: the server never sees it, and neither
does Observer's console. `Extra` in place of a file stands for a weapon, vehicle or ped `.meta`; the
same file named twice means two copies inside it.

**What it reads.** The cfg and the manifests, to predict which resources start and in which order;
the `.ytyp` files the started resources stream, one per name, as the client loads them; and the
`.meta` files they load as `WEAPON_METADATA_FILE`, `VEHICLE_METADATA_FILE` or `PED_METADATA_FILE`.
It needs no GTA V install and decrypts nothing: a file encrypted by the asset escrow is listed as
unreadable, and archives loaded as `RPF_FILE` are not opened. The archetypes of the game itself and
of Rockstar's updates are not read, so a resource that defines one of them again is not seen.

**What it fixes.** The copies of one archetype form a group. By default, the tool fixes a group, by
taking out every copy but one, only when all of these hold:

- the copies are identical, so which one the game uses cannot matter;
- they all lie in one resource, so the kept copy starts and stops with those taken out;
- that resource is not protected by the asset escrow (a `.fxap` at its root): its author ships the
  fix, and the report names the files and entries to pass on;
- none defines an interior (an MLO), and `.ytyp` copies do not meet `.meta` ones;
- no other file can take the place of a `.ytyp` involved: no other `.ytyp` of the same name in the
  `stream/` of any resource, its own included, started or not, and no other resource requesting or
  listing its name (`DLC_ITYP_REQUEST`, a `.ymf` manifest or `_cache_y.dat`); for copies in two
  files, no manifest of their resource lists them;
- every file can be changed: a layout the tool knows how to change, not read-only, not reached
  through a link, not in an excluded resource;
- the fix leaves exactly one copy: nothing is taken out of a group it cannot fully fix.

The kept copy is the last one registered. Every group the tool leaves is reported with every reason,
so the report says which setting would change the answer, or what to pass on to a resource's author.
With the default settings no fix depends on the prediction: it only orders the report and picks which
of identical copies stays.

**How it writes.** A fix takes the extra entries out of a `.ytyp`'s archetype list, or the extra
`Item`s out of a `.meta`, and leaves the rest of the file as it was. The new file is written under a
temporary name beside the old one, then renamed over it, never written in place: FXServer hard-links
every stream file into its `cache/`, and a write in place would change the cached copy too. A file
changed since the scan is left alone. A change takes effect the next time FXServer starts the
resource.

Each write is recorded before it starts: whatever stops Observer midway, its next start tells from the
file's contents whether the write landed, and removes a temporary file left behind. A run leaves
64 MiB free on the server folder's volume and on the data folder's, and stops at the first file that
would take more.

**Backups, heal and undo.**

- Before it first changes a file, Observer keeps it as it was in `data/tools/backups/<sha256>`, with
  `<sha256>.json` naming the server folder, the file and the time, so that it can be copied back by
  hand even without the database. A backup is verified before every restore, and kept while a fix
  relies on it and for 30 days after the last one ends.
- **Heal** runs before every start Observer makes of FXServer, whatever the settings and the cause
  of the start, an automatic restart after a crash included, and before every fix. It puts back
  every entry whose kept copy no longer stands in for it: its file gone or no longer defining the
  archetype, another file now able to take its place, its resource excluded, or escrowed while
  escrowed resources are skipped. When unsure, it puts the entry back: a duplicate warning is
  harmless, a missing prop is not. A file someone else has changed since is left as it is, and no
  longer counted as fixed. A scan heals nothing: it says how many files hold a fix.
- **Undo** puts back what fixes took out, by rebuilding each file from its backup: what one run took
  out, one file's entries, or everything. A file changed since Observer wrote it is left alone.

**Settings**, per server, on the **Tools** page or with `observer tools config`:

- **At start**: **Off** (the default), the tool runs only when asked; **Report**, it scans before
  every start and writes to the console when the result has changed; **Fix**, it scans and applies
  the fixes before every start. Heal runs whatever this says.
- **Differences**: **Identical only** (the default) fixes identical copies only; **Keep the latest
  copy** fixes copies that differ too, keeping the last one registered. The client keeps every copy,
  and which one the game uses when they differ is not known for sure: "the last one" is a
  prediction. If the game uses another, **Keep the latest copy** changes the model, the textures or
  the draw distance players see.
- **Escrowed resources**: **Skip** (the default) only reports escrowed resources; **Allow** fixes
  their plain files too.
- **Excluded resources**: resources never changed, by name as FXServer knows them, case included.
  Put there those a pipeline or a file group keeps: otherwise each deploy brings their duplicates
  back, and the next fix changes the file again.

Excluding a resource puts its entries back at the next heal, and so does setting **Escrowed
resources** back to **Skip** for escrowed resources.

The **Tools** page is the owner's. **Last run** shows the latest run and what it found or changed.
**Groups** lists every group: its copies, how they differ (only in draw distances and bounds, or in
more), what the tool does and why. **Files changed** lists the files the fixes changed, with their
backups. **Scan now** makes a new report and writes nothing, even while FXServer runs. **Fix**
applies the plan on screen: if a fresh scan plans something else, it applies nothing (the heal it
runs first may have put entries back) and the page shows the new plan instead. Once an undo or a
heal has put entries back, the page says the report on screen is out of date: scan again before
fixing. **Undo** puts back the entries taken out of one file, or by one run, in the folder they were
taken out of; **Undo all** those of every file in the folder of the launch settings. A change made
in a folder that is gone, or is another folder now, is listed without **Undo**: its backup puts it
back by hand. **Fix**, **Undo**, **Undo all** and the settings ask for the owner's password again,
and the three buttons run only while FXServer is stopped. Writes and settings changes are in the
audit log, those of a run that Observer's stop cut short at its next start; report runs are not.

While FXServer runs, the plan on screen can be **staged for the next restart** instead. Before the
next start that is not a recovery from a crash, Observer scans the folder again: it writes the fix
if the scan plans exactly what was staged, and writes nothing if it plans anything else, saying so
in the console. Either way the staged fix is gone after that start, and so it is once any run has
changed files. Staging and dropping a staged fix ask for the password and are in the audit log.
With **At start** on **Fix** there is nothing to stage: every start fixes.

The tool's page counts the duplicates it leaves by reason, with a switch for the two the owner
decides: **Change escrowed resources** and **Fix them too, keeping the latest copy** are the
settings below, saved and followed by a new scan.

Before a start, FXServer waits for the tool. Past 60 seconds, the tool is told to stop between two
files, and FXServer starts once it has; a stop in the meantime cancels the start. FXServer never
starts while a tool writes: a start asked during a fix or an undo waits for it to end, even past 60
seconds. On an automatic restart after a crash, the tool only heals. Its console lines appear under
`tools`, a summary and at most 10 more, and the **Tools** page has the rest; a report, or a fix that
wrote nothing, says nothing when its result is that of the last report. Uploads, renames and
deletions over SFTP wait while a tool writes. `observer fxserver run` runs no tool, not even the
heal, and says so.

From the host:

```sh
observer tools run duplicate-archetypes [--fix] [--json] [--data DIR] [--cfg FILE | --all-resources]
                                        [--differences D] [--escrowed E]
observer tools undo duplicate-archetypes --run ID | --all [--data DIR]
observer tools config duplicate-archetypes [--at-start M] [--differences D] [--escrowed E]
                                           [--exclude NAME]... [--include NAME]...
```

- `run` reads the server folder and the cfg of the launch settings, or the folder `--data` names
  with the cfg `--cfg` names in it (`server.cfg` by default); `--all-resources` reads no cfg and
  takes every resource FXServer accepts as started, in name order, and still reads the cfg for the
  game it runs (without one, the server is taken to run GTA V). `--differences` and `--escrowed`
  change the saved settings for this run only, but `--fix` takes `--escrowed allow` only once it is
  saved with `config`: the next heal would put back what the fix took out of escrowed resources while
  the saved setting skips them. It prints the report, as JSON with `--json`.
- Without `--fix`, `run` writes nothing, the database included: it heals nothing, and its report is
  not in the **Tools** page's **Last run**. It needs no database either: with `--data`, it works
  before Observer's first start, with the default settings, and so it does with a database this
  build cannot read yet, before its first start after an upgrade, as it says.
- With `--fix`, `run` applies the plan and prints what became of each file, and the undo that puts
  it back, with the run's number and the `--data` it was given. The run is recorded and audited like
  a fix from the **Tools** page.
- `run` exits with 0 when no duplicate is left once it ends, and with 2 when some are: for a report,
  every group it finds, fixable or not, since it fixes none; with `--fix`, every group it did not
  fix. It exits with 1 when it cannot run, or when a fix stops before the end, such as on a full
  volume, once it has printed what it wrote. A mistyped command also exits with 2, and prints its
  usage.
- `undo --run ID` puts back what that run took out, in the folder it changed, as long as that still
  is the same folder; `undo --all` puts back everything in the folder of the launch settings.
  `--data DIR` undoes in that folder instead, for either.
- `config` prints the settings and changes those its options name: `--at-start` (`off`, `report` or
  `fix`), `--differences` (`identical` or `keep-latest`), `--escrowed` (`skip` or `allow`),
  `--exclude NAME` to add a resource to the excluded ones and `--include NAME` to take one off, both
  repeatable. A change takes effect at the next start.
- `undo` and `config` exit with 0, or 1 on an error.

`run` without `--fix` takes no lock, and `config` checks that no one changed the settings meanwhile:
both work while Observer runs. `--fix` and `undo` take Observer's lock, so stop Observer first, or
use the **Tools** page.

**Limits.**

- **Runtime starts.** Resources that scripts or the console start, stop or restart while the server
  runs are not seen, nor constraints such as `/assetpacks` that only FXServer decides: the report may
  list groups the clients never meet, or miss some. No fix depends on them, since the copies of a
  fixed group share one resource.
- **RedM** is not supported: when the cfg sets `gamename rdr3`, a scan or a fix is refused, with
  `--all-resources` too, and the next start puts back whatever an earlier fix took out. An undo
  still works.
- **File metadata.** A replaced file is a new file: on Linux it keeps its mode, not its ACLs or
  extended attributes; on Windows it takes the permissions its folder gives new files. A read-only
  file is never changed.
- **Folder order on Linux.** Windows lists folders in a set order, Linux in none: where a resource
  holds two stream files of the same name, which one FXServer sends may differ from the prediction.
  The report notes it, and such files are never changed.

### Heavy textures

On the **Heavy assets** page, the owner ticks the texture dictionaries (`.ytd`) to make lighter and
picks the longest side a texture keeps: 4096, 2048, 1024 or 512 pixels. **Plan** reads each file
FXServer named, where FXServer streams it from, and builds the file Observer would write: each
texture over the side is halved until it fits, from the smaller level it already holds when it has
one, in its own format, with its mips made again. The other textures keep their pixels. Nothing is
written yet, and FXServer may run.

The plan shows each file with its textures over the side and the memory it takes before and after,
as its header declares it: the measure FXServer warns with. A file is left as it is, with the
reason, when its textures already fit, when they are in a format Observer does not encode again
(anything but BC1 to BC5 and the plain 8-bit formats), when its resource is escrowed or reached
through a link, when it is laid out for GTAV Enhanced, or when the file Observer writes would not
take less memory. That last case is real: the library Observer writes with lays its pages out less
tightly than most tools, so a large dictionary that loses little can come out heavier. It is never
written.

**Write before the next start** stages the plan. Before FXServer next starts, unless it starts
again after a crash, the files it writes are planned again, without being built, since the work
before a start has a time limit: the plan is written if it is still the one staged, and dropped once
read either way, the console saying which. A start stopped before it tried the first file leaves the
plan staged for the next one. Each file goes through the journal the other tools write through, its
original kept under `data/tools/backups`, and shows under **Files changed** below the plan, where
**Undo** puts the original back with FXServer stopped. A file made lighter twice is rebuilt from its
original each time, so undoing the second pass gives back the first. Before each start, a file that
someone else replaced or removed since leaves that list, and its backup is kept 30 days more.

**Limits.**

- Only the texture dictionaries of FiveM for GTAV Legacy. On Enhanced, a plan is refused: the layout
  of its textures has not been measured. Models (`.ydr`, `.ydd`, `.yft`) and the textures embedded
  in them are not rewritten.
- A texture made smaller is taken from its own smaller level or resampled, then compressed again:
  players see it softer, as with any editor that drops a level.
- Never checked in game: a dictionary Observer wrote reads back with the textures and sides planned,
  through the same library, but no client has loaded one yet.

### Enhanced readiness

Before a server moves to [FiveM for GTAV Enhanced](#fivem-for-gtav-enhanced), its owner wants to
know what will break. The **Enhanced readiness** report reads the server folder and the cfg and
says, resource by resource, what will not pass as is on cfx-server, and what to do. It only reads:
nothing in the server folder changes, and FXServer may run. On a server that already runs Enhanced,
the page is called **Left to finish on Enhanced**.

Each finding has a severity:

- **Blocking**: it does not work on Enhanced as it is.
- **To convert**: it has to be converted or migrated, or has a replacement.
- **To check**: it may behave differently; look at it before switching.

Each finding also has its file and line, and where the rule comes from: a section of Cfx.re's
[What's Changed in FiveM for GTAV Enhanced](https://docs.fivem.net/docs/developers/legacy-vs-enhanced/),
or what a real cfx-server logged on 4 December 2026.

| Rule | Severity | Source |
|---|---|---|
| A `stream/` folder with no `stream_enhanced/` beside it: convert with Alchemist | To convert | Cfx.re |
| A `.fxap` at the resource's root: the asset escrow is not implemented on Enhanced yet | Blocking | Cfx.re |
| A `.net.dll` script, which Mono runs: Mono gives way to .NET 10 | Blocking | Cfx.re |
| A script calls `RegisterResourceBuildTaskFactory`: resources can no longer be builders | Blocking | Cfx.re |
| A dependency on `yarn` or `webpack`, which cfx-server does not ship; a `webpack_config` | Blocking; to check | Cfx.re, and cfx-server's `system_resources` |
| A server-side script calls a key-value native (`SetResourceKvp`…) | To check | Cfx.re |
| A script calls a `Mumble…` native | To check | Cfx.re |
| A script registers NUI callbacks, which strict mode keeps to the resource's own UI | To check | Cfx.re |
| A UI calls another resource's NUI callback, which strict mode refuses | Blocking | Cfx.re |
| A script calls `SetPlayerCullingRadius`, deprecated with no effect | To check | cfx-server's log |
| An audio `data_file` whose folder holds the Gen8 `.rel` file: cfx-server said it does not exist | Blocking for `AUDIO_GAMEDATA` and `AUDIO_DYNAMIXDATA`; to check for other types | cfx-server's log |
| The key-value database in `db/`: migrate it with `kvdb-migrator` | To convert | Cfx.re, and the `kvdb-migrator` README |
| OneSync other than `on`, in the launch settings or the cfg | Blocking; to check | Cfx.re |
| A second `endpoint_add_tcp` or `endpoint_add_udp` | To check | Cfx.re |
| `sv_netHttp2`, `onesync_automaticResend` (removed); `onesync_enableBeyond`, `sv_enhancedHostSupport` (no effect) | To check | Cfx.re |
| `sv_useAccurateSends`, `sv_protectServerEntities`, and `moo 31337`, each with a replacement | To convert | Cfx.re |
| `sv_requestParanoia`, `sv_endpointPrivacy`: « Command not found » | To check | cfx-server's log |
| `increase_pool_size` of one of the 16 pools cfx-server refused to grow | To check | cfx-server's log |
| `sv_enforceGameBuild` other than 1 | To check | Cfx.re |

**What it reads.** The cfg, the files it runs and Observer's launch settings; each resource's
manifest and folder (hidden folders and `node_modules` aside); the Lua and JavaScript scripts the
manifest names; and the pages and scripts its UI ships. A server of about 390 resources is read in
about a second and a half, on a few threads of their own. The latest report is kept until Observer
stops, for the card on the **Tools** page; **Read again** reads the folder afresh.

**Limits.**

- Scripts are read, never run: a native called through a variable or `Citizen.InvokeNative` is
  missed, and a name inside a string is taken for a call. Scripts of an escrowed resource are
  encrypted, so its only finding is the escrow itself.
- A NUI call is seen when the page writes the other resource's name out
  (`https://bank/pay`), not when it builds it.
- Pools neither refused nor raised by the cfx-server measured are not judged.
- What depends on what scripts do at run time is listed on the page, not checked: player ids reused
  as soon as a player leaves, the range of OneSync big mode's events, state bags, remote commands,
  pure mode.

## Debug

The **Debug** group of the panel counts what the server's resources do, inside the resources
themselves: the events they send and receive, the state bags they write, the HTTP requests they
send out and how long their Lua threads run. It answers which event floods the clients, which client
sends far more than the others, which key is written sixty times a second, which resource started
calling a host it never called, and which thread was running when the server's tick came late. It is off until the owner turns it on, on any of its pages or on the Settings page
(**Features**), and it counts from the next start of FXServer.

**What turning it on changes.** At each start of FXServer, Observer adds one line at the top and one
at the end of the build's `citizen/scripting/lua/scheduler.lua`, the file every server Lua runtime
runs first, and keeps the file as it was beside it, as `scheduler.lua.original`. The first line
loads `hook.lua` from the bridge's folder into the resource; the last hands it the scheduler's event
handlers. Nothing is added to the server's resources. Once Debug is off, Observer stops reading the
counts at once, and the next start takes the two lines out: the file is byte for byte what it was.
Until that start, the resources of the server that runs still count. A build whose scheduler
Observer does not recognise is left as it is: FXServer starts all the same, and the pages say why
nothing is counted. The lines only count in a server Observer started: the same build run by hand
counts nothing.

**What is counted.** Names, counts and sizes, sent once a second by each resource on the channel
the bridge already reports on: an event's name with how often it passed, its size and the time its
handlers took; a state bag key with how often it was written and whether the write goes out to
clients; a request's method and host; how long each thread ran between two waits, and for a run
longer than 8 ms, the file and line it waited at, as an error would show them. Never an event's
payload, a state bag's value, or the path, query, body or answer of a request. The counts stay in memory for fifteen minutes and go with the
server's run; only the hosts each resource called are stored, with the time of the first call.

- **Events**: the traffic with clients over the last 1, 5 or 15 minutes, and each event by name
  with its way (from clients, to one client, to everyone, between resources, from the engine), its
  rate, its size and what it weighs. An event opens on the time its handlers take and the clients
  that send it most, each a click away from their profile. **Refused** lists what clients sent to
  an event a resource handles without having opened it to the network: FXServer drops those, and
  the list says who tried.
- **State bags**: each key with the kind of bag it is written in, the resource that writes it, its
  rate, its size and the share of its writes that go out to clients, and the largest single writes.
- **HTTP requests**: each host with the method, the resource, the rate and the size sent. A host a
  resource calls for the first time is marked new until the owner says they know it, which the
  audit log records. For the first 24 hours Debug counts, every host is taken as known.
- **Threads**: the time each resource's Lua threads ran, the longest run and where it waited, and
  FXServer's hitches, the moments one of its threads came more than 150 ms late to its tick. Each
  hitch of the main thread is set beside the runs measured at that moment: one long enough to
  account for it, several, or many resources at once, which points at the host rather than a script.
  Runs are placed to about a second, so a run that went on during a hitch is not proof it caused
  it. `svNetwork` and `svSync` run no Lua, and a thread that never waits cannot be timed.
- **Profiler**: a capture of FXServer's own profiler, asked from the page for 20 to 600 ticks of
  the server (about 50 ms each, 200 by default). Observer types `profiler record <ticks>`, waits for
  FXServer to say the recording stopped, types `profiler view`, and reads the trace FXServer then
  serves on `/profileData.json`; nothing is written into the server's folder. The capture shows
  each tick's length, the time each resource ran by its ticks and by its events, each Lua thread,
  and the ten longest ticks with the resources that ran longest in them. It needs no start of
  FXServer, times resources in every language (threads in Lua only), and costs the server a few
  bytes each time a resource is entered or a Lua thread runs while it records. The last five captures stay in memory until Observer stops. At each
  start Observer sets its own `sv_profileDataToken`, so that the trace cannot be read by anyone
  who reaches the game port; a token set in the cfg is replaced.

The pages are read with **View diagnostics**, and a capture of the profiler is asked with **Send
console commands**, as it types commands into the console. Turning Debug on or off and saying a
host is known are the owner's.

**Limits.**

- **Server-side Lua only.** A resource counts where it runs Lua on the server. Maps, clothes and
  client-only resources have nothing to count there; resources written in JavaScript or C# are not
  counted yet, nor is anything that happens on the clients. Each page says how many started
  resources report, and names the others.
- **A cost.** Each resource does a little more work on every event it sends or receives, and each
  time one of its threads waits. Observer has not measured it on a busy server: turn Debug on to
  answer a question, then off again. A resource that waits more than 150,000 times in a second is
  not timed for the next ten.
- **Sizes are what the resources hand over,** before FXServer packs and sends them: they compare
  events with one another, they are not the server's bandwidth. What a state bag sends to clients
  is worked out from the share of its writes that are replicated.
- **Latent events** count with the events sent to clients.
- **Not on FiveM Enhanced yet.** Its builds have no Lua scheduler for Observer to hook: with Debug
  on, a FiveM Enhanced server starts as usual, its build is left alone, and the pages say that
  nothing counts. The profiler has not been tried on FiveM Enhanced.

## Crash knowledge

Statistics' Stability view, where the player drops are, groups players' crashes into signatures,
such as `hash:GTA5_b3095.exe+1A2B3C`. The crash knowledge says what a signature means: the staff
writes what causes it, what the player can do and what the server can do, and notes what they found
on a player's crash. Turn it on under Settings, Features (`crashKnowledge`); it starts off, since it
shows text the staff and other communities wrote.

- **An explanation matches one signature, or a pattern.** A pattern gives one or more parts of a
  signature, and each must match: its form, code name, module (without the game build), game build, a
  range of offsets in hex, the resource whose asset failed to load, or an error or exception code. The
  narrowest explanation comes first.
- **Where it shows.** Beside each signature on the Crash signatures card, with the share of the range's
  crashes the base explains, counted over every signature of the range and not only those the card
  lists, and beside each crash in the drop log. The Crash knowledge page lists
  every explanation, with a search and how much of the crashes over 24 hours to 90 days it explains.
- **Findings.** From a crash in the drop log, a writer notes what they found and may name the player;
  only who sees players sees the name. Forgetting the player deletes their findings.
- **Sharing.** Export downloads the server's explanations as a JSON file, without the findings. Import
  reads such a file, 1 MB and 1,000 entries at most, and shows what it would add; where an entry
  differs from one here, or matches the same signatures, both are shown and the server's stays unless
  the writer takes the file's. Entries that do not read are left out and counted.
- **Permissions.** **View player drops** reads the base. **Write the crash knowledge** writes, edits and
  deletes explanations and findings, and imports and exports files. Every change is in the audit log.

Everything an explanation says was typed by a person: the panel shows it as plain text, and opens a
link only when it is an `http` or `https` address. Observer ships no explanation of its own yet: one
it ships must cite where its cause comes from, a file of FiveM's sources, a Cfx.re page or a forum
thread.

The file is JSON, `"format": "observer.crash-knowledge"`, `"version": 1`:

```json
{
  "format": "observer.crash-knowledge",
  "version": 1,
  "exported": "2026-12-07T10:00:00Z",
  "entries": [
    {
      "key": "0123456789abcdef0123456789abcdef",
      "author": "ada",
      "written": "2026-12-07T10:00:00Z",
      "updated": null,
      "note": {
        "match": { "signature": null, "form": "hash", "label": null, "module": "GTA5.exe",
                   "gameBuild": 3095, "offsetFrom": "1A0000", "offsetTo": "1AFFFF",
                   "resource": null, "code": null },
        "title": "One line the staff would search for",
        "cause": "",
        "playerFix": "",
        "serverFix": "",
        "resource": null,
        "links": [],
        "confidence": "suspected"
      }
    }
  ]
}
```

`key` is 32 lowercase hex digits, the same on every server the entry travels to. `match` gives either
`signature` alone or one part at least. `title` is one line of 120 characters at most; `cause`,
`playerFix` and `serverFix` are plain text of 4,000 characters at most each, one at least not empty.
`links` holds 8 `http` or `https` addresses at most. `confidence` is `suspected`, `likely` or
`confirmed`. A newer `version` is refused, not guessed at.

## Several servers on one host

One Observer can run more than one game server, each with its own server folder, FXServer, launch
settings, schedule, builds choice, backup settings and records. It is the `servers` feature, which
starts off: off, Observer runs its first server alone, as before there could be others.

Once the owner turns it on, **Settings › Servers** adds a server by its name and an id. The id,
lowercase letters, digits and hyphens, 32 at most, names the server in the panel's addresses and in
the data folder, and never changes. A server added starts at once, without a restart of Observer: set
up its folder under Launch, then choose its build, as for the first. From two servers on, a picker at
the top of the rail chooses the server the panel shows; the API serves each server's routes under
`/api/servers/<id>/`. The same page renames the servers, puts them in order, and removes one whose
FXServer is stopped. The first server, `default`, cannot be removed. Only the owner manages the
servers, with the password again, and each change is in the audit log.

What each server keeps apart:

- **Its files.** The first server keeps the data folder itself; each other one has
  `data/servers/<id>/`, with its own statistics, file changes and log channels, its console logs, crash
  dumps, tools' backups and clothing projects. A removed server's folder is set aside under
  `data/servers/.removed/`, and its server folder is left as it is. The servers share the builds in
  `data/artifacts/`: a build another server runs, waits for or keeps as its healthy one is not deleted
  under it.
- **Its ports.** The setup and the Server page refuse a cfg that adds an endpoint another server's cfg
  adds.
- **Its players.** Each server has its own player profiles, its allowlist and its maintenance list. A
  ban holds on every server unless the ban dialog limits it to one: see [Bans](#bans).
- **Its permissions.** A role, and an account's own permissions, can hold on some servers only.
  Managing accounts, the audit log and file access are Observer's own and cannot be limited to a
  server.
- **Its history.** Each audit entry says which server it is about, and the Audit page filters by
  server. A server's log channels hold its own entries and Observer's, never another server's.
- **Its files over SFTP:** see [File access over SFTP](#file-access-over-sftp).

The `fxserver` and `tools` commands take `--server <id>` (see [Command line](#command-line)). The
status window and systemd's status line give a line per server, and an update brings back every server
that ran before it. Turning the feature off stops nothing under its players: the other servers keep
running until Observer starts again, and from then on the first one runs alone. What the others
recorded stays, and they start again once the feature is back on.

Several servers have run under Observer's test double of FXServer only: two real FXServers on one
host, sharing one build, have not been tried yet.

## Nodes and a hub

A hub shows the servers of other Observers, its nodes, in its own panel. Each node is a whole
Observer on its own host: it keeps its panel, its accounts and its audit log, and runs its servers
whether the hub is there or not. Both are features that start off, `hub` and `node`, and one
Observer can be both. Hub and node must run the same version of Observer: a node of another version
shows as outdated at the hub, and nothing goes through until one of them is updated.

**The hub** listens for its nodes on a port of its own, which `observer.toml` names:

```toml
[hub]
listen = "0.0.0.0:40131"
url = "wss://hub.example.com:40131"
```

Then the owner turns the hub feature on, and restarts Observer.

**Pairing.** In the hub's panel, under **Settings › Nodes**, the owner adds a node with an id and a
name, with the password again. The hub shows a pairing string once: the hub's address, a code good
for one use and 30 minutes, the hub's public key and the SHA-256 of its certificate. On the node,
with the node feature on, the owner pastes the string under **Settings › Node**, with the password
again, or runs `observer node pair` and pastes it on standard input; the string never goes on a
command line, where every user of the host can read it. The node draws an Ed25519 key of its own,
kept in `data/node/node-key`, outside the database and so outside its backups, and the hub keeps the
public half. Removing the node at the hub, or unpairing at the node, ends the pairing for good; a
new string, which the hub shows again for the same node, pairs again. The command line works while
Observer runs: a running node takes a pairing, or an unpairing, within half a minute. A node whose
database was restored without its key file has to pair again.

**The link.** The node opens the connection itself, to `/api/nodes/connect` on the hub's port: no
port opens on the game hosts. At every connection, each side sends a random nonce, and each signs
both nonces and the connection's id with its key: a wrong signature closes the connection and goes in
the hub's audit log, and a nonce seen before is refused. No password and no token cross. When the
link drops, the node tries again after 1 second, then 2, 4 and so on up to a minute, plus up to a
second drawn at random.

**What the hub's users do on a node.** Once a node has paired, the top of the hub's rail chooses a
node, then one of its servers, and every page of the panel shows that server. A request of the hub's
panel for a node's server goes to the node, which answers it through its own API, behind the route's
own permission check, with what the hub's account holds on that server and whether it entered its password
lately. The node's audit log names the account `hub:<name>`, and the node copies its audit log to
the hub, which keeps it. Only the routes of a server go through: the node's accounts, roles,
features and settings stay in its own panel. The live topics of a node's servers follow the same
way. A request body stops at 1 MiB, the clothing uploads at 64 MiB.

**What lives at the hub.** The people who come through the hub have accounts and roles at the hub,
signed in as anywhere else, with Discord if the hub uses it. Where their permissions hold is the
same choice as for this Observer's own servers, with each node's servers in the list: a role or an
account can hold on `paris/default` alone, on every server of a node, `paris/*`, servers the node
adds later included, or everywhere. The hub works out what an account holds on the server a request
names and tells the node that much, and the node checks it again route by route. An account limited
to some servers sees only the nodes and servers where it holds something; the owner, and whoever
manages the accounts, see them all. A node's own accounts stay for its own panel. Nobody who comes
through the hub holds a role of the node, so a log channel the node gives to some of its roles stays
closed to them; the hub's owner reads it as long as the hub may run code on the node's host. On the
Logs page they see the searches the node's accounts share, and save none. Removing a node takes its
servers out of every list, which never widens a role or an account to every server.

- **Every node's audit log**, as each node copies it, reads at the hub under Audit, Nodes
  (`GET /api/audit/nodes`, with `AUDIT_VIEW`), by node, server, action, outcome, user and time. A node
  away sends what it missed when it comes back.
- **Bans.** A ban the hub holds on every server holds on every node too: each node takes the hub's
  bans as it connects, and again within seconds of any change, and drops the players already in that
  a new one refuses. A ban the hub lifts is lifted on its nodes; a node that was away takes all of it
  as it comes back. A node's staff cannot lift or change a ban from the hub, which says so
  (`ban_from_hub`): that is done at the hub. A ban the hub limits to one of its own servers stays
  there, and a ban made on a node, through the hub or not, stays the node's, on the servers it names.
- **Updates.** Once the hub runs a newer version, its owner can ask an outdated node to run it, with
  **Ask to update…** on its row under **Settings › Nodes** and the password again
  (`POST /api/nodes/{node}/update`); the row then says when it was asked and whether the node heard
  it. The node hears it as it next tries to connect,
  and installs that release as its own Updates page would, now, if its owner lets the hub run code on
  the host and the release is the latest GitHub has; otherwise its audit log says why it did not
  (`node_update_refused`). The request holds until the node connects with the hub's version. A node
  that installs new releases by itself does so at its own next scheduled restart, and the hub's
  request makes an install that waits for it go now. Hub and nodes that install by themselves each
  do so at their own scheduled restart, and the link between them waits until they run the same
  version again: give them the same restart times.

**What a node keeps from its hub.** By default the hub's owner may do on a node all that the node's
owner may. The node's owner can keep from the hub what runs code on the host, every route only the
owner may use: the launch settings, the host's folders, the server tools, the crash dumps, and the
updates the hub asks for. The hub's
owner then gets `node_capped`, and the refusal is audited. The node can also answer its own panel on
loopback only, so that from elsewhere the hub is the way in, and the host's own browser the way in
when the hub is gone. Both are under **Settings › Node** (`PUT /api/settings/node`), with the
password again.

**A hub that falls into the wrong hands commands its nodes**, within what each node allows: that is
the design. With host code allowed, that is everything the node's owner can do from the panel:
change how FXServer starts and with which build, read and write the host's folders the server uses,
run the server tools, and have the node install the latest Observer release. With host code kept
back, it is what the hub's accounts may do on each server: the console, players, bans and the rest
of a server's pages, never a route only an owner may use. Either way it bans on every node, since
the hub's bans hold there, and it cannot install anything but a release signed with Observer's
release key. Keep host code from the hub on any node whose owner is not the hub's, and give the
hub's accounts only what they need. A node never gives its hub a password, a session, a backup's
credentials, a setup link or a private key: its API does not give them to its own panel either. A
node that falls into the wrong hands reaches no further than its own answers: the hub serves them as
JSON, text, images or downloads, never as a page or a script, keeps only the servers whose ids can go
in a path, and passes on only the live messages of the topics it asked for.

**When a node is unreachable,** the hub shows it offline since it was last seen, under Settings ›
Nodes with its servers' last known states and above every page of its servers, and refuses every
action on it. The node goes on alone: supervision, the schedule, backups and bans run as before, and
its audit log reaches the hub once it is back.

**TLS on the hub's port.** Observer serves no TLS on its panel; the hub's port is the one exception.
The first time, the hub draws a certificate of its own, kept in `data/hub/` beside its key, and the
pairing string carries the certificate's SHA-256: each node pins it, whatever its names and dates.
The Ed25519 handshake still proves which hub answers. To put the hub's port behind your own TLS proxy
instead, listen on loopback with `tls = "none"` and give the proxy's `wss://` address as `url`; a node
then checks the proxy's certificate against the system's authorities. Plain `ws://` is refused
anywhere but loopback, on both sides.

## Turning features off

File access over SFTP (`sftp`), file changes (`changes`), the server tools (`tools`), the diagnostics
(`diagnostics`), the statistics (`metrics`), the players (`players`), the player drops (`drops`), the
update checks (`updates`), Debug (`debug`), the entities (`entities`), the log channels (`logs`), the
clothing projects (`clothing`), the [player views](#player-views) (`views`), the
[death recordings](#death-recordings) (`recordings`), the database restores (`restore`), the crash
knowledge (`crashKnowledge`), [several servers](#several-servers-on-one-host) (`servers`), the
[hub and the node](#nodes-and-a-hub) (`hub`, `node`) can each be turned off; Debug, the player views,
the death recordings, the restores, the crash knowledge, several servers, the hub and the node start
off.
A feature that is off runs none of its code: Observer does not open its port, start
its tasks or open its database, and its API routes answer `feature_disabled`. What it recorded stays
on disk, and its retention waits until it runs again. Supervision, the console, accounts, the audit
log, the restart schedule and FXServer's builds are always on.

`GET /api/features` (**View settings**) says for each feature whether it runs, what holds it off, and
what it opens: its port, its tasks, its files, its routes. Only the owner turns one on or off, with
`PUT /api/features/{feature}` and the password again; each change is in the audit log.

- **Off applies at once.** By the time the API answers, the port is closed, the SFTP sessions have
  ended and the feature's tasks have stopped. Turning the players or the statistics off turns the drops
  off too: they are drawn from the players' sessions and from the runs the statistics record. Several
  servers is the exception: the servers past the first keep running until Observer starts again,
  rather than stop under their players.
- **On applies at the next start of Observer,** which restarts FXServer, with these exceptions: the
  server tools, Debug, the player views and the death recordings apply from the next start of
  FXServer, SFTP opens its port
  at once, the restores are offered at once, the crash knowledge, which runs no task, answers at
  once, and with several servers on, each server starts as it is added.
- **What a feature left behind is still finished.** With SFTP off, the failed logins it counted still
  reach the audit log, and the uploads a crash cut short still leave the server folder at Observer's
  start. While a fix of the server tools is applied, the work before each start still puts back what it
  took out once the copy it kept is gone, even with the tools off: undo the fixes first to turn the
  tools off entirely. An update that restarted Observer is settled at its start, kept or undone, even
  with updates turned off since.

The host can keep features off whatever the panel says, the owner's account included, in
`observer.toml`; `"off"` is the only value:

```toml
[features]
sftp = "off"
diagnostics = "off"
```

## Database backups

Observer can back up the game server's database, the one oxmysql or mysql-async read through
`mysql_connection_string`, and send each backup to one or more destinations. Observer's own
`observer.sqlite3` has its own backups, in the data folder's `backups/`.

- **The dump** is made by the database's own tool: `mariadb-dump` for MariaDB, `mysqldump` for MySQL,
  with `--single-transaction`, so tables in InnoDB are as they were at one instant without locking
  them. Install the client tools on the host (`apt install mariadb-client`, or the client of the
  MariaDB or MySQL installer on Windows). Observer finds them on the `PATH` or in the usual install
  folders, or in the folder the settings name. The password goes to the tool in a temporary option file
  of Observer's data folder, never on its command line.
- **The connection** is the cfg's `mysql_connection_string`, read again at each backup, or one typed
  in the settings, for an account that only reads: it needs `SELECT`, `SHOW VIEW`, `TRIGGER`, `EVENT`,
  `LOCK TABLES` and the routines (`SHOW_ROUTINE` on MySQL 8, `SELECT` on `mysql.proc` on MariaDB).
- **The file** is gzipped, `<database>-<UTC time>-<run>.sql.gz`. A dump is kept only when the tool
  succeeded, the file starts like a dump and ends with its last line, and the file read back is the one
  written. Tables whose engine has no transactions (MyISAM, Aria, MEMORY) are named in the run: they
  are copied as the dump reaches them.
- **When**: before the schedule's restarts and the single restarts someone planned (the default), or
  before every restart; at fixed times, in the restart schedule's zone; and on request. The backup
  before a restart is dumped once FXServer has stopped, when resources have saved what they held
  and released the stop if they hold it,
  and FXServer waits for it one minute at most by default (up to ten): past that it starts anyway,
  the dump goes on, and the run says so. Copies go out while FXServer runs. A crash restart never waits
  for a backup.
- **Destinations**: a folder of the host or a share mounted on it, never inside the server folder; an
  SFTP server, logging in with a key Observer makes for it (its public half goes in the remote
  account's `authorized_keys`) or a password, to a host whose key you accept after a test; an
  S3-compatible store (AWS, Cloudflare R2, Backblaze B2, MinIO, Garage...), over HTTPS. Each keeps the
  last copies or those of the last days, as you set it, and never loses its newest: older copies go
  only after a new one arrived. Observer deletes only the files it wrote.
- **When one fails**, or misses one of its destinations, **Needs attention** on the Overview says which
  and why, to the accounts that see the backups, until the next one reaches them all, for a week at
  most. It also says when the daily copy of Observer's own database is over two hours late, and, to
  everyone who sees the Overview, when the disk of Observer's data folder is nearly full: under a tenth
  left, or under 20 GB on a large disk. No other disk is looked at, and none with the statistics
  turned off.
- **Restoring** from the panel is off until the owner turns **Database restores** on, in Settings,
  under Features. Then each backup with a stored copy gets **Restore** in the history. A restore writes
  over the database the settings name now, the one the next backup would dump:
  - it starts only while FXServer is stopped, once the database's name is typed in, with the password
    asked again;
  - it first backs the database up as it is, to the destinations, like any backup: that backup is in
    the history, by whoever restored, and restoring it undoes the restore. If it reaches no
    destination, nothing is restored;
  - it reads the copy into Observer's data folder and checks it is the file Observer wrote, by its size
    and SHA-256, so that a copy changed at its destination never reaches the database;
  - it sends the SQL to the database's own client, `mariadb` or `mysql` next to the dump tool, with
    the password in a temporary option file, as for a dump. The client stops at the first statement
    the database refuses, and the page shows what it said.

  Every table the backup holds goes back to how it was; tables made since stay as they are. One restore
  at a time, and no backup meanwhile. A start of FXServer asked for meanwhile waits for the restore to
  end. The page shows the phase and how far it got; cancelling once the SQL goes in, or a failure then,
  leaves the database partly restored, and the page says so. Observer's stop cancels a restore, and
  the next start of Observer says one was cut short. Each restore is in the audit log, as it starts and
  as it ends.
- **By hand**, download a copy from the panel, then `gunzip -c <file>.sql.gz | mariadb -u <user> -p
  <database>`, into an empty database or one you mean to overwrite. Stop FXServer first.

Seeing the backups, starting one, downloading one and restoring one are four permissions; downloading
and restoring take the password again. The settings and the destinations are the owner's, with the
password asked again. Passwords and keys are kept in
`observer.sqlite3`, apart, and never shown again.

## Integrations

[`resource/CONTRACT.md`](resource/CONTRACT.md) is the integration contract: the server events Observer
raises before a restart or a stop (`observer:restartScheduled`, `observer:shuttingDown`, ...), what they
carry, in which order, and what your resources can rely on. The bridge that raises them, a server-side
resource, is written into the build before every start of FXServer under a name drawn for that start,
which the `observer_bridge` server convar gives: do not ensure it yourself. Scripts that target a
fixed name, as they do txAdmin's `monitor`, find nothing. [`resource/observer_example`](resource/observer_example)
listens to each event and marks where a team plugs in its notifications and its saves.

The panel's **Documentation** page shows that contract as the build that runs ships it: each event with
when it comes, its fields and a handler to copy, each export where the contract shows it called, and the
files of the example resource. Every section has a link of its own, and the panel's search (Ctrl K) finds
an event, an export or one of txAdmin's events by its name. Any account reads it. To the accounts that
see the dashboard, it also says what this server does now: the contract's version, the name the bridge
took for this start, and whether txAdmin's events are raised, now and from the next start.

A resource that saves when the server stops can hold the stop until it has saved, through the
bridge's `holdShutdown` and `releaseShutdown` exports: see
[Stops that wait for your resources](#stops-that-wait-for-your-resources).

Your resources can also give each connected player a label, a roleplay character's name or an ID of
your own, through the bridge's `setPlayerLabel` export. The panel shows it beside the player's FiveM
name, marked as your resources' word, keeps each label on the player's profile as long as their names,
and finds players by them. Who a player is stays their licence: a label never links or renames anyone.

Your resources can write to the panel's log channels through the bridge's `log` export, in place of
the channels of a Discord server fed by webhooks: see [Logs](#logs).

Your resources can read what Observer knows of the server at any time, through the bridge's
`getServerState`, `getNextRestart`, `getMaintenance` and `getAllowlist` exports: whether the server is
online, when it restarts next and why, whether maintenance mode and the allowlist are on. Observer tells
the bridge once the server is online and at each change, and the bridge raises `observer:stateChanged`
([contract 11](resource/CONTRACT.md#server-state)).

Resources written for txAdmin keep working with **Send txAdmin's events too**, in the launch settings
and the setup's last step: from the next start of FXServer, the bridge also raises txAdmin's events,
such as `txAdmin:events:scheduledRestart`, `txAdmin:events:serverShuttingDown` and
`txAdmin:events:announcement`, right after Observer's own. The contract maps each one. txAdmin showed
its announcements and direct messages to players itself; Observer does not, so a server that counted on
txAdmin for that needs a resource that shows them.

## Bans

The staff bans a player from the menu beside their name, in the players column, on the Players page and
in the Logs, from the Live map or from their profile, or bans identifiers typed by hand on the Bans page,
with a reason and a length: an hour, a day, a week, a month, any number of minutes, or for good. A ban
holds the player's licence and every other identifier and hardware token their profile links to, so a
second account that shares their tokens is refused too. The Bans page lists active, ended and lifted
bans, and finds them by any part of a name, a former one included, by licence, reason or ban ID; finding
them by another identifier takes **View player identifiers**. Lifting a ban takes a permission of its own
and keeps the ban in the list, with who lifted it and why. Every ban, every edit and every lift is in the
audit log.

The settings' Bans and kicks category keeps **ban templates**: the reasons you ban for most, each with
its usual length, in the order you put them. The ban dialog offers them, and picking one fills in the
reason and the length, which the staff can still change before banning. The list is saved with the
refusal message, by who may change settings.

A player who leaves before they are banned is still at hand. The foot of the players column lists who
left in the last 30 minutes, the latest first, with how they left (they quit, crashed, timed out or were
kicked, and with which reason), until they come back, and who of them is banned. Players that a stop or a
crash of FXServer dropped did not leave, and are not listed there.

An active ban can be edited: its reason, its end, or both. A new length counts from the edit, as a new
ban's counts from the ban, and a ban can be made permanent. Editing takes a permission of its own,
**Edit bans**: a ban made to end sooner lets its player back in sooner, which banning does not allow.
The ban keeps who made it and when. Each edit is kept with it, with who made it, when, and the reason or
the end it replaced: the Bans page and the player's profile show them under the ban's reason. From then
on a connecting player is checked against the new end and reads the new reason.

The bridge holds each connecting player on `playerConnecting` while Observer checks them, which takes
milliseconds. A banned player is refused with the **refusal message** of the settings' Bans and kicks
category: it can name the reason, when the ban ends and the ban ID to quote in an appeal. The end is
written in English or in French, as that category says: `22 December 2026 at 18:00 (Europe/Paris)`, or
`never`; `22 décembre 2026 à 18:00 (Europe/Paris)`, or `jamais (ban définitif)`. If Observer
has not answered within 5 seconds, the player gets in, and Observer drops them once they joined if a
ban holds them. A player banned while playing is dropped at once. By default one hardware token in
common is enough to refuse a player; the settings can ask for more, or for none. Addresses are never
matched: players behind one address would be refused together.

With more than one server, each server keeps its players apart: a licence has a profile on every
server it came to, and forgetting a player forgets them on that server only. A ban holds on every
server by default; the ban dialog can limit it to the server it is made on. A server's Bans page lists
the bans of every server and its own, each saying where it holds, and its profiles show the bans that
hold their licence wherever they were made. Lifting or editing a ban of every server changes it on all
of them, and a new one drops its player from every server they play on. The allowlist's approved
players and the maintenance list belong to one server: a test server's list opens no other.

Identifiers typed by hand that hold the licence of a player the server knows make that player's ban:
it shows their name and a link to their profile, and their profile shows it. A server shows its own
profile of the licence a ban holds, wherever the ban was made.

Bans come over from txAdmin with its players. The import of txAdmin's players database, in the
settings' Data category, writes its bans after its players unless you untick **Import txAdmin's bans
too**, on every server or on the one it is made on. Ended and lifted bans come in as well, for each
player's history. Each keeps the ID txAdmin gave it, which a banned player quotes in an appeal, and
names the txAdmin account that made it. Importing the file again leaves the bans it brought as they
are. Warnings stay out. The players connected where the bans hold are checked against them at once.

Your resources hear of both through `observer:playerRefused` and `observer:playerBanned`, in the
contract. With **Send txAdmin's events too**, each ban made while the server runs also raises
`txAdmin:events:playerBanned`, whether or not the player is connected, and each ban lifted raises
`txAdmin:events:actionRevoked`.

## Kicks, announcements and messages

The staff kicks a connected player, with a reason, from the menu beside their name in the players column,
on the Players page and in the Logs, from their profile or from the Live map. The server drops them with
the **kick message** of the settings' Bans and kicks category, which can name the reason and who kicked.
A kick keeps no one out: the player can connect again at once. **Kick everyone**, in the menu beside
Restart and Stop, drops every connected player with the same message. It empties the server as a restart
does, so it takes **Start and stop the server** rather than **Kick players**.

**Send an announcement**, in the same menu, writes to the whole server, and **Message**, where a
player is kicked from, to one connected player. Observer shows players nothing of either: the bridge
raises `observer:announcement` or `observer:directMessage` with the text, and your resources show it,
in the chat or the way your server speaks to its players. Until a resource handles the event, nobody
reads the text: [`resource/observer_example`](resource/observer_example) marks where to plug in.
Sending announcements and messaging players are two permissions.

Your resources hear of a kick through `observer:playerKicked`, raised while the player is still
connected. Every kick, announcement and message is in the audit log, with its text.

## Allowlist

With **Approved players only** on, in the settings' Allowlist category, the server lets in only the
players the staff approved. It goes by the licence alone, and bans come first: an approved player who
is banned stays out.

A player who is not approved is refused with the allowlist's **refusal message**, which you write: it
names the ID of their request, such as `7KQ-2XP`, for them to give your staff. The request shows on the
Allowlist page with the player's name, their licence and how often they tried. The staff approves it,
and the player gets in from their next connection, or denies it. A player who tries again keeps their
request and its ID; a denied one who comes back makes a new request, under a new ID. **Approve a
licence** lets a player in ahead of their first visit, with a note that says who it is. Taking an
approval back keeps the player out again.

Reading the page takes **View players**; answering requests, approving a licence and taking an approval
back take **Manage the allowlist**. The switch and the message are settings, changed with the password
asked again, like the bans' message. Every answer, approval and change is in the audit log.

What it does not do: a player who shows no licence, as on a server with `sv_lan`, cannot be approved,
and makes no request. Turning the allowlist on, or taking an approval back, drops no one: the players
connected stay until they leave. If Observer has not answered a connection within 5 seconds, the
player gets in. Observer keeps the 2,000 requests tried last. Your resources hear of each refusal
through `observer:playerRefused`, with `cause = 'allowlist'`, in the contract.

## Maintenance mode

**Maintenance**, beside Restart and Stop above every page, closes the server to players while you
work on it. The panel shows first what a refused player will read and how many players still get in,
then asks. From then on the server refuses every connection with your **maintenance message**, and a
banner on every page says since when and by whom, with **End maintenance** to open the server again.
It holds through restarts of FXServer and of Observer.

The settings' Maintenance mode category holds the message and **Who still gets in**: the players
maintenance lets through, by licence. Type a name to pick a player Observer knows, or paste a licence,
with a note that says who it is. A panel account has no licence, so list the player each member of
your staff plays as. A player on the list gets in whether the allowlist has them or not; a ban still
refuses them.

**Name in the server list**, in the same category, is the name the server takes in FiveM's server
list while maintenance is on; leave it empty and the server keeps its own. Observer's bridge sets
`sv_hostname` to it, and `sv_projectName` when your cfg gives one, then gives both back when
maintenance ends. FXServer sends its name to the list with each heartbeat, every three minutes or
15 seconds after a player connects or leaves; when the list shows it is up to Cfx.re. A restart of
FXServer during maintenance reads the names of your cfg again, and the bridge sets the maintenance
name once the server is online.

Turning maintenance on or off takes **Start and stop the server**. The message, the list and the
name are settings, changed with the password asked again. Each switch and each change is in the audit
log.
Your resources hear `observer:maintenance` at each switch, and once more at each start of FXServer
while it is on; each refusal raises `observer:playerRefused` with `cause = 'maintenance'`.

What it does not do: turning maintenance on drops no one, the players connected stay until they
leave. If Observer has not answered a connection within 5 seconds, the player gets in. A player who
shows no licence cannot be on the list.

## Live map

The Live map page shows where the connected players stand, as the server sees them, so that the staff
can follow the server without joining it. Each player is a mark coloured by play time: new under 10
hours, regular, veteran from 100 hours, not confirmed yet before their identity is; the marks differ in
shape too, and the settings' Live map category moves the thresholds. A click on a player gives their
play time, session, ping and position, a link to their profile and, each with its permission, a
message, a kick and a ban. Seeing the map takes **See the live map**.

**On the map** lists the players placed, by name, with their ping: a click centres the map on one, and
the search narrows the list by name or ID. **Follow**, on the selected player, keeps the map on them at
each new position. **Trails, 5 min** draws where each player went over the last five minutes: the
places this page received since it was opened, kept in the browser and gone with the page. Observer
stores no position, so a trail starts when the page opens.

Under the players, the page draws Rockstar's own map of GTA V, as the game draws it (**Atlas**), seen
from the sky (**Satellite**) or as a road map (**Roads**): the settings' Live map category chooses
the one a browser opens on, and each viewer switches between the three on the map itself, a choice
their browser remembers. The switch shows only while the owner's choice is one of Rockstar's maps.
Observer ships no map and keeps none, GTA V's belongs to Rockstar Games: each browser that opens the
page loads the map's tiles from Rockstar's servers (`s.rsg.sc`), which then see that browser's address,
and nothing else of it: no referrer, no cookie of Observer's. It is the one thing the panel loads from
elsewhere than Observer; the two other choices load nothing from outside.

**My image** is for another map, a custom island or RedM's for one: the owner gives the path of an image
on the host they have the right to use, PNG, JPEG or WebP, up to 16,384 pixels a side and 64 MB.
Observer keeps a copy in its data folder (`map/`) and serves it only to accounts that see the map.
Once, in the background, it cuts the image into tiles of 256 pixels at every zoom down to the image's
own pixels, kept beside it: the map, and the settings where the owner places it, then load only the
tiles they show, whatever the image's size. A PNG without interlacing is read a few rows at a time, so
any size is cut in a few tens of megabytes; a JPEG, a WebP or an interlaced PNG is decoded whole, so
one too large to fit 256 MB that way is not cut, and the map loads it whole, as the settings say. One
image is cut at a time, whichever server it is for. To place it in the game, stand at two spots you
know on the image, far apart, pick yourself in the list and click where you stand, or type the game
coordinates of the image's four edges. **Grid** draws a grid of game coordinates, which also stands in
for an image not placed yet and for tiles Rockstar's servers did not send.

The map moves from the keyboard too: once it has the focus, the arrow keys move it, by a larger step
with Shift, `+` and `-` zoom in and out at its centre, and `0` or Home shows the whole map. Keys typed
in a field, and those held with Ctrl, Alt or ⌘, stay theirs.

Positions come from the bridge, which reads them from OneSync: without OneSync there are none. The
server sends them every 1, 2 or 5 seconds, only while someone has the page open, and stops within 30
seconds after the last one leaves. Observer keeps them in memory only: nothing of them is written.

## Entities

The Entities page lists what the game holds on the server: its vehicles, its peds and its objects, as
OneSync knows them. Each has its type, its model, the resource that created it, the player whose game
simulates it, its routing bucket and its position. The players' own peds are counted and never listed.
The list is filtered by type, vehicle class, creating resource, owner and bucket, searched by net ID,
model, resource or owner's name, sorted by any column, and read a hundred at a time. Seeing it takes
**See the entities**.

A model shows as its hash, which is all the server knows of it: Observer ships no table of GTA V's
names. The creating resource is the one the server knew when the entity was first seen: none for the
game's own traffic, and for what a client's script created. Who owns an entity, and whether a player
sits in a vehicle, is told only to accounts that also hold **See the live map**: both say where a
player is.

On the [live map](#live-map), **Entities** draws them under the players, a shape for each type. Past
5,000 in the part of the map in view, the map counts them by square instead, and zooming in shows each
one again. A click on an entity gives what the list says of it.

**Delete entities** is a permission of its own. A deletion takes up to 100 entities, asks for a word
typed from 20, and never takes a player's own ped, a vehicle a player sits in or a train. The server
checks each entity again before it deletes it, so one that changed since the list was read stays, and
the panel says what became of each. Nothing is deleted from a list more than three sweeps old, nor from
one read before the server or its bridge restarted. Every deletion is in the audit log, with what was
deleted and by whom.

The entities come from the bridge, which reads them from OneSync: without OneSync there are none, and
only GTA V servers are read. The server lists them every 15 seconds, or as often as the settings'
Entities category says, only while someone has the page or the map's layer open, and stops within 30
seconds after the last one leaves. A sweep works a millisecond at a time and gives the server its frame
back in between, and stops at 50 ms of work, its list then partial. When a sweep costs more than half
of that, the server spaces the next ones out by itself, up to once a minute, and comes back to its
cadence once they are cheap again. Observer keeps the list in memory only: nothing of it is written.

## Player views

**Watch** shows what a connected player sees in their game, live, in a window of the panel. It is on
their profile, in the players column, in the menu a player has on the Players page and in the Logs, and
on the [live map](#live-map) once they are selected. The window says where the view stands, its picture
size, frame rate and data rate, who else of the staff watches, and goes full screen. Watching takes
**Watch a player's view**, a permission of its own.

The views go through a [LiveKit](https://livekit.io) server of your own, which Observer needs and does
not run. The owner sets it up under **Settings › LiveKit**, with the password again: its address, such
as `wss://live.example.com`, an API key and its secret. Observer checks the key with the server as it
saves them, and the change is in the audit log. The secret stays in `observer.sqlite3`: the games and
the panels only ever get a token for one view, which lets them join for 10 minutes. Until a server is
set up, **Watch** is not offered, and a view asked through the API answers `livekit_not_configured`.

While the feature is on, Observer writes a second resource into FXServer's build at each start, beside
the bridge, under a name drawn for that start. It has a client script and a page, which every player
loads and which does nothing until a view is asked. A watched player's page reads the game's picture,
the way FiveM lets a page read it in GTA V, and publishes it to a room of the LiveKit server in VP8,
960 × 540 at 20 frames a second and about a megabit a second. The panels that watch join the room and
play it. Every 2 seconds, the page tells the resource over FXServer's HTTP port that the view still
runs, and Observer reads that through loopback. The picture itself goes through neither FXServer nor
Observer.

- **The LiveKit server** must be reached by the players' games and by the staff's browsers: behind a name
  with a certificate, with its signal and media ports open, as LiveKit's self-hosting guide shows. A
  `ws://` address works only on that host or your network, and a panel served over HTTPS refuses it. A
  view takes about a megabit a second in from the player, and as much out to each member of the staff who
  watches it. The panel's Content Security Policy lets it reach that address, and no other host: a page
  of the panel left open while the address is set or changed must be loaded again before it can watch,
  and says so.
- **One room for each view,** named `observer-` and 24 hexadecimal digits. The player's game joins it as
  `player-<id>` and may only publish; each member of the staff joins as `staff-<n>`, hidden, and may only
  watch. Observer closes the room when the view ends, and puts out a member of the staff who stops
  watching or loses the permission. Their token stays good for up to 10 minutes all the same, and could
  let them back in while someone else still watches that player: `token_revocation`, off by default in
  LiveKit's configuration, has it refused.
- **The player is not told.** Nothing shows on their screen, and no sound is sent. Their game encodes
  the view, which can cost them a few frames a second. Filming what a player sees is processing their
  personal data: say so in your server's rules.
- **Every view is in the audit log,** twice: who began watching whom, and when they stopped, with how
  long they watched and why it ended. The audit log's entries reach the `observer.staff` log channel.
- **Limits.** Three players watched at once, ten members of the staff watching one player, and 30
  minutes for a view, after which the staff watch again for a new one. A view lasts as long as
  someone watches it, and ten seconds more, so that a reload finds it running.
- **It ends** when the player leaves, when FXServer stops or restarts, when the owner turns the feature
  off, and when the watcher's account loses the permission. When the LiveKit server changes, a view under
  way goes on through the old one until someone watches that player again: it then ends for those who
  watched it, and another starts through the new one. Observer asks FXServer for the views four times a
  second; without an ask for 15 seconds, the resource stops every view.
- **What it needs.** GTA V on FiveM: RedM's servers get no resource, as FiveM lets a page read the game's
  picture in GTA V only. A LiveKit server, set up as above. In the panel, a browser with WebRTC: a
  recent Chrome, Edge, Firefox or Safari. The feature applies from the next start of FXServer.

Measured with one real player, on GTA V and a fast computer, through a LiveKit server on the same
network: 960 × 540 at 20 frames a second and 0.9 megabit a second, for four minutes without a break.
Not measured yet: a LiveKit server outside the network behind `wss://`, the game's frame rate while it
publishes, a slower computer, several views at once, and FiveM for GTAV Enhanced, which is not known
to give a page the game's picture.

## Death recordings

The staff mark the players they want to keep an eye on. While a marked player plays, their game keeps the
last minutes of its view, through the player views' resource: 640 × 360 at 15 frames a second and about
half a megabit a second, kept in the game's memory only. When a marked player dies, or kills another
player, the resource asks the games of the two for what they kept, which they post to FXServer's HTTP
port in parts of a megabyte, and Observer stores it as a recording: the victim's view, the killer's, or
both. The panel plays the two views side by side, on one clock, and keeps a recording from the retention
or deletes it. Playing one takes WebCodecs, which browsers give only to a panel reached over HTTPS, or
opened on the machine Observer runs on.

- **Two permissions.** **Watch the death recordings** lists and plays them and shows who is marked;
  **Manage the death recordings** marks and unmarks players, keeps a recording and deletes one. A
  player is marked by their licence, on one server, and stays marked from one connection to the next.
- **Every action is in the audit log:** each recording made, each part played, each mark set or taken
  off, each recording kept, released or deleted, by hand or by the retention.
- **Settings** (Settings, **View settings** to read, **Change settings** and the password again to
  change): the minutes a game keeps, 1 to 5 (2 by default), how many recordings the server keeps, 10 to
  1,000 (100 by default), and whether the killer's view goes into a recording (yes by default).
- **Retention.** As each recording is made, the oldest ones past the number kept go, their files
  with them, but for those the staff kept: a kept recording never goes by itself.
- **Where they are.** `data/recordings/<id>/victim.pov` and `killer.pov` (`data/servers/<id>/recordings/`
  for another server), each the records the game sent, in a format of Observer's own; their list is in
  `observer.sqlite3`. A recording whose parts stop coming is kept with what came after a minute.
- **The player is not told,** as with a live view. It needs the player views on: the feature applies
  from the next start of FXServer.

Not measured yet: a real FXServer and a real player's death. The resource's side of the recordings is
checked against the fake FXServer only.

## Logs

The Logs page shows the lines of the log channels as they are written, newest first: what the server's
resources write to their own channels through the bridge (`exports[bridge]:log('bank', 'Deposit', {
player = source, fields = { { 'Amount', 500 } } })`, from contract 8), and Observer's own channels:
connections and departures, bans, kicks, announcements and messages, the commands typed on the console,
the server's starts, crashes and hangs, and what the staff does in the panel. A line shows its channel,
its level when it is more than an information, its text or what Observer saw, the player it is about and
a second one (from contract 10, each with what they are to the line: `Staff`, `Victim`), its fields, and
the resource that wrote it. The bridge takes Discord's form of fields as they are, so a resource that
posted to Discord webhooks moves with a change to its helper: see
[Moving from Discord webhooks](resource/CONTRACT.md#moving-from-discord-webhooks).

The page narrows the lines to one channel, one player (as the line's player or its second one), a least
level or a period (the last hour, day or week, or two dates), and searches them by the start of any of
their words, in their text, fields, players and resource, in any case and without accents. New lines come
at the top as they are written, while no search is under way; **Pause** holds them back until the staff
asks for them. A channel the page does not show counts the lines it missed. A line's player opens their
lines alone, or their profile for accounts that see the players. The address keeps the filters, so a link
opens the page as it was.

Reading the lines takes **Read the log channels**. The console's commands, the staff's actions, the
channels the owner makes private in the settings' Log channels category, and the lines a resource marks
private take **Read the private channels** on top. The same category gives a channel to some roles: only
the accounts holding one of them, by hand or through Discord, read it, and the owner, on top of those
permissions. Lines are kept 30 days by default, from 3 days to 2 years, and each channel can keep its own
for longer or shorter; the retention runs every hour. Forgetting a player deletes every line about them
at once.

Alert rules, in the same category, read each line as it comes: a rule names channels, words that start
words of the line, or a least level. A rule that matches tells the staff who read the line: the Logs entry
of the rail counts the alerts, the Logs page lists the latest, and an account that turned on its
browser notifications gets each as one while the panel is open in a tab it is not looking at. A rule
can also note its matches on the Findings page, by rule, resource and channel, without the line's
text.

**Export** downloads what the page's filter shows, of the channels the account reads, as CSV for a
spreadsheet or as JSON lines, newest first and 100,000 lines at most; it takes **Export the log
channels**, and each export is in the audit log. A search the page shows can be kept under a name,
for the account alone or shown to the whole staff: a shared search shows each account the lines it
reads. An account keeps 50 searches at most; it deletes its own, and the owner a shared one.

Each resource writes 50 lines a second and 250 at once at most, and Observer takes 400 a second in all:
lines past that are dropped, and Observer's log counts them. A line holds 2,000 characters of text and 24
fields at most; longer ones are cut. Lines live in `logs.sqlite3`, beside the state: Observer never backs
it up, and sets it aside and starts a new one when it cannot read it.

## Updates

Every 6 hours, Observer asks GitHub for the newest stable release. When it is newer, the owner sees
**New release** at the foot of the rail, and the **Updates** card on the **About** page (the account
menu) shows it with its notes. **Install** downloads it, verifies it, then restarts Observer into it.
Only the owner installs a release, with the password asked again, and each step is in the audit log.

When the owner opens the panel, a window shows the new release and its notes, and asks: install it
at the next restart or now, **Later** (it asks again the next time the panel opens), or **Not this
version**, which leaves that release to the owner for good (`POST /api/updates/decline`): it never
installs by itself and the window no longer offers it, while a newer release is offered as usual.
The window can also turn on automatic installs, below. A release that installs by itself shows the
same window once, with when it will install.

- **What is verified, before anything runs.** A release carries `SHA256SUMS` and `SHA256SUMS.sig`,
  the Ed25519 signature of the checksums by the release key, whose public half every Observer is
  built with. The archive must match the signed checksum and the digest GitHub computed when it was
  uploaded; then the new executable is run once, as `--version`, and must name the release. On
  Windows, a signed `observer.exe` only gives way to one signed by the same signer. A release that
  fails any of these is not installed, and the panel says which.
- **FXServer.** It stops whenever Observer does. **Now** stops it with the usual notice to your
  resources (`observer:shuttingDown`), and it starts again under the new release. **At the next
  restart** waits for the schedule's next restart, a single one included: your resources hear its
  warnings as usual, `observer:shuttingDown` says `scheduled`, and the restart takes a few seconds
  longer. Plan a single restart, from **Next restart** at the top of every page, to update in a few
  minutes with notice. The update does not remember that **Instead of the next one** was turned off for
  it: the schedule's next restart is then skipped if it comes too soon after that start.
  FXServer comes back if it ran, whatever **Start FXServer with Observer** says; a stopped server
  stays stopped.
- **The swap.** Observer keeps the previous executable beside the new one, as `observer.previous`
  (`observer.previous.exe`), and backs up its database (`pre-update`). The account running Observer
  must be able to write next to its executable: under systemd, keep it out of `/usr` and `/etc`.
  Under `--keep-running`, the watching process runs from the executable it was started as until it
  stops: when a later update finds it still running, it becomes `observer.retired.exe`, removed at the
  first start after it has stopped.
- **The restart.** Under systemd, Observer exits with 75 and the unit starts it again. On Linux
  otherwise, the new executable takes the place of the old in the same process. On Windows, the new
  executable starts in the same console; a terminal Observer was started from gets its prompt back
  while Observer goes on in it. Under `observer run --keep-running` and as the Windows service,
  Observer exits with 75 and the process watching it, or Windows, starts it again (see
  [Keep it running](#keep-it-running)).
- **When the new release does not start**, Observer puts the previous executable back, and its
  database too if the new release had changed the database's schema, then starts it again. The
  Updates card says so, with the reason. Once a new release has started, it stays: going back is done
  by hand, as below.
- **By themselves.** Under **Settings › Updates**, the owner can let newer stable releases install by
  themselves, with the password again (`PUT /api/updates/settings`); it starts off. Then, once a check
  finds one, Observer downloads and verifies it at once, and installs it at the next scheduled
  restart, as **At the next restart** would: a server restarted at 6 a.m. runs the new release when
  it comes back. It only ever takes the place of a scheduled restart: with none planned, or FXServer
  stopped, the release waits, and the Updates card and Settings › Updates say so. The card shows what
  is planned, and **Cancel** stops it. A pre-release never installs by itself. A release whose install
  failed, was cancelled, or did not start and was undone is not tried again by itself: the panel says
  it is left to the owner, who can still install it, and a newer release installs as usual. Each
  step is in the audit log, under Observer itself. Under systemd and as the Windows service, nothing
  else is needed: the restart goes as described above.

A build from source is not updated: it says so. Turn the checks off on the Settings page
(**Features**), or in `observer.toml`: Observer then never contacts GitHub, and nothing installs.

To verify a release by hand, with OpenSSL 3 and the release key's public half in PEM:

```sh
sha256sum -c --ignore-missing SHA256SUMS
openssl pkeyutl -verify -rawin -pubin -inkey release-key.pem -in SHA256SUMS -sigfile SHA256SUMS.sig
```

## Upgrading

Observer installs its releases itself (see [Updates](#updates)). By hand:

1. Stop Observer: **Quit Observer…** in the tray, Ctrl+C in its console, `net stop Observer` from an
   elevated terminal for the Windows service, or `sudo systemctl stop observer`. FXServer stops with it.
2. Replace `observer.exe` or `observer` with the new version's. Keep `observer.toml` and the data
   folder. Under systemd, keep the binary's path, or print and install the unit again.
3. Start it. A version whose database schema is newer first writes a `pre-migration` backup to
   `data/backups/`, then migrates; its log names the backup.

An older version refuses a database a newer one has migrated:
`the database was written by a newer Observer (schema 8, this build knows 7); use that version or
restore a backup`. To go back, restore the `pre-migration` backup the newer version wrote, as below,
then start the older version. It sets aside a statistics database it cannot read, as
`metrics.sqlite3.set-aside-<time>`, and starts a new one.

### Restoring a backup

1. Stop Observer, and make sure it has stopped: `observer db check` refuses to run while it does.
2. In the data folder, move `observer.sqlite3` aside, with `observer.sqlite3-wal` and
   `observer.sqlite3-shm` when they are there. A crash leaves them behind; they belong to the database
   they sit next to and must not meet the backup.
3. Copy the backup from `backups/` to `observer.sqlite3`.
4. Run `observer db check`. It prints `integrity: ok` and the backup's schema next to this build's. An
   older schema is migrated at the next start, after a `pre-migration` backup.
5. Start Observer.

Everything written since the backup is lost, and what was undone since comes back: a session ended
since is valid again until it expires, and a password changed since works again. The statistics, the
console logs and the builds are not part of the backup and stay as they are.

## Building from source

You need Rust through rustup (`rust-toolchain.toml` pins the version, which installs itself), Node.js 24
with npm, and a C compiler: the Visual Studio Build Tools on Windows, gcc or clang on Linux.

```sh
git submodule update --init           # once per clone: OpenRage, which reads the clothing's game files
cargo xtask web                       # build the panel into web/dist
cargo run -p observer                 # Observer, with the panel on http://localhost:40125
cargo xtask check                     # everything CI checks
cargo xtask dist                      # the release archive and its checksum, in target/dist
```

`cargo xtask dist` builds for the host; on Linux,
`cargo xtask dist --target x86_64-unknown-linux-gnu --max-glibc 2.35` also refuses a binary that needs a
newer glibc. While working on the panel, `npm run dev` in `web/` serves it on http://localhost:41820
with hot reload and forwards `/api` to a running Observer (`OBSERVER_URL` names another one).
`cargo xtask bindings` regenerates the TypeScript types of the API from the Rust ones.
`cargo xtask e2e` runs the browser tests against a debug Observer built with a test catalog, from which
the flows install a build, and a fake Discord they sign in through; a release never has either, and
`cargo xtask dist` refuses a binary that does.
`cargo xtask convars` rewrites `crates/observer-domain/convars.json`, the catalog of FXServer's convars:
it fetches the sources of citizenfx/fivem at a pinned commit with git (a shallow, sparse checkout under
`target/fivem/`) and reads every convar the server components declare, with its type, default, values
and flags. What the sources do not say stays empty. `--commit <sha> --build <n>` reads another build,
`--source <checkout>` a checkout already there.

## Known limits

- **One operating system account for Observer and FXServer,** unless FXServer runs as an account of its
  own: under the [Windows service](#windows-service), or under [systemd](#systemd) with
  `--fxserver-account`. Otherwise any resource FXServer runs can read and change Observer's files, the
  database included, and so take the owner account. Run only resources you trust.
- **Two-factor authentication covers the panel only.** Accounts that sign in with Discord rely on
  Discord's own, as Discord last said at a sign-in, and SFTP logs in with SSH keys. The authenticator keys are kept in
  `observer.sqlite3` and its backups as the other secrets are, readable by whoever reads the database.
- **Signing out of Windows stops everything,** unless Observer runs as the Windows service. Observer
  runs in the Windows session it was started from: signing out, over RDP too, stops FXServer and
  Observer. Disconnecting from RDP, or closing the RDP window, leaves them running.
- **The Windows service's own account reaches only the folders the install names:** once the panel adds a
  server or names another server folder, install the service again, unless FXServer runs as an account
  of its own, whose rights follow the panel. The service has no window: `observer.exe` opens the panel
  instead.
- **The status window's memory.** Once opened, the window keeps its graphics memory until Observer exits,
  even after it is closed. `--no-window` avoids it.
- **Colour codes in the classic console.** The classic console window (conhost), still the default on
  Windows 10 and Windows Server 2016 to 2022, prints the log's colour codes as text. Windows Terminal
  renders them, and `NO_COLOR=1` turns them off.
- **Two languages, in the panel only.** The panel and the status window are in English and French; the
  command line and the logs are in English. A text added after the translation shows in English until
  it is translated.
- **SFTP:** the cfg files refused are those the launch cfg's `exec` chain reaches; a file run later,
  from the console or by a resource, is an ordinary file, and while part of the chain cannot be read
  every `*.cfg` file is refused. A folder move walks 10,000 entries at most and refuses any link inside.
  On Windows, a file FXServer holds open cannot be replaced until it lets go of it, nor a folder holding
  one moved.
- **Database backups:** MariaDB and MySQL only; one database per server; no encryption by Observer
  (use the destination's); an S3 copy is one upload of 5 GiB at most; an SFTP host must offer an
  Ed25519 or ECDSA host key, as every OpenSSH since 6.5 does; a restore keeps the tables made since
  the backup, and has been tried on MariaDB alone, never on MySQL.
- **File changes: who changed a file** is told only for SFTP writes, by path and time: a hint, since a file
  can be written again after. Changes made while the server runs show at the next start or with
  **Check the disk**, not as they happen.
- **Clothing:** no singleplayer, alt:V or RageMP build, and no tattoos; the freemode ped in the preview,
  and its animations, come only from files the owner sends from their own game install; the places
  Rockstar keeps for the consoles come only from a resource's own `gen9_reserved.json`; Observer does
  not write the server folder's other resources, so a shop reads the hidden places through the exports
  rather than a file of its own.

## Licence

No licence has been chosen yet. Until one is, all rights are reserved. The third-party software Observer
ships is listed with its licences in `THIRD-PARTY-LICENCES.txt` and on the panel's **About** page.
