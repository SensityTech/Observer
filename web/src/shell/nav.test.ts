import { describe, expect, it } from 'vitest';

import { en } from '../i18n/english';
import { entryOf, navEntries, pageName } from './nav';

const label = (path: string) => entryOf(navEntries(en), path)?.label;

describe('entryOf', () => {
    it('should name a page by its own entry, or by the one it is under', () => {
        expect(label('/')).toBe(en.nav.overview);
        expect(label('/logs')).toBe(en.nav.logs);
        expect(label('/players/41')).toBe(en.nav.players);
        expect(label('/statistics/stability')).toBe(en.nav.statistics);
        expect(label('/debug/state-bags')).toBe(en.nav.debugBags);
        expect(label('/about')).toBeUndefined();
        expect(label('/mapped')).toBeUndefined();
    });
});

describe('pageName', () => {
    it('should name the pages the rail does not lead to as well', () => {
        expect(pageName(en, '/players/41')).toBe(en.nav.players);
        expect(pageName(en, '/about')).toBe(en.account.about);
        expect(pageName(en, '/server/setup')).toBe(en.nav.serverSetup);
        expect(pageName(en, '/mapped')).toBeUndefined();
    });
});
