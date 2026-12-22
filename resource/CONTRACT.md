# Integration contract

Observer never shows anything to players, but for what the owner writes: the refusal messages, one
for bans, one for maintenance mode, one for the allowlist, the kick message, and the name the server
takes in FiveM's server list during maintenance. It tells your resources what is about to happen to
the server, with data and no text of its own, and your resources decide what players see, what gets
saved and when. This page is that contract: the server events Observer raises, what they carry, what
your resources can read of the server's state at any time, how they hold a stop until they have
saved, what they can tell Observer about players, how they write to the panel's log channels, how
bans, maintenance mode and the allowlist keep players out, how the staff's kicks, announcements and
messages reach your resources, what changed in the server folder over SFTP, and what you can rely
on.

## The bridge

The bridge is a server-side resource that Observer writes into the build's `system_resources` folder
before every start of FXServer, and ensures before your cfg runs. Observer overwrites any change made
to it. It reports the server's health to Observer, turns Observer's commands into server events, drops
the players the staff kicks, and refuses the players Observer keeps out: banned ones, everyone but a
short list during maintenance, and those the staff has not approved while the allowlist is on. While
someone has the panel's live map open, it also reads where each player stands,
from OneSync, every 1 to 5 seconds, and reports it to Observer; it raises no event for it and stops
within 30 seconds after the last one closes the map. In the same way, while someone looks at the
server's entities in the panel, it lists the vehicles, peds and objects OneSync knows, every 5 to 60
seconds, a millisecond of the main thread at a time, and deletes the ones the staff picks there: never
a player's own ped, a vehicle a player sits in or a train. It raises no event for either. It has no
client script and no UI.

Its name changes with every start of FXServer: Observer draws it at random, so that no script can
target the bridge by a name known in advance. Read it from the `observer_bridge` convar, which
Observer sets on FXServer's command line with `+set`: a server convar, never sent to clients and
never listed in `/info.json`. Do not ensure the bridge yourself, and never write its name into a cfg
or a script: the next start gives it another.

```lua
local bridge = GetConvar('observer_bridge', '') -- empty when Observer did not start the server
```

## Version

This is contract version **11**.

```lua
local version = exports[GetConvar('observer_bridge', '')]:getContractVersion() -- 11
```

Within a version, fields and `reason` values are only ever added. Ignore fields you do not know, and
treat a `reason` you do not know as the closest one you do (`stop` for `observer:shuttingDown`), and
a `cause` you do not know as a refusal you have no details for. A field renamed or removed, or a
change of meaning, is a new version. So is a new export of the
bridge, so that a resource can check for it before calling it.

Version 11 added the server's state, which the bridge keeps for your resources to read:
`getServerState`, `getNextRestart`, `getMaintenance`, `getAllowlist` and `observer:stateChanged`. It
also added `observer:filesChanged`, for what changed in the server folder over SFTP. A resource that
calls none of them sees nothing new. The reason of a restart, `message`, came later within version
11: it is nil from an Observer older than that.
Version 10 gave the log channels' lines a level, a second player and what each player is to the
line (`level`, `target`, and a player as `{ id = , label = }`), took fields in Discord's form
(`{ name = , value = }`), and raised each resource's budget to 50 lines a second. A call written for
version 8 or 9 works as it did.
Version 9 changed whom a kick, the drop of a banned player and a direct message reach: the player
under the server id the staff saw, while they still hold the licence the staff saw. FiveM for GTAV
Enhanced gives a server id to the next player as soon as one leaves. `observer:directMessage`
carries that licence in `license`.
Version 8 added the log channels: `log`. A resource that never calls it sees nothing new.
Version 7 added holding a stop: `holdShutdown` and `releaseShutdown`, and `maxDelayMs` in
`observer:shuttingDown`. A resource that never calls them sees a stop as it was before.
Version 6 added the allowlist and maintenance mode, with `observer:maintenance`, and changed what
`observer:playerRefused` means: it is raised for every player refused at connection, says what
refused them in `cause`, and carries `ban`, `reason`, `endsAt` and `by` for a ban only.
Version 5 added what the staff does to connected players: the bridge drops the players the staff
kicks, with the kick message the owner wrote, and raises `observer:playerKicked`,
`observer:announcement` and `observer:directMessage`; with txAdmin's events, it also tells of each
ban made or lifted.
Version 4 added bans: the bridge holds every connecting player until Observer checks them, refuses a
banned one, drops a connected player when they are banned, and raises `observer:playerRefused` and
`observer:playerBanned`. Version 3 added the player labels: `setPlayerLabel` and `clearPlayerLabel`. Version 2 changed how a
resource finds the bridge: version 1 named it `observer`, version 2 draws its name at each start and
gives it in `observer_bridge`. The events and their payloads did not change.

## Events

Every event is a server event raised with `TriggerEvent`, with one table as its argument. Times are
integer Unix milliseconds, UTC. `by` is the username of whoever acted in the panel, `observer`
for what Observer does by itself, or `local` for someone at the host's own status window (Windows),
who signs in to nothing. No account can take either name.

| Event | When |
|---|---|
| `observer:restartScheduled` | At each warning before a restart, and at once for the nearest warning when a restart is planned or moved inside the warning window. |
| `observer:restartSkipped` | A restart announced since this start of FXServer will not happen. |
| `observer:restartRescheduled` | A restart announced since this start of FXServer moved to another time. |
| `observer:shuttingDown` | FXServer is about to quit: save now. See [Holding a stop](#holding-a-stop). |
| `observer:startChanges` | Once per start of FXServer, when its files are hashed: what changed since the start before. |
| `observer:playerRefused` | A connecting player was refused, by a ban, by maintenance mode or by the allowlist. See [Bans](#bans), [Maintenance mode](#maintenance-mode) and [Allowlist](#allowlist). |
| `observer:playerBanned` | A ban is about to drop a connected player. See [Bans](#bans). |
| `observer:playerKicked` | The staff kicked a connected player, who is dropped next. See [Kicks](#kicks). |
| `observer:announcement` | The staff wrote an announcement for the whole server. See [Announcements and messages](#announcements-and-messages). |
| `observer:directMessage` | The staff wrote a message for one connected player. See [Announcements and messages](#announcements-and-messages). |
| `observer:maintenance` | Maintenance mode was turned on or off, and once more at each start of FXServer while it is on. See [Maintenance mode](#maintenance-mode). |
| `observer:stateChanged` | The server's state the bridge keeps moved: once the server is online, then at each change. See [Server state](#server-state). |
| `observer:filesChanged` | Someone changed the server folder over SFTP: a few seconds of one login's changes at a time. |

### `observer:restartScheduled`

| Field | Type | Meaning |
|---|---|---|
| `at` | integer | When the restart happens. |
| `secondsRemaining` | integer | Seconds left until `at`, rounded to the nearest second. Equal to the warning's minutes × 60 when sent on time; the real time left after a wake from sleep or a restart planned a few minutes ahead. |
| `reason` | string | `schedule` for the server's restart schedule, `oneOff` for a single restart someone planned. |
| `message` | string, or nil | Why the single restart happens, in the staff's words, on one line of 200 characters at most. Nil when nobody gave a reason, and for a restart of the schedule. |

The warnings are the schedule's (30, 15, 10, 5, 4, 3, 2 and 1 minutes by default), and the owner can
change them.

### `observer:restartSkipped`

| Field | Type | Meaning |
|---|---|---|
| `at` | integer | The restart that will not happen, as announced. |
| `by` | string | Who skipped it, cancelled it or changed the schedule; `observer` when Observer could not make it. |
| `reason` | string | The source of the skipped restart: `schedule` or `oneOff`. |

### `observer:restartRescheduled`

| Field | Type | Meaning |
|---|---|---|
| `at` | integer | When the restart happens now. |
| `previousAt` | integer | The time announced before. |
| `by` | string | Who delayed it, planned a single restart before it or in its place, or restored a skipped restart that now comes first. |
| `reason` | string | The source of the restart at `at`: `schedule` or `oneOff`. |
| `message` | string, or nil | Why the single restart at `at` happens, in the staff's words, on one line of 200 characters at most. Nil when nobody gave a reason, and for a restart of the schedule. |

An `observer:restartScheduled` for the new time follows at once when it is already inside the warning
window.

### `observer:shuttingDown`

| Field | Type | Meaning |
|---|---|---|
| `delayMs` | integer | Milliseconds until Observer sends `quit` when no resource holds the stop (5,000 by default, 0 when Windows closes Observer's console). |
| `maxDelayMs` | integer | Milliseconds until Observer sends `quit` whoever still holds the stop: the owner's limit, 60,000 by default. Never less than `delayMs`, and equal to it when nothing can hold this stop. |
| `reason` | string | `stop`, `restart` (asked in the panel or the host's window), `scheduled` (the schedule or a single restart someone planned), or `shutdown` (Observer itself is stopping). |
| `by` | string | Who asked, `local`, or `observer`. |
| `message` | string, or nil | Why, for a single restart someone gave a reason: the text of its warnings. Nil for any other stop. |

### `observer:startChanges`

Raised once per start of FXServer, after the server is online and Observer has read the files that
changed, even when nothing did. The owner can turn it off.

| Field | Type | Meaning |
|---|---|---|
| `at` | integer | When this start's snapshot was taken. |
| `previousAt` | integer, or nil | When the start it compares with was taken; nil for a baseline. |
| `baseline` | boolean | The first snapshot of the server, which compares with nothing: no resource is listed. |
| `build` | table, or nil | `{ from, to }`: the FXServer builds, when it changed. |
| `gameBuild` | table, or nil | `{ from, to }`: the enforced game builds, when it changed. |
| `counts` | table | `added`, `removed`, `updated` (files and version changed), `sameVersion` (files changed, version did not), `renamed`, `moved` (another category), `didNotStart` (started last time, not this time), `pending` (files not all read yet, left out of `resources`). |
| `resources` | array | One table per resource: `name`, `change` (`added`, `removed`, `updated`, `sameVersion`, `renamed`, `moved` or `didNotStart`), `from` and `to` (the manifest's versions, when it has them), `fromHidden` and `toHidden` (true when a version was left out, see below). Added first, then updated, then changed under the same version, then the rest. |
| `skipped` | integer | Resources left out because of their name. |
| `truncated` | boolean | Resources left out to keep the event within what the console takes: the panel lists them all. |

Every name and version in the event is safe to put in a console command: a name that is not 1 to 64
letters, digits, `_`, `.` or `-` is counted in `skipped` and never listed, and a version that is not 1
to 32 of those or `+` and `~` is left out, with `fromHidden` or `toHidden` set. Manifests are written
by third parties. Nothing else of a file's name or contents is ever sent.

### `observer:filesChanged`

Raised once someone who reaches the server folder over SFTP, a person or a pipeline, has committed
changes to it: an upload, a rename or a deletion of a file, a folder made, removed or moved. The
changes of one login go out together, once it has committed nothing for 3 seconds, 15 seconds after
the first of them at the latest, or once it has made 1,000. A deploy that runs longer raises several.
Observer restarts nothing: what your resources do with the event is theirs to decide.

| Field | Type | Meaning |
|---|---|---|
| `server` | string | The server's id in Observer, as `default`. |
| `by` | string | Who changed the files: an account's username, or `+` and a pipeline's name. |
| `since` | integer | When the first change of the event was committed. |
| `at` | integer | When the last one was. |
| `resources` | array | The resources whose folder a change reached, by name, sorted: the folder below `resources`, past the folders named in brackets, which FXServer reads as categories. A folder FXServer does not take for a resource (`node_modules`, `.git`, `cache`...) is left out; a folder with no manifest is listed all the same. |
| `changes` | array | One table per change, in order: `path`, from the server folder with `/` (`resources/[ox]/ox_inventory/client.lua`), `change` (`written`, `renamed`, `deleted`, `folderCreated`, `folderRemoved` or `folderMoved`), and `to`, where a rename or a move led. A change made twice in a row is listed once. |
| `counts` | table | Every change, listed or not: `written`, `renamed`, `deleted`, `folderCreated`, `folderRemoved`, `folderMoved`. |
| `skipped` | integer | Paths and resources left out, see below. |
| `truncated` | boolean | Changes or resources left out to keep the event within what the console takes: every resource is listed before any change. |

Every name in `resources` is safe to put in a console command, as in `observer:startChanges`: a name
that is not 1 to 64 letters, digits, `_`, `.` or `-` is counted in `skipped`. A path holding a control,
bidirectional or invisible character, or longer than 256 characters, is counted in `skipped` too and
never listed. The event carries no file's contents, no address and no key.

## Ordering and delivery

- Observer is the only writer, so the events of one run of FXServer arrive in the order they were
  raised.
- Nothing is queued for a server that is still starting, and nothing is replayed to the next run. A
  resource restarted in the middle of a run has missed what came before: rely on `at`, not on having
  seen every warning.
- For one `at`, at most one `observer:restartScheduled` per warning, with `secondsRemaining`
  decreasing. After a sleep or a clock change, only the nearest warning goes out, never several at
  once.
- `observer:restartSkipped` and `observer:restartRescheduled` only name an `at` announced in the same
  run. Should that restart come back (restored, or the schedule turned on again), it is announced
  again, from its nearest warning.
- A restart that happens is always preceded by `observer:shuttingDown`, and no `observer:restart*`
  event follows it. A second `observer:shuttingDown` may follow when a stop, or Observer stopping,
  overtakes a restart: the latest one says what happens, and `delayMs` and `maxDelayMs` give what
  is left of the first one's.
- `quit` comes once `delayMs` has passed and no resource holds the stop, and at `maxDelayMs` at the
  latest. Nothing comes after `quit`.
- Delivery is best effort. A main loop that is stuck gets an event late, or never.
- `observer:startChanges` comes once a run, never for a run that ended before its files were read.
- An announced restart can also vanish without `observer:restartSkipped` when the server stops or
  crashes first: the run ends anyway.
- `observer:maintenance` says how things stand: the latest one of a run tells whether maintenance is
  on. A run that hears none started with maintenance off.
- `observer:stateChanged` comes once the server is online, then at each change: see
  [Server state](#server-state). Observer tells the bridge a fraction of a second after a change,
  so an event of the same change, such as `observer:restartRescheduled`, may come while the exports
  still give the state before it: in its handler, read the event's own fields. The bridge takes
  `observer:shuttingDown` and `observer:maintenance` into the state before it raises them.
- `observer:filesChanged` comes a few seconds after the changes it tells. One that would go out
  while the server is stopped or still starting is never raised, nor kept for later.

## Server state

The bridge keeps what Observer knows of the server for your resources to read at any time: whether it
is online, its next restart, maintenance mode and the allowlist. Observer tells the bridge the whole
state once the server is online, then again at each change; your resources never wait on Observer
when they read it.

```lua
local bridge = GetConvar('observer_bridge', '')

local server = exports[bridge]:getServerState()
if server then -- false until Observer has told the bridge
    local restart = exports[bridge]:getNextRestart()
    local maintenance = exports[bridge]:getMaintenance()
    local allowlist = exports[bridge]:getAllowlist()
    if restart then
        print(('restart in %d seconds'):format(restart.secondsRemaining))
    end
end

AddEventHandler('observer:stateChanged', function(state)
    -- state.changed names the parts that moved: server, nextRestart,
    -- maintenance or allowlist, each in state as the exports give it
end)
```

| Export | Returns |
|---|---|
| `getServerState()` | The server, as `server` below. |
| `getNextRestart()` | The restart that comes next, as `nextRestart` below, or nil when none is planned. |
| `getMaintenance()` | Maintenance mode, as `maintenance` below. |
| `getAllowlist()` | The allowlist, as `allowlist` below. |

- Until Observer has told the bridge, as the server starts, each export returns `false` and
  `'unknown'`, as the bridge's other exports refuse: `getNextRestart()` returns nil only when no
  restart is planned. A resource the cfg starts reads nothing yet: the first
  `observer:stateChanged` brings the state, once the server is online. One started later reads it
  at once.
- Each call returns a table of its own: change it as you like.
- Should someone stop or restart the bridge itself, the new one holds nothing until Observer tells it
  again, which it does as soon as the bridge is ready.

`server`:

| Field | Type | Meaning |
|---|---|---|
| `state` | string | `online`; `degraded` when Observer sees the server answer badly, `problems` saying how; `stopping` from `observer:shuttingDown` on, its handlers included. |
| `since` | integer | When the server took that state. |
| `startedAt` | integer | When this run of FXServer was started. |
| `problems` | array, or nil | While `degraded`: `httpLate` (FXServer's HTTP endpoint answers late, or not at all), `heartbeatLate` (the bridge's heartbeat is late: the main thread is slow), `mainThreadStalled` (the main thread made no tick between two reads), `probeUnauthorized` (FXServer refuses Observer's reads: something changed their credentials) or `watchdogBark` (FXServer's watchdog reported a stuck thread). |

`nextRestart`:

| Field | Type | Meaning |
|---|---|---|
| `at` | integer | When the restart happens. |
| `secondsRemaining` | integer | Whole seconds left until `at` when the bridge answered, 0 once it has passed. |
| `reason` | string | `schedule` for the server's restart schedule, `oneOff` for a single restart someone planned. |
| `warnings` | array | The minutes before `at` at which `observer:restartScheduled` goes out, largest first. |
| `by` | string, or nil | Who planned the single restart, or delayed the schedule's. |
| `delayedFrom` | integer, or nil | The schedule's own time, for a restart someone delayed. |
| `message` | string, or nil | Why the single restart happens, in the staff's words. |

A restart of the schedule can still be skipped when it comes, while nobody plays, if the owner asked
for it: `observer:restartSkipped` then says so, and `nextRestart` moves to the next one.

`maintenance`:

| Field | Type | Meaning |
|---|---|---|
| `on` | boolean | Whether the server is closed for maintenance. |
| `at` | integer, or nil | When it was turned on; nil while it is off. |
| `by` | string, or nil | Who turned it on; nil while it is off. |

`allowlist`:

| Field | Type | Meaning |
|---|---|---|
| `on` | boolean | Whether only the players the staff approved get in. |

### `observer:stateChanged`

Raised by the bridge when the state it keeps moved: when Observer first tells it, once the server is
online, then whenever a part of it changes. It comes right after `observer:shuttingDown`, which makes
the server `stopping`, and right after an `observer:maintenance` that changed maintenance. It
carries the whole state, as the exports give it.

| Field | Type | Meaning |
|---|---|---|
| `changed` | array | The parts that moved, among `server`, `nextRestart`, `maintenance` and `allowlist`: all four the first time. |
| `server` | table | As `getServerState()` gives it. |
| `nextRestart` | table, or nil | As `getNextRestart()` gives it. |
| `maintenance` | table | As `getMaintenance()` gives it. |
| `allowlist` | table | As `getAllowlist()` gives it. |

Rely on `nextRestart.at` rather than on the warnings: a resource restarted in the middle of a run
reads it at once, where it heard none of the warnings before.

## Holding a stop

A resource that saves when the server stops can hold the stop until it has saved. Ask once, as your
resource starts, and release each stop once your saves are done:

```lua
local bridge = GetConvar('observer_bridge', '')
exports[bridge]:holdShutdown()

AddEventHandler('observer:shuttingDown', function(payload)
    -- your saves go here; they may wait on your database
    exports[bridge]:releaseShutdown()
end)
```

From `holdShutdown()` on, every stop Observer announces waits for your resource: Observer sends
`quit` once `delayMs` has passed and every resource that holds the stop has released it. A resource
that never asks changes nothing: without one, `quit` comes after `delayMs`, as it did before
version 7.

- The wait has a limit, which the owner sets in the panel: 60 seconds by default, from 5 seconds to
  10 minutes. `maxDelayMs` gives it. Past it Observer sends `quit` anyway, and names the resources
  that had not released the stop in the console and the audit log. While it waits, the panel names
  them too, and whoever may stop the server there can have FXServer quit without waiting for them:
  `delayMs` still runs to its end.
- Both exports return `true`, or `false` and why. `holdShutdown`: `tooMany` (64 resources hold the
  stop already) or `invalid` (not called by a resource). `releaseShutdown`: `notStopping` (no stop
  is under way: the hold stays) or `notHeld` (your resource does not hold the stop).
- Release in every case, a failed save included: a resource that never releases costs every stop
  the whole limit, and is named for it.
- A hold lasts until your resource stops. Started again, it asks again as it starts. A resource
  that stops during a stop is no longer waited for.
- `holdShutdown()` called once a stop is under way counts as well, as long as it comes before
  `quit`. Ask as your resource starts all the same: the stop is then held from its first instant,
  even on a server too busy to run your handler within `delayMs`.
- The bridge keeps the holds. Should someone stop or restart the bridge itself, they are gone until
  each resource asks again.

What waits for the resources that hold a stop, and what does not:

| What ends the run | Does it wait? |
|---|---|
| A stop or a restart, from the panel or the host's window | Yes. |
| A restart of the schedule, a single restart someone planned | Yes. The restart's time is when `observer:shuttingDown` is raised; FXServer is back that much later. |
| Observer installing its own update, a build of FXServer applied by a restart, a return to the last healthy build | Yes: each is a stop or a restart like any other. |
| Observer stopped by Ctrl+C, a signal or its service | Yes. Under systemd, Observer asks for the time it waits, which takes systemd 236 or later; anything else that stops Observer sets its own limit. |
| A second stop that overtakes the first | It is still the same stop: a release already given stands, and the limit counts from the first event. |
| Windows closing Observer's console, logging off or shutting down | No: Windows ends Observer within seconds. `delayMs` and `maxDelayMs` are 0, and a wait under way is cut short. |
| A crash, or a server that stopped responding | No: no event is raised, and there is no one to wait for. Save as you go, not only at the stop. |
| `quit` typed in the console | No: FXServer quits at once. |
| A stop while FXServer is still starting | No: the bridge has not reported yet, and nothing is raised. |

A server whose main loop is stuck when the stop begins runs no handler. The resources that hold the
stop are then waited for until the limit, FXServer is told to quit, and 15 seconds later its
processes are killed.

The backup Observer makes of the game's database before a restart runs once FXServer has exited: it
holds what your resource saved before it released the stop, and may miss what a resource cut off at
the limit was still saving.

## Player labels

Your resources can give each connected player a label, which Observer's panel shows beside their
FiveM name: a roleplay character's name, an id of your own. Players never see it.

```lua
local bridge = GetConvar('observer_bridge', '')
local ok, refused = exports[bridge]:setPlayerLabel(source, { name = 'John Doe', id = 'CHAR-1234' })
exports[bridge]:clearPlayerLabel(source)
```

| Field | Type | Meaning |
|---|---|---|
| `name` | string, or nil | What the player is called on your server, up to 64 characters. |
| `id` | string, or nil | An id of your own, up to 32 characters. |

- Give at least one of the two. Each call replaces the whole label. Spaces around a text are dropped,
  and a blank text counts as nil.
- Both exports return `true`, or `false` and why: `notConnected` (no such player; call it once the
  player has joined, from `playerJoining` on), `invalid` (not a table, a field that is not a string,
  or neither field), `tooLong`.
- A label lasts as long as the player's session: it goes when they leave or the server stops, and
  nothing gives it back at the next start. Give it again when they join again.
- The bridge sends labels to Observer once a second, the latest of each player: setting one in a
  loop sends no more than that.
- Observer notes which resource gave a label, and the panel shows it.

What Observer does with a label:

- It is display data. Observer never compares it with anything and never uses it to find, link,
  merge or rename a player: who a player is stays what FXServer confirms, their licence.
- Control characters, bidirectional overrides and invisible characters are removed, and the lengths
  are checked again. A field past its length is left out.
- The panel shows a label only once the player's identity is confirmed. Observer keeps each label a
  player had on their profile, with when it was first and last given, as long as it keeps their
  names. The Players page finds a player by the start of a label's name, or by a label's whole id,
  in any case.

## Log channels

Your resources can write lines to the panel's log channels, where the staff reads them live and
searches them later, in place of the channels of a Discord server fed by webhooks. Players never see
them.

```lua
local bridge = GetConvar('observer_bridge', '')
local ok, refused = exports[bridge]:log('bank', 'Deposit', {
    player = source,
    fields = { { 'Amount', 500 }, { 'Account', 'main' } },
})

exports[bridge]:log('deaths', 'Killed in a shootout', {
    level = 'warning',
    player = { id = killer, label = 'Killer' },
    target = { id = victim, label = 'Victim' },
    fields = { { name = 'Weapon', value = 'WEAPON_PISTOL', inline = true } },
})
```

| Argument | Type | Meaning |
|---|---|---|
| `channel` | string | The channel's name: lowercase letters, digits, `-` and `_`, starting with a letter or a digit, up to 32 characters. A channel exists from its first line. |
| `text` | string, number, or nil | The line, up to 2000 characters, line breaks kept. |
| `options.fields` | table, or nil | Up to 24 fields, each a name of up to 64 characters and a value of up to 1024: an array of `{ name, value }` pairs or of Discord's `{ name = , value = , inline = }` (`inline` is not used), kept in that order, or a table by name, sorted by name. Values may be strings, numbers or booleans. |
| `options.level` | string, or nil | How much the line matters: `info` (the default), `success`, `warning` or `error`. The panel shows it in a word and an icon, and the staff can look for the lines at least as serious. |
| `options.player` | number, string, table, or nil | The player the line is about: a server id, or a licence (`license:` and hexadecimal digits) for a player who is not connected. As a table, `{ id = , label = }` or `{ license = , label = }`, where `label` (up to 32 characters) says what they are to the line: `Staff`, `Suspect`, `Buyer`. |
| `options.target` | number, string, table, or nil | A second player the line is about, as `player`: who was killed, whose car was searched. |
| `options.private` | boolean, or nil | Only the staff who see the private channels read this line, whatever its channel. |

- Give a text, fields, or both. Spaces around a text are dropped; a text or a value past its length
  is cut, never refused. Past 24 fields, the others are left out.
- The export returns `true`, or `false` and why: `invalid` (a channel that is not a name, a type
  that is not one above, nothing to write), `tooFast`.
- Each resource writes 50 lines a second, and 250 at once; past that, its lines are dropped and
  counted, and the export returns `tooFast`. The bridge sends the lines to Observer four times a
  second.
- For a connected player's server id, the player's or the target's, the bridge adds their licence
  and FiveM name, as FXServer gives them then; the panel links the line to the player's profile. A
  server id nobody holds is kept as it is.
- Observer notes which resource wrote each line, and the panel shows it.

What Observer does with a line:

- It checks the limits again, and removes control characters but line breaks. A line to a channel
  that is not a name is dropped.
- It keeps the line for as long as the owner says, 30 days by default, or as long as its channel
  says, from 3 days to 2 years. It finds the line by the start of any of its words, in its text,
  fields, player, target and resource, in any case and without accents. Looking for a player finds
  the lines where they are the player or the target.
- A level Observer does not know reads as `info`.
- The owner can make whole channels private in the panel, or give a channel to some roles: only the
  accounts holding one of them read it, and the owner. Observer writes its own channels beside
  yours, under names your resources cannot take (they hold a `.`): connections, bans, kicks,
  announcements and messages, console commands, the server's starts and crashes, and the staff's
  actions.
- The owner's alert rules read each line as it comes: a rule that matches tells the staff who read
  the line in their panel, and can note it on the Findings page.
- Forgetting a player in the panel deletes every line about them.

### Moving from Discord webhooks

Each webhook a resource posts to becomes a channel, and each post one call to `log`. Nothing leaves
the server: no URL to keep secret, no rate limit of Discord's, no message lost to a `429`.

| What the webhook sent | What `log` takes |
|---|---|
| The webhook's URL | `channel`: one name per webhook, as `bank` or `anticheat` |
| `content`, or the embed's `title` | `text` |
| The embed's `description` | more `text`, after a line break |
| The embed's `color` | `level`: red reads as `error`, orange and yellow as `warning`, green as `success`, any other as `info` |
| The embed's `fields` | `fields`, as they are: `{ name = , value = , inline = }` |
| A player written into a field: their id, name, Discord mention | `player = { id = source, label = 'Staff' }`: the panel links the line to their profile and finds it by their name or licence |
| A second player: the victim, the account searched | `target = { id = targetSource, label = 'Victim' }` |
| The embed's `image` | a field holding its address |
| The footer's time | nothing: Observer times each line |
| `username`, `avatar_url` | nothing: Observer notes the resource that wrote the line |
| A webhook to a Discord server the staff does not read | `private = true`, or the channel given to some roles in the panel |

A helper that posted embeds to Discord:

```lua
local function sendToDiscord(webhook, title, color, fields)
    PerformHttpRequest(webhook, function() end, 'POST', json.encode({
        username = 'Server',
        embeds = { { title = title, color = color, fields = fields } },
    }), { ['Content-Type'] = 'application/json' })
end

sendToDiscord(WEBHOOKS.bank, 'Transfer', 3066993, {
    { name = 'From', value = GetPlayerName(source), inline = true },
    { name = 'To', value = GetPlayerName(receiver), inline = true },
    { name = 'Amount', value = '$' .. amount, inline = true },
})
```

writes to the panel instead:

```lua
-- Discord's colours, as levels: any other reads as info.
local LEVELS = { [15158332] = 'error', [15105570] = 'warning', [16776960] = 'warning', [3066993] = 'success' }

local function log(channel, title, color, fields, player, target)
    local bridge = GetConvar('observer_bridge', '')
    if bridge == '' then
        return -- Observer did not start this server
    end
    local ok, refused = exports[bridge]:log(channel, title, {
        level = LEVELS[color] or 'info',
        fields = fields,
        player = player,
        target = target,
    })
    if not ok then
        print(('log to %s refused: %s'):format(channel, refused))
    end
end

log('bank', 'Transfer', 3066993, {
    { name = 'Amount', value = '$' .. amount, inline = true },
}, { id = source, label = 'Sender' }, { id = receiver, label = 'Receiver' })
```

- Change the helper, not each call: a resource that sends every webhook through one function moves at
  once. Keep both for a while if you like, and remove the webhook once the panel shows what you need.
- A value must be a string, a number or a boolean: encode a table with `json.encode` first, or the
  export refuses the line as `invalid`.
- A text, a field's name or its value past its length is cut, never refused: Discord's limits (256
  for a title, 1024 for a field) fit within them.
- Write one line per event. A webhook that gathered lines and sent them every 30 seconds to stay
  under Discord's rate limit can write each line as it comes: 50 a second per resource.
- Before contract 10, the bridge ignores `level` and `target` and refuses Discord's form of fields.
  A resource that may run on an older Observer checks first:

```lua
local bridge = GetConvar('observer_bridge', '')
local modern = bridge ~= '' and exports[bridge]:getContractVersion() >= 10
```

- Observer has no message edited in place, as a board a webhook edits every few seconds, and does
  not post to a Discord server the players read: those stay webhooks.

A resource that already logs to several services, as lb-phone does with `Config.Logs.Service`, takes
one more branch in its log function, and the service's name in its config
(`Config.Logs.Service = 'observer-logs'`):

```lua
elseif Config.Logs.Service == 'observer-logs' then
    local fields = {}
    if type(metadata) == 'table' then
        for name, value in pairs(metadata) do
            fields[#fields + 1] = { name, type(value) == 'table' and json.encode(value) or value }
        end
    elseif metadata then
        fields[1] = { 'Details', metadata }
    end
    exports[GetConvar('observer_bridge', '')]:log('phone-' .. action:lower(), title, {
        level = level, -- info, success, warning or error, as lb-phone names them
        player = source,
        fields = fields,
    })
```

## Bans

The staff bans players in Observer's panel. A ban holds the player's licence, their other
identifiers and their hardware tokens, for a time or for good. The bridge enforces it:

- On `playerConnecting`, the bridge defers the connection and asks Observer. Observer answers within
  milliseconds. Your own `playerConnecting` handlers run as they do without Observer: the player
  gets in once every handler is done.
- A banned player is refused with the refusal message the owner wrote in the panel, which can name
  the reason, when the ban ends and its code.
- Without an answer within 5 seconds, the player gets in. Observer checks every player again once
  they joined, and drops a banned one with the same message.
- When the staff bans a connected player, the bridge drops them at once with that message, unless
  they left and another player holds their server id by then.

The bridge raises one event for each, for your logs or your staff's channel. Players have already
been refused, or are about to be dropped: nothing a resource does changes it.

### `observer:playerRefused`

Raised for every player refused at connection, whatever refused them: `cause` says what, and which
of the other fields come with it.

| Field | Type | Meaning |
|---|---|---|
| `cause` | string | What refused the player: `ban`, `maintenance` or `allowlist`. |
| `name` | string, or nil | The player's name, as FiveM gives it. |
| `license` | string, or nil | The player's licence, `license:` and 40 hex digits. |
| `ban` | string | For a ban: its code, `K7QM-2XPA`, which the player can quote to appeal. |
| `reason` | string | For a ban: the reason the staff gave. |
| `endsAt` | integer, or nil | For a ban: when it ends; nil for a permanent ban. |
| `by` | string | For a ban: who banned the player. |
| `request` | string, or nil | For the allowlist: the ID of the player's request, `7KQ-2XP`, which they quote to the staff; nil for a player who shows no licence. |

### `observer:playerBanned`

| Field | Type | Meaning |
|---|---|---|
| `player` | integer | The player's server id, dropped right after the event. |
| `ban` | string | The ban's code. |
| `reason` | string | The reason the staff gave. |
| `endsAt` | integer, or nil | When the ban ends; nil for a permanent ban. |
| `by` | string | Who banned the player. |
| `name` | string, or nil | The player's name. |
| `license` | string, or nil | The player's licence. |

## Kicks

The staff kicks a connected player in Observer's panel, with a reason, or everyone at once. The
bridge drops them with the kick message the owner wrote in the panel, which can name the reason and
who kicked. A kick keeps no one out: the player can connect again at once. A kick of everyone drops
the players `GetPlayers()` lists: one who is still connecting is not among them.

The bridge kicks only the player the staff saw: one who left, and whose server id another player
holds since, is not kicked, and no event is raised for them. FiveM for GTAV Enhanced gives a server
id to the next player as soon as one leaves.

The bridge raises `observer:playerKicked` once for each player of a kick, then drops them. Every
player of the kick is still connected while the handlers run: read what you need of a player, their
name, their identifiers, your own data, before your handler returns. Nothing a resource does stops
the kick.

### `observer:playerKicked`

| Field | Type | Meaning |
|---|---|---|
| `player` | integer | The player's server id, dropped once the events of the kick are raised. |
| `reason` | string | The reason the staff gave. |
| `by` | string | Who kicked the player. |
| `cause` | string | `kick` when the staff kicked this player, `kickAll` when they kicked everyone. Treat a cause you do not know as `kick`. |

## Announcements and messages

The staff writes an announcement for the whole server, or a message for one connected player, in
Observer's panel. Observer shows players nothing of either: the bridge raises an event with the
text, and your resources show it, in the chat, as a notification, or the way your server speaks to
its players. Without a resource that handles the event, nobody reads the text.

### `observer:announcement`

| Field | Type | Meaning |
|---|---|---|
| `message` | string | The text, up to 400 characters, on one line or several. |
| `by` | string | Who wrote it. |

### `observer:directMessage`

| Field | Type | Meaning |
|---|---|---|
| `player` | integer | The server id of the player the message is for. They were connected when the staff sent it and may have left since. |
| `license` | string, or nil | The licence the staff saw under `player`. The bridge raises the event only while the player under `player` holds it. |
| `message` | string | The text, up to 400 characters, on one line or several. |
| `by` | string | Who wrote it. |

## Maintenance mode

The staff closes the server to players from the panel while they work on it, and opens it again. It
stays closed through restarts of FXServer and of Observer, until someone ends it:

- On `playerConnecting`, once no ban refuses them, every player is refused with the maintenance
  message, which the owner writes in the panel. The bridge raises `observer:playerRefused` with
  `cause = 'maintenance'`.
- The owner keeps a list of players who still get in, by licence. They get in whether the allowlist
  has them or not; a ban still refuses them.
- Without an answer within 5 seconds, the player gets in, as with bans. Observer drops no one for
  maintenance: turning it on leaves the connected players in until they leave.
- The owner can give the server another name for FiveM's server list while maintenance is on. The
  bridge then sets `sv_hostname`, and `sv_projectName` when the server has one, to that name, and
  gives both their own value back when maintenance ends. A resource that reads either convar in
  the meantime reads the maintenance name. The bridge keeps what they held in server convars of its
  own, `observer_name_kept`, `observer_name_hostname` and `observer_name_project`: leave them
  alone.

### `observer:maintenance`

Raised when someone turns maintenance on or off, and once more at each start of FXServer while it is
on, when the server is online: a resource started with the server hears how things stand.

| Field | Type | Meaning |
|---|---|---|
| `on` | boolean | Whether the server is closed for maintenance now. |
| `at` | integer | When it was turned on, or off. The same for every event of one maintenance. |
| `by` | string | Who turned it on, or off. |

## Allowlist

While the owner has the allowlist on, only the players the staff approved get in. Observer goes by
the licence alone:

- On `playerConnecting`, once no ban and no maintenance refuses them, a player whose licence is not
  approved is refused with the allowlist's message, which the owner writes in the panel. The bridge
  raises `observer:playerRefused` with `cause = 'allowlist'`.
- The refusal makes a request, which the message names by its ID. The staff approves or denies it
  in the panel. A player who tries again keeps their request and its ID; one who was denied makes a
  new request, under a new ID.
- The staff can approve a licence before its player ever connects.
- A player who shows no licence, as on a server with `sv_lan`, cannot be approved: they are refused
  and make no request.
- Without an answer within 5 seconds, the player gets in, as with bans. Observer drops no one for
  the allowlist: turning it on, or taking an approval back, leaves the connected players in until
  they leave.

## Security

The bridge raises these events, refuses players and drops them only for commands typed on the server
console, where only Observer writes, and never for a call from another resource. Listen with `AddEventHandler` only. Never
`RegisterNetEvent` these names: clients could then raise them.

The text of an announcement, a message or a restart's reason is what a member of the staff typed,
without control or invisible characters and nothing more: escape it for whatever shows it, as you
would a player's chat line.

Any server resource can give a label: the exports are for your resources, which can already do
anything on the server. Never call them with text a client sent you without checking it first.

Any server resource can write to the log channels, as itself: a line names the resource that wrote
it, and each resource has its own budget. Never write a client's text there without checking it
first, as with a label.

Any server resource can hold a stop, too. The owner's limit bounds what it can cost, and Observer
names every resource that holds one.

Any server resource can read the server's state. It holds nothing the events do not already carry:
the usernames of who planned a restart or turned maintenance on, and the reason of a restart.

A path in `observer:filesChanged` is what someone named a file or a folder, without control,
bidirectional or invisible characters and nothing more: escape it for whatever shows it. Only the
names in `resources` are safe in a console command.

The drawn name keeps away scripts written against a fixed name, and no resource can take it before
the bridge starts. It is no secret from the server's own resources: any of them can list the
resources, read `observer_bridge` and the bridge's files. Run only server resources you trust.

## txAdmin's events

Resources written for txAdmin can keep working: with **Send txAdmin's events too** checked in the
launch settings, the bridge also raises txAdmin's events, from the next start of FXServer. Each comes
right after Observer's own event, but for a ban's: txAdmin tells of a ban once, when it is made, and
so does the bridge, before the players the ban drops hear `observer:playerBanned`. A ban lifted
raises only txAdmin's event: Observer has none of its own for it. The `translatedMessage` of a
restart warning and the `message` of a shutdown carry the reason someone gave a single restart, as
they typed it, and are empty otherwise: Observer writes no text. A resource that shows that text
alone tells the players no time: for one of those, write the whole sentence as the reason.

| Observer's event | txAdmin's events, in order | Their payload |
|---|---|---|
| `observer:restartScheduled` | `txAdmin:events:scheduledRestart` | `secondsRemaining` rounded up to whole minutes, as txAdmin counts them (166 becomes 180), `translatedMessage` (`message`, or `''`) |
| `observer:restartSkipped` | `txAdmin:events:scheduledRestartSkipped`, then the deprecated `txAdmin:events:skippedNextScheduledRestart` | `secondsRemaining` (until `at`), `temporary` (true for `oneOff`), `author` (`by`); the deprecated one without `author` |
| `observer:restartRescheduled` | none | |
| `observer:shuttingDown` | `txAdmin:events:serverShuttingDown` | `delay` (`delayMs`), `author` (`by`), `message` (`''` when there is none) |
| `observer:playerKicked` | `txAdmin:events:playerKicked` | `target` (`player`), `author` (`by`), `reason`, `dropMessage` (what the player reads). For a kick of everyone, once, after the last player's event and with nobody connected too, with `target = -1`, as txAdmin does |
| `observer:announcement` | `txAdmin:events:announcement` | `message`, `author` (`by`) |
| `observer:directMessage` | `txAdmin:events:playerDirectMessage` | `target` (`player`), `author` (`by`), `message` |
| `observer:playerRefused` | none | |
| `observer:stateChanged` | none | |
| `observer:filesChanged` | none | |
| `observer:playerBanned` | `txAdmin:events:playerBanned` | Once for each ban made while the server runs, whether or not it drops anyone: `author` (`by`), `reason`, `actionId` (the ban's code), `expiration` (Unix seconds, `false` for a permanent ban), `durationInput` (`permanent`, or the length in txAdmin's units, as `2 hours`, `1 day`, `2 weeks` or `1 month`; in minutes when none of them holds it whole), `durationTranslated` (the same words, nil for a permanent ban: Observer translates nothing), `targetNetId` (the connected player the ban drops, nil for none; of several, the one the ban names, else the lowest id), `targetIds` (`kind:value`, the licence first), `targetHwids` (hardware tokens), `targetName` (`identifiers` for a ban that names no player), `kickMessage` (the refusal message, as a player the ban drops reads it). The console's line holds only so much: tokens are left out first, then identifiers, from the last |
| none: a ban lifted | `txAdmin:events:actionRevoked` | Once for each ban lifted while the server runs: `actionId` (the ban's code), `actionType` (always `ban`), `actionReason` (the ban's reason), `actionAuthor` (who banned), `playerName` (`false` for a ban that names no player), `playerIds` (`kind:value`, the licence first), `playerHwids` (hardware tokens), `revokedBy` (who lifted the ban). The console's line holds only so much: tokens are left out first, then identifiers, from the last |

txAdmin showed announcements and direct messages to players itself. Observer does not: a resource
written for txAdmin's events shows them, the events alone show nothing.

txAdmin has no way to hold a stop: a resource written for it gets `delay`, and saves within it.

## Clothing resources

A clothing resource Observer builds, from a project of the Clothing page, carries a script of its own,
`observer_clothing.lua`, so that your resources read what it streams from the resource itself rather
than from a copy that could drift. The same build writes the streamed files and the script, so what a
script reads is always what the players received. It is not part of the bridge: it has no contract
version, and its name is the resource's own, the one the project builds, such as `sensity_vestium`.

The script is a `shared_script`, so its exports answer on the server and on every client. They take
no argument and return tables built once, when the resource starts; treat them as read only.

| Export | Returns |
|---|---|
| `GetHiddenIndexes()` | the places a shop must not offer |
| `GetDump()` | every place the resource streams, garment by garment |
| `GetCollections()` | the collections the resource adds, one per sex and pack |

```lua
local clothing = 'sensity_vestium' -- the resource the clothing project builds
if GetResourceState(clothing) == 'started' then
    local hidden = exports[clothing]:GetHiddenIndexes()
    local dump = exports[clothing]:GetDump()
    local collections = exports[clothing]:GetCollections()
end
```

### `GetHiddenIndexes()`

Keyed by sex, `1` male and `2` female, then by the collection's DLC name, the `dlcName` of
`GetCollections()` (`mp_m_` or `mp_f_` and the collection), `''` for the base game, then
`components` or `props`, then the component id or the prop anchor id, then the drawable's index in
that collection, set to `true`:

```lua
{
    [1] = {
        ['mp_m_2024_01'] = {
            components = {
                [11] = { [4] = true, [9] = true },
            },
            props = {
                [0] = { [2] = true },
            },
        },
        [''] = { components = { [8] = { [15] = true } } },
    },
}
```

A place is hidden when it is a dummy holding a number for a garment to come, a place Rockstar keeps
for the consoles, a garment the project keeps out of the shops, or a base-game drawable that shows
nothing. It is the table Vestium writes into `clothes_hidden_indexes.lua`, keyed by numbers rather
than by the shop's sex enum.

### `GetDump()`

What the resource streams, as `clothes_dump.json` holds it:

- `dlcName`, the resource's DLC name;
- `packs`, each with `pack`, `collection`, `mode` (`addon` or `replace`) and `replaceTarget`, the
  collection a replace pack overwrites, or `nil`;
- `genders`, each with `gender` (`male` or `female`), `collection`, `dlcName`, then:
  - `components`, each with `slot` (`uppr`, `jbib`…), `componentId` and `drawables`, each with
    `index` in the collection, `kind` (`drawable`, `dummy` or `gen9`), `textures`, `skin` (`u` or
    `r`) and `gameName`, the streamed model's name, `nil` for a dummy;
  - `props`, each with `anchorId`, `slot`, `index`, `kind` and `textures`.

An index is the drawable's place in its collection, counted from 0, as the game's collection natives
take it: it stays the same when another pack grows.

### `GetCollections()`

One entry per sex and collection: `gender` (`male` or `female`), `collection`, the pack's name for
an addon pack and the replaced collection's short name (`2024_01`) for a replace pack, `dlcName`,
the same with `mp_m_` or `mp_f_` before it, and `pack`, the project's pack that fills it.

### When it changes

A new build changes the tables at the next start of the resource, never while it runs: Observer
swaps the built resource in before FXServer starts. A resource that caches them can read them again
when it sees `onResourceStart` for the clothing resource.

## Example

[`observer_example`](observer_example) finds the bridge and checks the contract version when it
starts, reads the server's state, prints each event to the server console with its fields, and marks
with short comments where a team plugs in its notifications, its cancellation notice, its saves and
what shows the staff's announcements and messages. It holds each stop for as long as its convar
`observer_example_save_ms` says, 0 by default, as a save would. Its console command
`observer_example_label` gives a player a label, or clears it, and `observer_example_log` writes a
line to a log channel, to try the panel's side. `observer_example_clothing <resource>` reads a
clothing resource's exports and counts its places. It shows
nothing to players. Copy what fits into your own resources rather than running it as is.
