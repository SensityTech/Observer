-- Observer's player view. While the owner has the player views on, Observer installs it before
-- every start under a name drawn for that start, and overwrites any change. A watched player's
-- game encodes its view in this resource's page and uploads it to FXServer, where Observer reads
-- it. No name or description metadata: scripts read those first.
fx_version 'cerulean'
game 'gta5'

client_script 'client.lua'
server_script 'server.js'

ui_page 'page.html'
files {
    'page.html',
}
