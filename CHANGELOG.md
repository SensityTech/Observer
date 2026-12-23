# Changelog

What changed in each release of Observer, newest first. The integration contract has its own history
in [`resource/CONTRACT.md`](resource/CONTRACT.md).

## 1.2.0

Restarting in a few minutes, finding or banning a player, and reading why the server went down now take a press or two from wherever you are in the panel. On a server linked to a hub, two fixes keep the hub's users out of the log channels given to roles they do not hold, and out of other accounts' saved searches. They work on the node, the server's own Observer: update it with its hub, as the two must run the same version. The player views now need a LiveKit server of your own. An Observer on 1.0.0 or later with update checks on is offered this version on the About page; from 1.1.0, it can install by itself at the next scheduled restart.

- **Restart in a few minutes, from every page.** The next restart, in the status bar, now opens a panel: one press restarts FXServer in 5, 10, 15, 30 or 60 minutes instead of at the schedule's next restart, which is skipped and comes back if you cancel. The same panel moves the schedule's next restart by 5 minutes or more, skips it, and says which of two restarts comes first. On a phone it is **Plan a restart…**, in the actions, and the question asked before a restart now offers **In a few minutes…** as well. The Restarts page and its dialog know of it too. Your resources hear of the restart as of any other, at once when it comes inside the warnings, so the players are warned as before. It can carry a reason, typed in the panel, which your resources get with each warning and at the stop, to show the players why; it can be given or changed after the restart is planned, without moving it. Taking the place of the schedule's restart, or keeping both however soon the next one comes after it, takes the permission to manage the schedule. Without it, the next one stays as it is, and the schedule still skips one that would come too soon after the start, as it did until now; the panel now says so.
- **The same menu wherever a player is named, with a ban in it.** Banning took opening the player's profile or the live map. The players column, the Players page's two lists and the players of the Logs now open the same menu as each other: their profile, a message, their view, the recording of their deaths, a kick, a ban, each for who may do it. The live map and the profile show the same actions as buttons.
- **Who just left stays in sight.** The foot of the players column lists who left in the last 30 minutes, with how they left and the reason of a kick, the way to their profile and a ban, and says who of them is banned. It folds, and this browser remembers it. A departure is named by the label your resources gave the player, as the column named them a moment before.
- **A player is found by any part of a name, a former one included.** The Players, Bans, Allowlist, Drops and Logs searches and the maintenance list matched the start of the name a player goes by now. They match any part of it, and of the names Observer saw them under before. The Players page, the player choice of the Logs and the maintenance list then say which former name they found. The Drops search also stopped at the 50 players it found first, and its CSV with it: both now cover all of them.
- **Nothing unsaved goes with a click.** On the server.cfg page and in the Settings, going to another page or another server, signing out or pressing Back while something is not saved now asks first; only closing the tab of the cfg page did. What is typed in a dialog, such as a new role or a ban template, still goes with it, as do a new password, a pairing string, a server's new name and whatever is typed but not added yet, such as a server, a node or an SSH key. Ctrl S, ⌘ S on a Mac, saves on both.
- **A crash keeps what the console said before it.** The Diagnostics page shows, with a crash or a hang, the last 200 lines the console printed before it, secrets masked, and copies them in one press. It took downloading the day's log and looking for the time. They stay 14 days, for the 50 latest crashes, and showing them takes **View the console** as well as **View diagnostics**. A fatal error at the start of FXServer is now recorded there too.
- **After a crash, its record is a press away.** The status bar of every page says why FXServer went down and when it starts again, and leads to the crash, open on what the console said just before. **Needs attention** and **Recent**, on the Overview, lead to it as well, and an open crash has an address to send to someone else. Every tab of the browser was called Observer: each now takes the name of its page and of the server, and reads `Crash · My server` until the server runs again.
- **A backup that failed and a disk nearly full are said.** Both waited on their own pages for someone to look. **Needs attention**, on the Overview, now names a database backup that failed or missed a destination, with the reason, until the next one goes well. It also says when less than a tenth of the disk of Observer's data folder is left, or less than 20 GB on a large one, and when the daily copy of Observer's own database is late, which only Observer's log told. Whoever turned the browser notifications on gets each of them once.
- **An account's roles are chosen as it is created.** It took creating it, then editing it. A new role also starts from a ready-made one, Support, Moderator, Administrator or Developer, or from a copy of another role, and is adjusted before it is created. A copy keeps the servers the role holds on, never the Discord roles that give it.
- **The refusal of a banned player can speak French.** Under Settings › Bans and kicks, the end of a ban is written in English or in French. It reads as a date does, `22 December 2026 at 18:00`, where it was `2026-12-22 18:00`.
- **The player views go through a LiveKit server of your own, which they now need.** The owner sets it up under Settings › LiveKit: its address, an API key and its secret, which Observer checks with the server as it saves them. A watched player's game publishes its view to a room of that server, and the panels that watch play it from there, over WebRTC. Observer keeps the secret and hands the games and the panels a token for one view only. Until a server is set up, Watch is not offered. The views needed a fix anyway: the game sent its view to FXServer's HTTP port, which the game's browser refused from the views' HTTPS page on any server joined by a public address, so the views tried until now were of a player on 127.0.0.1. Sending it over the game's own connection to FXServer instead got a real player dropped 35 seconds into a view, as FXServer drops a client that sends more than 150 pieces of latent events a second. Through LiveKit, a real player was watched for four minutes, 960 × 540 at 20 frames a second and 0.9 megabit a second.
- **The clothing output formats render as Jinja2 does.** Their templates now run on minijinja 3. The two formats every project starts with render as before, byte for byte on a real resource of five packs. A template written by hand may render differently: a list or a map printed as it is quotes its strings with `'`, as Python does; `tojson` writes a space after each `:` and `,`; `round` takes a half to the even number (`2.5|round` is `2.0`); `//` rounds down (`7 // -2` is `-4`); `"don't"|title` is `Don't`; `max` and `min` compare strings whatever their case; and a division by zero fails with its line instead of giving `inf`.

### Fixes

- The console stopped following its output when the view moved by half a line, and still said that it was streaming; **Resume**, after a pause, did not bring it back either. It now follows on after a nudge of a line or two, **Resume** always leads to the newest line, and once you scroll up it says so and offers the way back, even while nothing new comes. In a window under about 700 pixels high, the command line, then the newest line, fell below the screen: the console now fits one of 570.
- An open menu closed as soon as anything on the page scrolled, such as the console following its output. It now closes only when its own button moves away.
- A crash that FXServer came back from within half a minute was missing from **Recent** on the Overview.
- The status bar said that no restart was coming while Observer waited to start FXServer again after a failure. It now says when.
- The time left before a restart read a minute too long just after it was planned: a restart in five minutes showed as six minutes ahead.
- A restart of the schedule moved later was dropped, with nothing said, by a single restart that came between its own time and the new one. It now happens, unless the schedule skips a restart that comes so soon after a start.
- That rule on starts took no account of a restart moved later. A crash, or a start by hand, between its own time and the new one left it, so FXServer could restart twice in twenty minutes; before its own time, a start skipped it however late it had been moved to. The rule now counts to the time the restart was moved to, and the audit log names the restart a start skipped, a moved one included.
- An update of Observer that took the place of a restart told FXServer of the next one just before it stopped it, when that one came soon after. Only the run that starts hears of it now.
- An update of Observer that was to take the place of a scheduled restart, and failed as it backed up Observer's own database, took that restart with it, then every later one until FXServer started again: each was announced, and none happened. The restart now happens as planned. Broken since 1.0.0.
- A settings page left open while someone else saved it kept the values from before, and saving put them back over theirs. The fields nobody touched now follow what is saved whenever the page reads it again, as when you come back to its tab, and what you typed stays, also while a save is under way. The restarts, the launch settings, the builds, their archive and the tools refuse such a save instead, and ask you to discard what you typed.
- Settings › Discord went on saying that Discord sign-in was on, or its settings saved, after it had been turned off in the same visit.
- The Diagnostics page emptied itself when the panel lost Observer for a moment, and closed the crash being read. It now keeps what it had and says that it may be out of date.
- A format whose template tested a number for divisibility by zero (`is divisibleby 0`) failed on a panic of the template engine. It now fails as any template error does, with its line.
- The clips of a death recording never reached a server that players join by a public address, for the same reason as the views. FiveM now serves the views' page as it serves the pages of older resources, from which the game's browser posts to FXServer's HTTP port, and the clips go there in parts of a megabyte.
- The build archive never copied a build installed here that can no longer be downloaded. Observer started from its own folder, as the README has it, knows that build by a relative path, which the copy refused. Broken since 1.0.0. The build is now copied at the next look at the catalog.
- On Linux, two servers started at the very same instant could have shared the mark by which Observer finds their processes, so that stopping one stopped the other too. It showed in the tests only.
- On a node, a log channel given to some roles could open to someone who came through the hub and holds none of them: for the Logs page, the lines as they come, the alerts and the exports, Observer read the roles of the node's account that has the same number as theirs at the hub. Broken since 1.0.0. A user of the hub now holds no role of the node, so such a channel stays closed to them; the hub's owner reads it as before, unless the node keeps host code from the hub.
- On a node, the Logs page's saved searches took someone who came through the hub for the node's account with the same number: they saw that account's own searches, could change and delete them, and saved theirs under its name. Broken since 1.0.0. They now see the searches the node's accounts share, and save none there; what they had saved stays with that account.

### Upgrading from 1.1.1

- The player views stop until the owner sets up a LiveKit server under Settings › LiveKit; the death recordings go on without one.
- Three migrations of `observer.sqlite3` add the LiveKit settings (`0045`), the restart a single one replaces with the reason given to it (`0046`), and the console kept with a crash (`0047`). The state database is backed up before they run (`pre-migration`): going back to 1.1.1 means restoring that backup, as the README's "Upgrading" says.
- Update a hub and its nodes together: nothing goes through between two versions. The two fixes of the Logs work on the node, so updating the hub alone does not bring them. Once the hub runs 1.2.0, **Ask to update…**, on a node's row under Settings › Nodes, has the node install it too.
- A clothing output format written by hand may render differently, as said above: compare what it gives before the next deployment.
- No new permission. The integration contract stays at version 11: `observer:restartScheduled`, `observer:restartRescheduled`, `observer:shuttingDown` and the server's state gained the reason of a single restart, in `message`, which a resource written before ignores. With **Send txAdmin's events too**, the reason also fills the text of txAdmin's restart warning and shutdown events, which was always empty: if a resource shows that text alone, write the reason as a whole sentence.

### Not verified on a real server

Of what is new here, the player views through LiveKit ran on a real server with one real player. On a real FXServer without players, build 38220 on Windows, a restart planned in five minutes took the place of the schedule's next one, a resource heard its warnings and its reason in Observer's events and in txAdmin's, and a server ended from outside kept its console. The rest ran against the fake FXServer. Never seen on a real one: those warnings shown to players in the game; the console kept with a crash that leaves a dump or with a hang, and a fatal error at a real start recorded as one; an update of Observer that takes the place of a planned restart; the Logs of a node read through a hub on another host; the clips of a death recording over FXServer's HTTP port, as no real player has died yet with the views' page served this way; and a LiveKit server outside the players' network, behind `wss://`. The console's scrolling was measured in Chromium, not in Firefox nor in Safari.

## 1.1.1

A fix of the player views, and a word in the log when a task holds one of Observer's threads. An Observer on 1.0.0 or 1.1.0 with update checks on is offered it on the About page; from 1.1.0, it can install by itself at the next scheduled restart.

- **Observer's log says when a task holds one of its threads.** A thread outside the async runtime looks at its worker threads every 5 seconds. A task that runs on one for 30 seconds without letting go is a warning, which says how many are held; its release is a note; and the moment every one is held is an error, since Observer then neither supervises FXServer, nor records, nor answers the panel. On 1.0.0, the status window's hang that 1.1.0 fixed went on that way on a real server: each read of the stuck status held one more thread, and a day and a half later the last one went, with nothing in the log.

### Fixes

- A player's view never started for a player whose licence FXServer knew, which on a real server is nearly everyone: the view's resource called a helper by its Lua name, `GetPlayerIdentifiers`, from JavaScript, where it is `getPlayerIdentifiers`, and each ask stopped on a `ReferenceError` in the console. Broken since 1.0.0; the views tried until now were of a player without a licence.

### Upgrading from 1.1.0

Nothing to do: no migration, no new permission, the integration contract unchanged.

### Not verified on a real server

The thread watchdog has only run in its tests: none of its warnings has been seen on a real server. The views' fix was not tried with a real player whose licence FXServer knows.

## 1.1.0

The first update of 1.0. An Observer on 1.0.0 with update checks on is offered it on the About page: **Install**, then **At the next restart** or **Now**. From this version on, newer stable releases can also install by themselves at the next scheduled restart, once the owner allows it under Settings → Updates.

- **The Overview as a dashboard.** Over the last day or week, chosen at the top and kept in the address: players online now and the peak, players and newcomers, the typical session, ping; unexpected drops as a share of sessions with their trend and the share of crashes, kicks with those of the staff and the bans made, the share of time online with the crashes, hangs and restarts, and the tick under which 95 % of ticks fall. A card lists what needs a look: the alerts, unexpected drops that rise, a new crash signature and the change it followed, players who crash again and again, a resource that kicks more, errors in the console since the start, memory that keeps growing. Below, the server's availability hour by hour, then the players, drop rate and tick charts over the same period. CPU and memory stay under Statistics → Measures.
- **How long the server ran degraded.** Observer now keeps, minute by minute, the seconds FXServer was degraded and those of each problem behind it: the main thread stalled, the bridge's heartbeat late, the watchdog barking, the HTTP endpoint late. Measured from this version on.
- **Kicks and bans by the staff, counted.** `GET /api/servers/{server}/moderation/counts?range=24h` gives the players the staff kicked and the bans it made over a range, from the audit log, without names.
- **Keep Observer running without the service.** `start-observer.bat`, new in the Windows archive, runs `observer.exe run --keep-running`: Observer starts again in the same console once it has installed a release, and 5 seconds after a crash, up to 5 crashes in 2 minutes. **Quit Observer…**, Ctrl+C and closing the console stop it for good. A shortcut to the script in the Startup folder starts Observer as you sign in. The README's "Keep it running" compares it with a plain console and the Windows service.
- **Death recordings.** The staff mark players, whose game keeps the last minutes of its view while they play; a death where a marked player is the victim or the killer leaves a recording of each of their views, which the panel plays. Two permissions, settings for the minutes kept, how many recordings stay and the killer's view, and a retention that spares the recordings kept by hand. Off by default; it needs the player views.
- **Watch from the players column.** While the player views run, each player online in the column on the right has the Watch button beside their menu, for whoever may watch.
- **Releases that install by themselves.** Under Settings → Updates, the owner can let newer stable releases install by themselves: Observer downloads and verifies one as soon as a check finds it, then installs it at the next scheduled restart, and waits when none is planned. A pre-release never does, and a release whose install failed, was cancelled or came back is left to the owner. The Updates card says what is planned and cancels it, and the audit log names Observer for each step. Off by default, and turned on only once the owner has read what it does.
- **A window for each new release.** When the owner opens the panel, a window shows the new release and its notes, and installs it at the next restart or now, puts it off until the next visit, or declines it for good: a declined release never installs by itself and is no longer offered.
- **Ask a node to update, from the hub's panel.** Under Settings → Nodes, a node that runs an older version than the hub has **Ask to update…**, for the hub's owner. A dialog says what the node then does, and when it does not; the row then says when the node was asked, and whether it heard the request yet. A node that runs a newer version than the hub is no longer offered a request the hub refuses.
- **Two-factor authentication for Discord accounts.** While the owner requires two-factor authentication, an account that signs in with Discord needs it on in Discord itself. Discord says so at each sign-in and each confirmation through it, and Observer refuses them without it. An account already signed in without it can only sign out, and its live connections close. The users list marks the Discord accounts that Discord said have it on.
- **How often the panel asks for the password again.** The owner chooses, in Settings › Users and permissions: after 10 minutes as before, after 1 hour, after 8 hours, or only at sign-in. Accounts, roles, Discord's sign-in, file access and its keys, a hub's nodes, two-factor authentication and this setting still ask for it after 10 minutes. Changing it takes the password again and is in the audit log.
- **The clothing work leaves FXServer the processor.** Builds, texture conversions, deployments and imports take a quarter of the machine's processors at most, eight at most, unless Settings → Clothing → **Threads for the clothing work** says otherwise, and every one of their threads runs below FXServer. While FXServer reports hitches, they go on one thread.

### Fixes

- The status window could hang for good when the server's status changed while it read it. From then on, the panel's pages stayed empty after sign-in, scheduled restarts no longer came, and the status window stopped answering, while FXServer ran on. Each status is now read alone, there and wherever two were read at once.
- The console window of Windows Server shows the log's colours instead of their codes as text.
- Placing the owner's map image loads only its tiles, as the map does, instead of the image whole: for an image of 16,384 pixels a side, five to seventeen tiles of under 200 KB together, where the browser fetched the whole 29 MB file. The image also keeps its proportions there, across the whole width: it was stretched to 28rem high.
- A deployed clothing resource's files were the very files of the project in Observer's store. A tool that wrote one of them in place, such as an editor, `cp` or an SFTP server, changed the store as well, and every version that holds the file. Deployments now copy the files into the server folder: the first copies the whole pack, the next ones only what changed, and a resource deployed before this release is copied at its next deployment.
- A player's view plays smoothly. The game sends its frames four times a second, and the panel showed each batch at once, so the picture moved in jumps; each frame now shows at its own time, 0.4 seconds behind. Tried with a real player in GTA V for the first time: 20 frames a second at 960 × 540, under a megabit a second.
- The panel asks for a hub's nodes only on an Observer that runs the hub, which the list of servers now says to every account. Elsewhere the request answered 404, which the browser logged on every page.
- An update the hub asked of a node, and that the node did not run, names in the audit log what blocked it, such as a build from source, instead of its code.
- Statistics › Timeline zooms on the stretch dragged across it. The zoom fell one price scale's width to its left, two hours of a day and two and a half days of a month, often before the first measure, and the band drawn during the drag was off by as much. A drag let go past the chart's edge now zooms to that edge instead of nowhere.
- French: a sign-in event's sample widens with its text on a phone, a heavy file's size keeps its unit, and a pipeline's upload of the day reads as French can say it.
- A player's view stops within twenty seconds once `observer user reset-password` or `observer user reset-two-factor` ends the session watching it. These commands run apart from the Observer that runs, and the view went on until it ended by itself.

### Upgrading from 1.0.0

- Two migrations of `observer.sqlite3` (`0043`, `0044`) and one of each server's `metrics.sqlite3` (`0009`). The update backs up the state database first (`pre-update`): going back to 1.0.0 means restoring that backup, as the README's "Upgrading" says.
- Two new permissions, **Watch the death recordings** and **Manage the death recordings**. The owner holds them; other accounts get none until the owner grants them.
- Death recordings start off, and need the player views. Releases install by themselves only once the owner turns it on.
- While the owner requires two-factor authentication, an account that signs in with Discord now needs it on in Discord itself.
- The integration contract is unchanged: version 11.

### Not verified on a real server

The player views and the death recordings were tried with one real player on GTA V, under FiveM Legacy: the view at 20 frames a second, recordings of a fall and of a death by a pedestrian, the game's frame rate unchanged. Never seen on a real server: a recording where the killer is a player, and the killer's own recording; a release installing by itself at a real scheduled restart; `start-observer.bat` from the Startup folder at a real sign-in; the clothing work's lowered priority on Linux; a hub asking a node on another host to update.

## 1.0.0

The first stable release. It holds everything since 0.1.0-rc.6: 0.1.0-rc.7 was built but never
published. Observer installs stable releases in one click, so an Observer on 0.1.0-rc.5 or 0.1.0-rc.6
with update checks on is offered this one on the About page.

![The overview of a running server](.github/screenshots/overview.png)

### Servers and nodes

- **Several servers in one Observer.** With the **Servers** feature on, the owner adds, renames, orders and removes servers under Settings → Servers, and picks the server the panel shows at the top of the rail. Each server has its own folder, FXServer, builds, schedule, settings, players, backups, tools and records, kept under `data/servers/<id>/`. The first server is `default` for good, and every server route names its server: `/api/servers/{server}/…`. Off by default: off, the default server alone runs.
- **Nodes and a hub.** A hub shows the servers of other Observers, its nodes, in its own panel. The node opens the link itself, to a port of the hub's own (`[hub]` in `observer.toml`), so no port opens on the game hosts. They pair once with a string the hub shows, and every connection is proven with Ed25519 keys on both sides, over a certificate the hub draws itself and the node pins. A request of the hub's panel goes through the node's own routes and permission checks, the node's audit log names `hub:<name>` and is copied to the hub, and the node goes on alone when the hub is gone. A node's owner can keep host code (launch settings, host folders, server tools, crash dumps) from the hub, and answer its own panel on loopback only. `observer node pair` and `observer node unpair` work while Observer runs. Both features start off.
- **Permissions per server.** A role, and an account's own permissions, can hold on every server or on some only. Each request, live topic and panel page gets what its account holds on the server it is about.
- **One game endpoint per server.** The setup's check, its save and the launch settings refuse an endpoint that the cfg of another server of this Observer already adds.
- **Each server in the status window** and in systemd's status, on a line of its own once there are several. After an update, each server whose FXServer ran comes back, and systemd and the Windows service wait while any server's resources hold the stop.
- **The hub's accounts on its nodes.** A hub account's permissions and roles can hold on its nodes' servers too. The rail chooses a node, then its server, and the panel goes through the hub. The hub reads every node's audit log, sends its bans to its nodes, and asks an outdated node to run its version. A node that leaves its hub keeps the hub's bans as its own. Settings → Node pairs this Observer with a hub, shows the link, forgets the hub and keeps host code from it.
- **Endpoints shared between servers.** Each launch checks the cfg against the endpoints the other servers add, and the console warns when one is shared.
- `observer fxserver` and `observer tools` take `--server <id>`; without it they work on the first server.
![A node's server, chosen in the hub's rail](.github/screenshots/node-server.png)
![A node's link to its hub](.github/screenshots/node-settings.png)
![The hub's nodes](.github/screenshots/settings-nodes.png)
![The nodes' audit logs, as the hub keeps them](.github/screenshots/audit-nodes.png)

![The Servers settings](.github/screenshots/settings-servers.png)

### FXServer, the setup and the service

- **FiveM for GTAV Enhanced.** The setup starts with the edition the server runs: FiveM Legacy, FiveM Enhanced or RedM. An Enhanced server runs `cfx-server`, whose builds come from Cfx.re's `enhanced` lists, are numbered apart and kept under `data/artifacts/cfx-server/`; on Windows, `cfx-server.exe` must carry Rockstar Games' signature. The setup names each server folder it finds by its edition and the build it holds, offers to import a build unpacked in the server folder, and checks the Visual C++ runtime, the path length and the builds folder before cfx-server's first start. OneSync is `on`, Enhanced's only mode.
- **A new server.** At the Server folder step, **A new server** writes one from nothing in an empty folder: a `server.cfg` with its port, its players and `ensure chat`, and Observer's example resource. A cfg without a working licence key gets a field for one, with a link to Cfx.re's portal: the key goes in the cfg and nowhere else, not even the audit log.
- **The build archive.** Observer keeps a copy of each build's archive, as Cfx.re served it, so that a build stays installable after Cfx.re stops offering it. Under Settings → FXServer builds the owner keeps the current and installed builds (the default), every build, or none, within a disk budget (20 GB by default) and a download rate (5 MB/s by default). The FXServer builds page marks what the archive keeps, installs from it, pins, removes, and imports a `server.zip`, `server.7z`, `fx.tar.xz` or a build folder. The `server.7z` Cfx.re publishes alone for most Windows builds is read too.
- **The builds catalog** reads Cfx.re's versions document first, the one txAdmin reads, and refuses an archive that does not match the SHA-256 it publishes. Cfx.re's builds are read from its CDN, as its download page links them since the end of 2026. **Follow the latest build**, off by default, applies the newest build at the next scheduled restart, on probation, and never takes again a build that already ran here.
- **Restart rules.** The schedule can skip a restart that comes while no one is online, and plan one ten minutes ahead when FXServer's memory stays past a limit for a minute, in a run up an hour. Both start off.
- **Windows service.** `observer service install`, from an elevated terminal, installs Observer as a Windows service that starts with Windows, whether or not anyone signs in, and stops FXServer gracefully as Windows shuts down. `--fxserver-account` runs FXServer as a local account of its own, which can no longer read Observer's database or change its executable. While the service runs, `observer.exe` started in a session opens the panel and keeps a tray icon.
- **FXServer as an account of its own on Linux.** `sudo observer service print-unit --fxserver-account` prints a systemd unit that runs FXServer as a local account apart from Observer, kept out of Observer's data, configuration and executable by POSIX access lists. Under the Windows service and under systemd, that account is given the folder of each server the panel names, and loses one no server names.
- **A server Cfx.re's list cannot reach.** When the server list says it could not reach the server, the panel says so, with what to check and the Windows firewall rules for its port.
- **The cfg chain.** Observer reads the files the cfg's `exec` lines run, found or not, and reads them again once one changes. The launch settings' extra arguments count in the cfg findings, as set before the cfg runs.
- **Resources while FXServer is stopped.** The Resources page reads the server folder as the next start would: started by the cfg or not, a manifest FXServer refuses, no manifest, two folders of one name, and what the cfg starts that no folder holds.
- **The console completes on Tab** FXServer's commands, convars and the resources' names.

![The FXServer builds page and its archive](.github/screenshots/builds.png)
![The Restarts page](.github/screenshots/restarts.png)
![Restart rules in the settings](.github/screenshots/settings-restarts.png)

### Players and bans

- **Players per server.** With several servers, a licence has a profile on every server it came to, and forgetting a player forgets them on that one server. The allowlist and the maintenance list belong to one server.
- **txAdmin's bans.** The txAdmin import brings its bans after its players. A profile shows the bans that hold its licence on each server.
- **Where a ban holds.** A ban holds on every server by default; once there are two servers, the ban dialog can limit it to the server it is made on. The Bans page, the profile and the confirmations before a lift or an edit say where it holds, and so does the audit log.
- **Live map.** The owner's map image is cut once into tiles, so a large image loads only what is in view. The map moves and zooms from the keyboard.
- **Player views.** **Watch** shows what a connected player sees, live, from their profile, the players list or the live map. The player's game sends its view to FXServer's own port: no streaming server, nothing to install, no port to open. Every view is in the audit log, and the player is not told. Off until the owner turns it on.

![A player's profile](.github/screenshots/player-profile.png)
![The Bans page](.github/screenshots/bans.png)
![The live map](.github/screenshots/map.png)
![Bans imported from txAdmin](.github/screenshots/bans-txadmin.png)
![The txAdmin import](.github/screenshots/txadmin-import.png)
![A player's view](.github/screenshots/player-view.png)

### Logs

- **Log channels.** The Logs page follows log channels live: Observer's own (connections and departures, bans, kicks, announcements and messages, console commands, starts, crashes and hangs, the staff's actions) and those your resources write through the bridge's `log` export, in place of Discord webhooks. A line has a level, the player it is about and a second one. The page narrows to a channel, a player, a least level or a period, searches by any word, exports what it shows as CSV or JSON lines, and keeps searches for oneself or the whole staff. Channels can be given to roles and keep their own retention, 30 days by default. Alert rules tell the staff when a line matches. Lines live in `logs.sqlite3`, which is never backed up.
- **The audit log by server.** Each entry keeps the server it is about; the Audit page filters by server, and a server's log channels show its own entries.

![The Logs page](.github/screenshots/logs.png)

### Diagnostics

- **Console findings.** A page under Insights lists what the console showed since FXServer last started that points at a fault: script errors with their file and line, resources that did not start, cfg lines FXServer refused, deprecated natives, a missing licence key, and more, counted by resource.
- **Starts.** A page under Insights keeps how long each resource took in the latest sixty starts, and sets two starts side by side.
- **Debug: threads and the profiler.** With Debug on, the Threads page shows how long each resource's Lua threads run between two waits, beside FXServer's hitches. The Profiler page captures FXServer's own profiler for 20 to 600 ticks and shows each tick, the time each resource ran and the ten longest ticks, with no restart. Debug counts nothing on Enhanced yet.
- **Crash knowledge.** The staff writes what a crash signature means, what causes it and what the player and the server can do, and shares it with other servers as a JSON file. It shows beside each signature and each crash of the drop log. Off until the owner turns it on.
- **Statistics.** A Measures view holds what the Overview kept folded, and a Stability view takes in the player drops. Drops are counted by quarter of an hour, so a day in a time zone off the full hour starts at its own midnight. A drop whose player the next player list still shows is marked as such and counted apart. Recursive errors and streamed files that would not decompress get signatures of their own.
- **Browser notifications.** Each person can have their browser tell them that FXServer crashed, hung, did not start again, stopped answering, that a new build failed its trial, or that a log alert matched. They need HTTPS, or the panel opened on the host. Over HTTPS, a phone can add the panel to its home screen.

![Console findings](.github/screenshots/console-findings.png)
![Starts side by side](.github/screenshots/starts.png)
![Statistics, Stability](.github/screenshots/stability.png)
![Statistics, Measures](.github/screenshots/statistics-measures.png)
![The drop log in Stability](.github/screenshots/drops-stability.png)

### Clothing

- **Clothing projects.** The Clothing pages manage the server's clothing resources for the freemode peds, the way Vestium does on a desktop: take a resource over as a project, import garments from files, folders, a zip, `.vestfile` or `.dctpackage`, make textures from PNG or DDS, edit them in a grid the keyboard drives, check them, and build. Every change is a version, with undo, redo, a trash and a comparison of two versions.
- **Deployment.** The build goes in place before the next start of FXServer, keeps the resource it replaces, and goes back by itself when FXServer cannot start the new one. Resources are prepared and put in place through a confined tree of the server folder, and copied when FXServer runs as an account of its own. A deployment says how many files lie at a path of 260 characters or more, which FXServer on Windows leaves out without a word.
- **Preview and levels of detail.** A garment's model turns in 3D on the freemode ped, made from your own game files, and its levels of detail can be made from its high level; a missing level copies the one above when that one is light enough, so no level draws more than the one above it.
- **First-person models and cloth physics.** A garment's panel adds, replaces or takes off its first-person model and its cloth physics. The 3D preview can show other garments worn with the one shown.
- **Texture memory.** The clothing warns when it streams more texture dictionaries than the cfg leaves room for in the TxdStore pool, with the line to add, and can halve some textures of a heavy dictionary in their own format.
- **Packs.** A project for Enhanced also writes `stream_enhanced/`. Each collection's YMT is named by its `dlcName`, as Durty Cloth Tool's packs are. A pack whose name ends with a digit names its further collections `<name>_2`, and keeps those already built under Vestium's `<name>2`, which saved outfits point to. A folder watched over SFTP imports what is dropped in it.

![A clothing project](.github/screenshots/clothing.png)

### Tools

- **Heavy textures.** The Heavy assets page plans lighter texture dictionaries, stages them through the fix journal for the next start, and undoes them. Not on Enhanced yet.
- **Enhanced readiness.** A report on the Tools page says, resource by resource, what in the server folder and the cfg will not pass as is on Enhanced, how serious it is, and where each rule comes from. It only reads, and FXServer may run. `observer tools readiness` prints the same report.

![Enhanced readiness](.github/screenshots/readiness.png)
![Heavy assets and lighter textures](.github/screenshots/heavy-assets.png)
![A texture plan staged for the next start](.github/screenshots/heavy-textures.png)

### SFTP

![File access in the settings](.github/screenshots/settings-files.png)
![Pipelines and live SFTP sessions](.github/screenshots/settings-files-sessions.png)

- **A folder per server.** Each server's folder is served to the groups on it; a login whose groups are on several servers sees a folder per server at its root, which My account names.
- **Pipelines and sessions.** A pipeline can be edited and given a new key, and a key revoked even while SFTP is off. Settings list the live sessions and close one, and set the transfer rates, the budgets per session, the disk floor and the connections allowed before a login.
- **Folders move.** A folder moves with everything in it, once each entry was checked where it is and where it goes. Only the files the cfg's `exec` chain runs are refused, no longer every `*.cfg`, and never another server's folder inside this one.
- Your resources hear what changed over SFTP through `observer:filesChanged` (contract 11).

### Backups

- **Database restores.** With **Database restores** on, a backup goes back over the game database from the Backups page, while FXServer is stopped, once the database's name is typed and the password asked again. The database is first backed up as it is, so that restoring that backup undoes the restore. Off until the owner turns it on. Tried on MariaDB only.

![The Backups page](.github/screenshots/backups.png)

### Security and accounts

- **Two-factor authentication.** An account with a password turns it on under My account, with an authenticator app and ten recovery codes. Signing in, and each time the panel asks for the password again, then asks for a code. The owner can require it for every account with a password. Discord accounts are never asked. `observer user reset-two-factor <name>` turns it off from the host.
- **Roles and signing in with Discord.** Accounts can hold named roles, each a set of permissions. Once the owner sets up a Discord application and a bot, the staff signs in with Discord, and their roles on the community's server give them Observer roles, read again every 2 minutes. Turning Discord sign-in off signs those accounts out; the owner's own password keeps working whatever happens to Discord.
- **Reviews.** The last parts added to this release were reviewed for security and for correctness, each fix with a test that fails without it: confined reads of the server folder against links and junctions an account of FXServer could plant, key files kept private, a folder resolved as far as it exists before it is compared, and stops halfway through a write that no longer leave a half-written file.
- **A node keeps to what the hub's panel may take from it**: no page or script, no path of its own, no other topic, no line in the audit log, and few handshakes at once. A node never gives its hub a password, a session, a backup's credentials, a setup link or a private key.

![Users, roles and where they hold](.github/screenshots/users.png)
![My account and two-factor authentication](.github/screenshots/two-factor.png)
![Signing in with two-factor authentication](.github/screenshots/sign-in-two-factor.png)
![Discord sign-in in the settings](.github/screenshots/settings-discord.png)

### Panel and French

- **French.** The panel and the Windows status window speak English and French, every screen of them. Each account picks its language under My account, and the sign-in page offers the choice too; English stays the default. The status window and the tray follow Windows' language.
- Long addresses, paths and names fold at their separators instead of being cut. Tables and cards that overflowed at 1440 px fit, and the faintest text of both themes reads at AA contrast. On a phone, the status card folds into one line, with its actions, build and next restart in one menu.

![The panel in French](.github/screenshots/overview-fr.png)
![The light theme](.github/screenshots/overview-light.png)
![On a phone](.github/screenshots/overview-phone.png)

### Integration contract

- **Contract version 11.** `getContractVersion()` returns 11. Version 11 added the server's state, which the bridge keeps for your resources to read: `getServerState`, `getNextRestart`, `getMaintenance`, `getAllowlist` and `observer:stateChanged`, and `observer:filesChanged` for what changed in the server folder over SFTP. A resource that calls none of them sees nothing new.
- **Contract version 10.** Version 8 added the `log` export. Version 9 changed whom a kick, the drop of a banned player and a direct message reach: the player under the server id the staff saw, while they still hold the licence the staff saw; `observer:directMessage` carries that licence in `license`. Version 10 gave log lines a `level`, a `target` and what each player is to the line, took fields in Discord's form, and raised each resource's budget to 50 lines a second. The Documentation page describes each version, with a guide to move from Discord webhooks.

### Fixes

- `observer:startChanges` is raised once FXServer is online, so a snapshot of the server folder that ends while the server still starts no longer loses the event.
- The panel says when Cfx.re changed a page Observer lists builds from, apart from when it could not be reached.
- The Debug pages say Debug is off instead of showing a refusal, and File access in the settings no longer shows a refusal while SFTP does not listen yet.
- A resource that the work before a start put in place, as a clothing deployment does, is no longer reported missing.
- After an import, the catalog is read again, so a build the owner brings shows whether Cfx.re still offers it.

### More screenshots

The other pages: [maintenance mode](.github/screenshots/maintenance.png), [its settings](.github/screenshots/settings-maintenance.png), [allowlist](.github/screenshots/allowlist.png), [entities](.github/screenshots/entities.png), [audit log](.github/screenshots/audit.png), [server.cfg](.github/screenshots/cfg.png), [console](.github/screenshots/console.png), [crash knowledge](.github/screenshots/crash-knowledge.png), [Debug threads](.github/screenshots/debug-threads.png), [Documentation](.github/screenshots/docs.png), [players](.github/screenshots/players.png), [players on a phone](.github/screenshots/players-phone.png), [resources](.github/screenshots/resources.png), [build settings](.github/screenshots/settings-builds.png), [features](.github/screenshots/settings-features.png), [server setup](.github/screenshots/setup.png), [Statistics timeline](.github/screenshots/statistics.png), [a second server](.github/screenshots/test-server.png), [server tools](.github/screenshots/tools.png).

### Upgrading from 0.1.0-rc.6

- Install it from the About page, or stop Observer, replace the executable and start it again. At the first start Observer writes a `pre-migration` backup to `data/backups/`, then migrates the state database (twenty new migrations, 0023 to 0042), the statistics database (three) and the file changes database (one), and creates `logs.sqlite3`. 0.1.0-rc.6 refuses a migrated state database: to go back, restore that backup.
- Every server saved before is taken as FiveM Legacy, under the id `default`. The owner of a RedM server picks RedM in the setup, which says when the cfg's `gamename` is not the edition's game.
- **Contract version 11**: a resource that expects 7 exactly must accept 11. A `log` call written for version 8 or 9 works as it did.
- New permissions: `LOGS_VIEW`, `LOGS_PRIVATE`, `LOGS_EXPORT`, `CLOTHING_VIEW`, `CLOTHING_MANAGE`, `CLOTHING_DEPLOY`, `PLAYERS_WATCH`, `BACKUPS_RESTORE` and `CRASH_NOTES_WRITE`. The owner holds them; other accounts get none until the owner grants them, by hand or through a role, under Settings → Users and permissions. Existing permissions hold on every server.
- On by default: the log channels and the clothing projects. Turn them off in Settings → Features, or with `logs = "off"` or `clothing = "off"` under `[features]` in `observer.toml`. Until someone creates a clothing project or takes a resource over, the clothing writes nothing in the server folder.
- Off by default: Servers, Hub, Node, Player views, Database restores, Crash knowledge and Debug; Follow the latest build, the schedule's new rules and Discord sign-in. While the player views are on, each start of FXServer carries a second resource of Observer's, which every player loads.
- The build archive starts at *Current and installed*: Observer downloads the recommended and latest builds and keeps the installed ones, under `data/build-archive/`, up to 20 GB, at 5 MB/s. Set it to *Off* under Settings → FXServer builds to download nothing.
- Two-factor authentication starts optional. Once the owner requires it, every account with a password must set it up before it can do anything else.
- SFTP no longer refuses every `*.cfg`, only the files the cfg's `exec` chain runs.
- New outbound connections: Cfx.re's versions document at `txapi.cfx-services.net` when builds are listed, and `discord.com` once Discord sign-in is set up. A node connects to its hub, never the other way.
- Observer keeps running in the session it was started from until someone installs the Windows service.

### Not verified on a real server

Everything above runs in the tests against a fake FXServer, and the release was tried on Windows with it. These were never seen on a real server with real players: cfx-server's console, HTTP endpoints and stop as Observer reads them (only measured on build 180, without players); the Windows service's start at boot and stop at shutdown, and FXServer under an account of its own on Windows and on Linux; anything on Linux, which this release was not run on; player views; Discord sign-in against a real Discord application; a restore on MySQL; a clothing pack built by Observer loading in a game; a hub and its nodes on separate hosts.

## 0.1.0-rc.6

Released 2026-11-12, for Windows only.

- **Following a start.** A start is taken for stuck once it has started no resource for the hang delay, and the Overview shows how far it has come. Whoever may start the server can give a start 15 minutes more.
- **server.cfg in the panel**, as fields or as the whole file, with the latest 20 versions to compare and put back; secrets never reach the browser.
- **Resources**: the server's resources by folder, started, stopped or restarted one at a time, and a rescan.
- **Kicks, announcements and messages**, from Online, a profile or the live map; announcements and messages are events for your resources.
- **Ban templates**, and active bans whose reason and end can be edited, each edit kept.
- **Allowlist** and **maintenance mode**, which holds through restarts and can rename the server in FiveM's list.
- **Stops that wait for your resources**, through `holdShutdown` and `releaseShutdown`.
- **Entities**: the server's vehicles, peds and objects, on a page and on the live map, deleted a hundred at a time.
- **Live map** over Rockstar's map of GTA V, with trails of the last five minutes.
- **Server tools**: cfg check, heavy assets and missing files beside duplicate archetypes.
- **Debug**, off by default: events, state bag writes and HTTP requests counted per resource.
- **Documentation** page drawn from the contract, a rail grouped under Players, Server, Insights and Maintenance, and a search on Ctrl K.
- Contract version 7. Seven new migrations.

## 0.1.0-rc.5

Released 2026-11-09, for Windows only.

- **Bans**, checked on `playerConnecting`, with the owner's refusal message; a player banned while playing is dropped.
- **Live map** of the connected players over the owner's image.
- **Updates from the panel**: a stable release is installed in one click, verified against signed checksums, with a way back if it does not start.
- **FXServer's convars** suggested in the launch settings, read from the FiveM sources.
- **Server setup** on a screen of its own, with a step rail.
- A new mark, and fixes for Windows 11 build 26300's listening sockets.
- Contract version 4. One new migration.

## 0.1.0-rc.4

Released 2026-11-03, for Windows and Linux.

- A three-column panel with who plays now on the right, and one Settings page.
- **Statistics**: a timeline of players, frame time, CPU and memory, and insights from weeks of data.
- **Database backups** of MariaDB or MySQL, to a folder, SFTP or S3.
- **Features you can turn off**, and keep off from `observer.toml`.
- **Player labels** from your resources (contract version 3), and a bridge whose name is drawn at each start.

## 0.1.0-rc.3

Released 2026-11-01, for Windows and Linux.

- **File access over SFTP**, with SSH keys and allow and deny rules.
- **Players**: sessions, profiles, play time and the txAdmin import.
- **Player drops**: why players leave, per 100 player-hours.
- **File changes** from one start to the next.
- **Server tools**: duplicate archetypes, found and fixed without a GTA V install.
- **Hang detection** with a delay the owner sets, 6 minutes by default.

## 0.1.0-rc.1

Released 2026-10-31, for Windows and Linux. The first pre-release: accounts, permissions and the audit log; FXServer's supervision, console and recovery; verified builds with probation and rollback; statistics; scheduled restarts and the integration contract; diagnostics; the server setup; HTTPS behind a proxy.
