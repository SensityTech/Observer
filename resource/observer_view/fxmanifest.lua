-- Observer's player view. While the owner has the player views on, Observer installs it before
-- every start under a name drawn for that start, and overwrites any change. A watched player's
-- game publishes its view to the owner's LiveKit server; a marked player's game keeps the last
-- minutes of its view and uploads them to FXServer after a death. No name or description metadata:
-- scripts read those first.
-- `bodacious`: FiveM serves the page of a later manifest over https, from which the game's browser
-- may not send to the server's plain-HTTP endpoint.
fx_version 'bodacious'
game 'gta5'

client_script 'client.lua'
server_script 'server.js'

ui_page 'page.html'
files {
    'page.html',
    'livekit-client.umd.js',
}
