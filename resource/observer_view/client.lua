-- Hands the server's asks to this resource's page, which publishes the player's view to the
-- owner's LiveKit server and uploads the clips of a death, and tells the server when the player
-- dies. Nothing is shown to the player.
local RESOURCE = GetCurrentResourceName()
-- Where the player reached the server: the page reports to this resource's HTTP handler there.
local ENDPOINT = ('http://%s/%s'):format(GetCurrentServerEndpoint(), RESOURCE)
-- A death the damage event missed is seen by looking this often.
local DEATH_CHECK_MS = 250

local buffering = nil
local toldDeath = false

RegisterNetEvent(RESOURCE .. ':watch', function(ask)
    if type(ask) ~= 'table' then
        return
    end
    SendNUIMessage({ type = 'watch', endpoint = ENDPOINT, ask = ask })
end)

RegisterNetEvent(RESOURCE .. ':stop', function(view)
    SendNUIMessage({ type = 'stop', view = view })
end)

RegisterNetEvent(RESOURCE .. ':buffer', function(ask)
    if type(ask) ~= 'table' then
        return
    end
    buffering = ask
    SendNUIMessage({ type = 'buffer', endpoint = ENDPOINT, ask = ask })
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
        SendNUIMessage({ type = 'buffer', endpoint = ENDPOINT, ask = buffering })
    end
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
