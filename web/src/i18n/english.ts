import { en as first, type Messages } from './en';
import { about } from './en/about';
import { allowlist } from './en/allowlist';
import { buildArchive } from './en/buildArchive';
import { cfg } from './en/cfg';
import { crashKnowledge } from './en/crashKnowledge';
import { debug } from './en/debug';
import { docs } from './en/docs';
import { files } from './en/files';
import { findings } from './en/findings';
import { resources } from './en/resources';
import { serverSetup } from './en/serverSetup';
import { starts } from './en/starts';
import { statistics } from './en/statistics';
import { users } from './en/users';
import { views } from './en/views';

export type { Messages } from './en';

/** All of English at once, for tests: the panel never loads it so, each page bringing its own words. */
export const en: Messages = {
    ...first,
    about,
    allowlist,
    buildArchive,
    cfg,
    crashKnowledge,
    debug,
    docs,
    files,
    findings,
    resources,
    serverSetup,
    starts,
    statistics,
    users,
    views,
};
