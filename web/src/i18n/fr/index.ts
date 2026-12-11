// French. Each file holds sections of the catalog; whatever they lack reads in English.

import { about, docs, download, updates } from './about';
import { artifacts, buildArchive, distribution, tiles, tree } from './artifacts';
import { audit, logs } from './audit';
import { backups } from './backups';
import { cfg, overview } from './cfg';
import { changes } from './changes';
import { clothing } from './clothing';
import { console, controls, resources, server_state } from './console';
import { crashKnowledge } from './crash-knowledge';
import { debug } from './debug';
import { drops } from './drops';
import { danger, errors, failure, permissionAreas, permissions, validation } from './errors';
import { charts, findings, starts, threads } from './insights';
import { allowlist, bans, entities, maintenance, map, moderation } from './moderation';
import { files, myAccount, users } from './people';
import { players, recordings, views } from './players';
import { alerts, diagnostics, notify, schedule } from './schedule';
import { settings } from './settings';
import { serverSetup } from './setup';
import { account, app, common, language, nav, online, palette, shell, status, theme } from './shell';
import {
    forbidden,
    login,
    notFound,
    passwordChange,
    reauth,
    server,
    setup,
    signIn,
    twoFactorRequired,
    twoFactorSetup,
} from './signin';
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
    buildArchive,
    tiles,
    distribution,
    tree,
    threads,
    charts,
    findings,
    starts,
    statistics,
    schedule,
    notify,
    alerts,
    diagnostics,
    players,
    recordings,
    views,
    map,
    entities,
    allowlist,
    maintenance,
    bans,
    moderation,
    crashKnowledge,
    drops,
    changes,
    backups,
    tools,
    server_state,
    controls,
    console,
    resources,
    notFound,
    forbidden,
    signIn,
    login,
    setup,
    passwordChange,
    twoFactorRequired,
    twoFactorSetup,
    reauth,
    server,
    serverSetup,
    files,
    users,
    myAccount,
    settings,
    logs,
    audit,
    download,
    updates,
    about,
    docs,
    permissions,
    clothing,
    permissionAreas,
    danger,
    validation,
    errors,
    failure,
};
