-- Hands the server's asks to this resource's page, which captures the player's view, sends the
-- server what the page uploads, and tells the server when the player dies. Nothing is shown to
-- the player.
local RESOURCE = GetCurrentResourceName()
-- A death the damage event missed is seen by looking this often.
local DEATH_CHECK_MS = 250
-- Uploads go as latent events, in bytes a second: FXServer drops a player whose ordinary events
-- pass 128 KiB a second (ServerEventPacketHandler.cpp), which a view does.
local VIEW_BPS = 512 * 1024
local CLIP_BPS = 256 * 1024
-- An upload the server has not answered this long after its rate let it arrive failed.
local ANSWER_MS = 10000

local buffering = nil
local toldDeath = false
local answers = {}
local lastUpload = 0

RegisterNetEvent(RESOURCE .. ':watch', function(ask)
    if type(ask) ~= 'table' then
        return
    end
    SendNUIMessage({ type = 'watch', ask = ask })
end)

RegisterNetEvent(RESOURCE .. ':stop', function(view)
    SendNUIMessage({ type = 'stop', view = view })
end)

RegisterNetEvent(RESOURCE .. ':buffer', function(ask)
    if type(ask) ~= 'table' then
        return
    end
    buffering = ask
    SendNUIMessage({ type = 'buffer', ask = ask })
end)

RegisterNetEvent(RESOURCE .. ':unbuffer', function()
    buffering = nil
    SendNUIMessage({ type = 'unbuffer' })
end)

RegisterNetEvent(RESOURCE .. ':dump', function(dump)
    if type(dump) ~= 'table' then
        return
    end
    SendNUIMessage({ type = 'dump', dump = dump })
end)

-- The page loads after this script: what it missed, it is told again.
RegisterNUICallback('ready', function(_, reply)
    reply({})
    if buffering then
        SendNUIMessage({ type = 'buffer', ask = buffering })
    end
end)

-- The page's upload, answered with the server's status once the server has it, or 0.
RegisterNUICallback('upload', function(upload, reply)
    if type(upload) ~= 'table' or type(upload.body) ~= 'string' or type(upload.query) ~= 'table' then
        reply({ status = 0 })
        return
    end
    lastUpload = lastUpload + 1
    local id = lastUpload
    local bps = upload.kind == 'clip' and CLIP_BPS or VIEW_BPS
    answers[id] = reply
    TriggerLatentServerEvent(RESOURCE .. ':upload', bps, id, upload.kind, upload.token, upload.query, upload.body)
    SetTimeout(ANSWER_MS + math.floor(#upload.body * 1000 / bps), function()
        local waiting = answers[id]
        if waiting then
            answers[id] = nil
            waiting({ status = 0 })
        end
    end)
end)

RegisterNetEvent(RESOURCE .. ':uploaded', function(id, status)
    local waiting = answers[id]
    if not waiting then
        return
    end
    answers[id] = nil
    waiting({ status = status })
end)

-- The server id of the player behind `entity`, or of the driver of a vehicle: nil for anyone else,
-- the local player included.
local function playerBehind(entity)
    if entity == 0 or not DoesEntityExist(entity) then
        return nil
    end
    if IsEntityAVehicle(entity) then
        -- On a free seat of an ambient vehicle, GET_PED_IN_VEHICLE_SEAT makes up an occupant.
        if IsVehicleSeatFree(entity, -1) then
            return nil
        end
        entity = GetPedInVehicleSeat(entity, -1)
    end
    if entity == 0 or not IsEntityAPed(entity) or not IsPedAPlayer(entity) then
        return nil
    end
    local player = NetworkGetPlayerIndexFromPed(entity)
    if player == -1 or player == PlayerId() then
        return nil
    end
    return GetPlayerServerId(player)
end

local function tellDeath(ped, weapon)
    if toldDeath then
        return
    end
    toldDeath = true
    SendNUIMessage({ type = 'died' })
    local cause = GetPedCauseOfDeath(ped)
    if cause == 0 then
        cause = weapon or 0
    end
    TriggerServerEvent(RESOURCE .. ':died', {
        killer = playerBehind(GetPedSourceOfDeath(ped)),
        cause = cause ~= 0 and cause or nil,
    })
end

-- CEventNetworkEntityDamage's values, as measured on game build 3889: the damaged entity first, the
-- weapon seventh. GET_PED_CAUSE_OF_DEATH gave 0 for a fall the event named.
AddEventHandler('gameEventTriggered', function(name, data)
    if name ~= 'CEventNetworkEntityDamage' or type(data) ~= 'table' then
        return
    end
    local ped = PlayerPedId()
    if data[1] ~= ped or not IsEntityDead(ped) then
        return
    end
    tellDeath(ped, data[7])
end)

CreateThread(function()
    TriggerServerEvent(RESOURCE .. ':ready')
    while true do
        Wait(DEATH_CHECK_MS)
        local ped = PlayerPedId()
        if IsEntityDead(ped) then
            tellDeath(ped)
        else
            toldDeath = false
        end
    end
end)
