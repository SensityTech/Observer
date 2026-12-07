// French. Each file holds sections of the catalog; whatever they lack reads in English.

import { artifacts, distribution, tiles, tree } from './artifacts';
import { backups } from './backups';
import { cfg, overview } from './cfg';
import { changes } from './changes';
import { console, controls, resources, server_state } from './console';
import { debug } from './debug';
import { drops } from './drops';
import { charts, findings, starts, threads } from './insights';
import { allowlist, bans, entities, maintenance, map, moderation } from './moderation';
import { players } from './players';
import { alerts, diagnostics, schedule } from './schedule';
import { account, app, common, language, nav, online, palette, shell, status, theme } from './shell';
import { statistics } from './statistics';
import { tools } from './tools';

export const fr = {
    app,
    common,
    nav,
    theme,
    language,
    shell,
    status,
    online,
    account,
    palette,
    debug,
    cfg,
    overview,
    artifacts,
    tiles,
    distribution,
    tree,
    threads,
    charts,
    findings,
    starts,
    statistics,
    schedule,
    alerts,
    diagnostics,
    players,
    map,
    entities,
    allowlist,
    maintenance,
    bans,
    moderation,
    drops,
    changes,
    backups,
    tools,
    server_state,
    controls,
    console,
    resources,
};
