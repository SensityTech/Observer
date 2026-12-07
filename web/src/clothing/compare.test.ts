import { describe, expect, it } from 'vitest';

import type { VersionView } from '../api/generated/clothing/VersionView';
import { compareVersions } from './compare';
import { VERSIONS, VIEW } from './fixtures';

const version = (
    number: number,
    project: VersionView['project'],
    positions = VIEW.positions,
): VersionView => ({
    info: VERSIONS.find((info) => info.number === number) ?? VERSIONS[0]!,
    project,
    positions,
});

describe('compareVersions', () => {
    it('should tell the garments added, taken out, and each field that moved', () => {
        const [first, second, ...rest] = VIEW.project.items;
        const before = version(6, {
            ...VIEW.project,
            items: [first!, { ...second!, label: 'old', tags: ['x'] }, ...rest],
        });
        const after = version(
            7,
            {
                ...VIEW.project,
                items: [first!, second!, { ...first!, id: 'new', label: 'new' }, ...rest.slice(1)],
            },
            [0, 1, 4, 3, 0, null],
        );

        expect(compareVersions(before, after)).toEqual([
            {
                id: 'feet_001',
                label: 'feet_001',
                kind: 'changed',
                changes: [
                    { field: 'label', before: 'old', after: 'feet_001' },
                    { field: 'tags', before: 'x', after: '' },
                ],
            },
            { id: 'new', label: 'new', kind: 'added', changes: [] },
            { id: 'feet_000_copy', label: 'feet_000', kind: 'removed', changes: [] },
        ]);
    });
});
