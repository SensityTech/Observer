-- Hands the server's asks to this resource's page, which captures the player's view and uploads
-- it. Nothing is shown to the player.
local RESOURCE = GetCurrentResourceName()
-- Where the player reached the server: the page uploads to this resource's HTTP handler there.
local ENDPOINT = ('http://%s/%s'):format(GetCurrentServerEndpoint(), RESOURCE)

RegisterNetEvent(RESOURCE .. ':watch', function(ask)
    if type(ask) ~= 'table' then
        return
    end
    SendNUIMessage({ type = 'watch', endpoint = ENDPOINT, ask = ask })
end)

RegisterNetEvent(RESOURCE .. ':stop', function(view)
    SendNUIMessage({ type = 'stop', view = view })
end)
