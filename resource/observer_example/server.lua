-- Listens to the server events of Observer's integration contract (resource/CONTRACT.md) and prints
-- each one with its fields, reads the state Observer keeps in the bridge, holds each stop until its
-- saves are done, and from the console gives players labels for Observer's panel and writes lines
-- to its log channels. It shows nothing to players: the comments mark where your own notifications,
-- cancellation notices, saves, labels and the staff's announcements and messages would go.

-- The contract this resource was written for.
local CONTRACT_VERSION = 11

local function log(text)
    print(('[observer_example] %s'):format(text))
end

-- Numbers come from JSON: print whole ones without a decimal point.
local function show(value)
    if math.type(value) == 'float' and value == math.floor(value) then
        return ('%.0f'):format(value)
    end
    return tostring(value)
end

local function fields(payload, names)
    local parts = {}
    for _, name in ipairs(names) do
        parts[#parts + 1] = ('%s=%s'):format(name, show(payload[name]))
    end
    return table.concat(parts, ' ')
end

-- Prints the state Observer keeps in the bridge, part by part.
local function showState(state)
    local server = state.server
    if server then
        log('  server ' .. fields(server, { 'state', 'since', 'startedAt' }))
    end
    local restart = state.nextRestart
    if restart then
        log('  nextRestart ' .. fields(restart, { 'at', 'secondsRemaining', 'reason', 'by', 'delayedFrom',
            'message' }))
    else
        log('  nextRestart none')
    end
    if state.maintenance then
        log('  maintenance ' .. fields(state.maintenance, { 'on', 'at', 'by' }))
    end
    if state.allowlist then
        log('  allowlist ' .. fields(state.allowlist, { 'on' }))
    end
end

CreateThread(function()
    -- The bridge's name changes with every start of FXServer: Observer gives it in this convar.
    local bridge = GetConvar('observer_bridge', '')
    if bridge == '' or GetResourceState(bridge) ~= 'started' then
        log('^3the observer bridge is not running: is this server started by Observer?^7')
        return
    end
    local version = exports[bridge]:getContractVersion()
    if version ~= CONTRACT_VERSION then
        log(('^3Observer speaks contract %s, this resource was written for %d^7'):format(
            show(version), CONTRACT_VERSION))
    end
    -- Once, as the resource starts: from now on every stop waits until this resource has released
    -- it, within the limit the owner set. Holding a stop came with contract 7.
    if type(version) == 'number' and version >= 7 then
        local ok, refused = exports[bridge]:holdShutdown()
        if not ok then
            log('the stop is not held: ' .. tostring(refused))
        end
    end
    -- The state came with contract 11. Until the server is online the bridge holds none, its
    -- exports answer false and 'unknown', and observer:stateChanged brings it: read it once here
    -- for a resource started later.
    if type(version) == 'number' and version >= 11 then
        local server = exports[bridge]:getServerState()
        if not server then
            log('the state comes once the server is online')
            return
        end
        log('state as the resource starts')
        showState({
            server = server,
            nextRestart = exports[bridge]:getNextRestart(),
            maintenance = exports[bridge]:getMaintenance(),
            allowlist = exports[bridge]:getAllowlist(),
        })
    end
end)

-- Stands for your saves: it takes observer_example_save_ms milliseconds, 0 by default. Set the
-- convar to try a stop that waits, and past the owner's limit to see Observer quit without it.
local function save()
    Wait(GetConvarInt('observer_example_save_ms', 0))
end

-- AddEventHandler only: never RegisterNetEvent these names, or clients could raise them.

AddEventHandler('observer:restartScheduled', function(payload)
    log('restartScheduled ' .. fields(payload, { 'at', 'secondsRemaining', 'reason', 'message' }))
    -- Your notifications go here: the server restarts in payload.secondsRemaining seconds, for the
    -- reason in payload.message when the staff gave one.
end)

AddEventHandler('observer:restartSkipped', function(payload)
    log('restartSkipped ' .. fields(payload, { 'at', 'by', 'reason' }))
    -- Your cancellation notice goes here: the restart announced for payload.at will not happen.
end)

AddEventHandler('observer:restartRescheduled', function(payload)
    log('restartRescheduled ' .. fields(payload, { 'at', 'previousAt', 'by', 'reason', 'message' }))
    -- Your cancellation notice goes here: the restart moved from payload.previousAt to payload.at.
end)

AddEventHandler('observer:shuttingDown', function(payload)
    log('shuttingDown ' .. fields(payload, { 'delayMs', 'maxDelayMs', 'reason', 'by', 'message' }))
    -- Your saves go here: FXServer quits once this resource has released the stop, and after
    -- payload.maxDelayMs milliseconds whatever it still saves. Release even when a save failed.
    local saved, failure = pcall(save)
    if not saved then
        log('the save failed: ' .. tostring(failure))
    end
    local ok, refused = exports[GetConvar('observer_bridge', '')]:releaseShutdown()
    log(ok and 'released the stop' or ('the stop was not released: ' .. tostring(refused)))
end)

AddEventHandler('observer:startChanges', function(payload)
    log('startChanges ' .. fields(payload, { 'at', 'previousAt', 'baseline', 'skipped', 'truncated' }))
    local counts = payload.counts
    log('  ' .. fields(counts, { 'added', 'removed', 'updated', 'sameVersion', 'renamed', 'moved',
        'didNotStart', 'pending' }))
    for _, resource in ipairs(payload.resources) do
        log(('  %s %s %s -> %s'):format(resource.name, resource.change, show(resource.from), show(resource.to)))
    end
    -- Your changelog goes here: post what changed since the previous start to your staff's channel.
end)

AddEventHandler('observer:playerRefused', function(payload)
    if payload.cause == 'allowlist' then
        log('playerRefused ' .. fields(payload, { 'cause', 'request', 'name', 'license' }))
        -- Your staff's channel goes here: payload.name asks to get in, under the ID payload.request.
        return
    end
    if payload.cause == 'maintenance' then
        log('playerRefused ' .. fields(payload, { 'cause', 'name', 'license' }))
        return
    end
    log('playerRefused ' .. fields(payload, { 'cause', 'ban', 'reason', 'endsAt', 'by', 'name', 'license' }))
    -- Your staff's log goes here: a banned player tried to connect and was refused.
end)

AddEventHandler('observer:playerBanned', function(payload)
    log('playerBanned ' .. fields(payload, { 'player', 'ban', 'reason', 'endsAt', 'by', 'name', 'license' }))
    -- Your saves go here: player payload.player is dropped right after this event.
end)

AddEventHandler('observer:playerKicked', function(payload)
    log('playerKicked ' .. fields(payload, { 'player', 'reason', 'by', 'cause' }))
    -- Your saves go here: player payload.player is still connected, and dropped once the handlers
    -- of the kick have run.
end)

AddEventHandler('observer:announcement', function(payload)
    log('announcement ' .. fields(payload, { 'by', 'message' }))
    -- What shows it to everyone goes here, a line of FXServer's chat (`chat:addMessage`) or your own
    -- notification: Observer shows players nothing of an announcement.
end)

AddEventHandler('observer:directMessage', function(payload)
    log('directMessage ' .. fields(payload, { 'player', 'license', 'by', 'message' }))
    -- What shows it to payload.player alone goes here, the same way: the bridge raised it while
    -- the player under that id held payload.license.
end)

AddEventHandler('observer:maintenance', function(payload)
    log('maintenance ' .. fields(payload, { 'on', 'at', 'by' }))
    -- Your own switches go here: while payload.on, the server takes no player but the staff's list.
end)

AddEventHandler('observer:stateChanged', function(payload)
    log('stateChanged ' .. table.concat(payload.changed, ' '))
    showState(payload)
    -- Your countdown goes here: payload.nextRestart.at is when the server restarts, whatever the
    -- warnings this resource heard or missed.
end)

AddEventHandler('observer:filesChanged', function(payload)
    log('filesChanged ' .. fields(payload, { 'server', 'by', 'since', 'at', 'skipped', 'truncated' }))
    log('  ' .. fields(payload.counts, { 'written', 'renamed', 'deleted', 'folderCreated', 'folderRemoved',
        'folderMoved' }))
    for _, change in ipairs(payload.changes) do
        log(('  %s %s%s'):format(change.change, change.path, change.to and (' -> ' .. change.to) or ''))
    end
    for _, name in ipairs(payload.resources) do
        log('  resource ' .. name)
    end
    -- Your staff's channel goes here, or a restart of the resources you want reloaded: each name in
    -- payload.resources is safe in a console command, a path is not.
end)

-- Your framework gives the label where it knows the player's character, once they picked it for
-- instance, and clears it when they go back to the character menu. To try it from the server
-- console: `observer_example_label 1 CHAR-1234 John Doe` labels player 1, `observer_example_label 1`
-- clears the label.
RegisterCommand('observer_example_label', function(source, args)
    if source ~= 0 then
        return
    end
    local bridge = GetConvar('observer_bridge', '')
    local ok, refused
    if args[2] then
        ok, refused = exports[bridge]:setPlayerLabel(args[1], { id = args[2], name = table.concat(args, ' ', 3) })
    else
        ok, refused = exports[bridge]:clearPlayerLabel(args[1])
    end
    if ok then
        log('label sent to Observer')
    else
        log('label refused: ' .. tostring(refused))
    end
end, true)

-- Writes a line to one of the panel's log channels from the server console:
-- `observer_example_log bank 1 Deposit of 500` writes "Deposit of 500" to the channel `bank`,
-- about player 1, with the amount as a field. Writing to a channel came with contract 8; a level,
-- a target and labels with contract 10: `observer_example_log deaths 1 2 Killed` writes a warning
-- about player 1 as the killer and player 2 as the victim, with Discord's form of fields.
RegisterCommand('observer_example_log', function(source, args)
    if source ~= 0 then
        return
    end
    local bridge = GetConvar('observer_bridge', '')
    local ok, refused
    if tonumber(args[3]) then
        ok, refused = exports[bridge]:log(args[1], table.concat(args, ' ', 4), {
            level = 'warning',
            player = { id = tonumber(args[2]), label = 'Killer' },
            target = { id = tonumber(args[3]), label = 'Victim' },
            fields = { { name = 'Weapon', value = 'WEAPON_PISTOL', inline = true } },
        })
    else
        ok, refused = exports[bridge]:log(args[1], table.concat(args, ' ', 3), {
            player = tonumber(args[2]),
            fields = { { 'amount', 500 }, { 'account', 'main' } },
        })
    end
    if ok then
        log('line sent to Observer')
    else
        log('line refused: ' .. tostring(refused))
    end
end, true)

-- Reads what a clothing resource Observer builds streams, from the console:
-- `observer_example_clothing sensity_vestium` counts its places, hidden ones included. Its exports
-- answer on the clients too: a clothing shop reads `GetHiddenIndexes()` there to skip those places.
RegisterCommand('observer_example_clothing', function(source, args)
    if source ~= 0 then
        return
    end
    local clothing = args[1] or ''
    if GetResourceState(clothing) ~= 'started' then
        log(('^3%s is not a started resource^7'):format(clothing))
        return
    end
    local dump = exports[clothing]:GetDump()
    local hidden = exports[clothing]:GetHiddenIndexes()
    for _, gender in ipairs(dump.genders) do
        local places, kept = 0, 0
        for _, component in ipairs(gender.components) do
            places = places + #component.drawables
            local hiddenHere = ((hidden[gender.gender == 'male' and 1 or 2] or {})[gender.dlcName] or {}).components or {}
            for _ in pairs(hiddenHere[component.componentId] or {}) do
                kept = kept + 1
            end
        end
        log(('%s %s: %d component places, %d kept out of the shops, %d props'):format(
            gender.gender, gender.collection, places, kept, #gender.props))
    end
end, true)
