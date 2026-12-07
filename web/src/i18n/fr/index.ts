// French. Each file holds sections of the catalog; whatever they lack reads in English.

import { artifacts, distribution, tiles, tree } from './artifacts';
import { cfg, overview } from './cfg';
import { debug } from './debug';
import { charts, findings, starts, threads } from './insights';
import { players } from './players';
import { alerts, diagnostics, schedule } from './schedule';
import { account, app, common, language, nav, online, palette, shell, status, theme } from './shell';
import { statistics } from './statistics';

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
};
