import { describe, expect, it } from 'vitest';

import { en } from './english';
import { fr } from './fr';
import { loadCatalog } from './catalog';
import { completed, coverage } from './translation';

/** How many messages each top-level section counts, the largest first: `clothing 412, tools 37`. */
const bySection = (paths: string[]) =>
    [
        ...paths
            .reduce((sizes, path) => {
                const name = path.split('.')[0] ?? path;
                return sizes.set(name, (sizes.get(name) ?? 0) + 1);
            }, new Map<string, number>())
            .entries(),
    ]
        .toSorted((one, other) => other[1] - one[1])
        .map(([name, size]) => `${name} ${size}`)
        .join(', ');

const strings = (value: unknown): string[] => {
    if (typeof value === 'string') {
        return [value];
    }
    if (value !== null && typeof value === 'object') {
        return Object.values(value).flatMap(strings);
    }
    return [];
};

describe('the French catalog', () => {
    // `npm run i18n:report` prints this; it never fails, so a key added in English breaks nothing.
    it('should report the messages still read in English, and those English no longer has', () => {
        const found = coverage(en, fr);
        const total = coverage(en, {}).missing.length;
        // oxlint-disable-next-line no-console -- the report is what `npm run i18n:report` is for
        console.info(
            [
                `French: ${total - found.missing.length - found.mismatched.length} of ${total} messages translated.`,
                `Missing, read in English: ${found.missing.length}${found.missing.length > 0 ? ` (${bySection(found.missing)})` : ''}.`,
                `Stale, to delete: ${found.stale.length}${found.stale.length > 0 ? ` (${found.stale.join(', ')})` : ''}.`,
                `Of another kind than English's, read in English: ${found.mismatched.length}${found.mismatched.length > 0 ? ` (${found.mismatched.join(', ')})` : ''}.`,
            ].join('\n'),
        );
        expect(total).toBeGreaterThan(0);
    });

    it('should read every message English has, in English where French lacks it', async () => {
        const french = await loadCatalog('fr');

        expect(coverage(en, french)).toEqual({ missing: [], stale: [], mismatched: [] });
        expect(
            completed(en, { app: { name: 'Observateur', gone: 'x' }, nav: 'not a section' }),
        ).toMatchObject({
            app: { name: 'Observateur', skipToContent: en.app.skipToContent },
            nav: en.nav,
        });
        expect(
            completed(en, { common: { copyBlockedValue: 'a sentence where English takes a value' } }),
        ).toHaveProperty('common.copyBlockedValue', en.common.copyBlockedValue);
    });

    it('should give a restart the article its time takes, alone or with its day', () => {
        const { planner, planned, skipped } = fr.schedule;

        expect(planner.insteadAbout('02:30')).toContain('Celui de 02:30 est sauté');
        expect(planner.insteadAbout('22 déc. 02:30')).toContain('Celui du 22 déc. 02:30 est sauté');
        expect(planned('22 déc. 02:30')).toBe('Prévu pour le 22 déc. 02:30.');
        expect(skipped('02:30')).toBe('Le redémarrage de 02:30 est sauté.');
    });

    it('should set French typography: no-break spaces before the high signs and inside guillemets', () => {
        const loose = strings(fr).filter((text) => / [:;!?»]|« /u.test(text));

        expect(loose).toEqual([]);
    });
});
