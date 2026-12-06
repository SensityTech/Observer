import { describe, expect, it } from 'vitest';

import type { Item } from '../api/generated/clothing/Item';
import type { Project } from '../api/generated/clothing/Project';
import { duplicateGroups } from './DuplicatesView';
import { setAsideOf } from './SetAsideZone';

const item = (id: string, more: Partial<Item> = {}) =>
    ({
        id,
        label: id,
        kind: 'drawable',
        asset: `model-${id}`,
        packId: 'p',
        setAside: null,
        textures: [],
        ...more,
    }) as Item;

const project = (items: Item[], duplicateExclusions: string[] = []) =>
    ({ items, packs: [{ id: 'p', name: 'pack' }], duplicateExclusions }) as unknown as Project;

describe('duplicateGroups', () => {
    it('should group the garments by the model they wear, reserved places and models worn once left out', () => {
        const groups = duplicateGroups(
            project(
                [
                    item('a', { asset: 'shared' }),
                    item('b'),
                    item('c', { asset: 'shared' }),
                    item('d', { kind: 'dummy', asset: null }),
                    item('e', { asset: 'twice' }),
                    item('f', { asset: 'twice' }),
                ],
                ['twice'],
            ),
        );

        expect(groups.map((group) => [group.asset, group.items.map((one) => one.id), group.kept])).toEqual([
            ['shared', ['a', 'c'], false],
            ['twice', ['e', 'f'], true],
        ]);
    });
});

describe('setAsideOf', () => {
    it('should find the garments outside every pack, or in a pack that is gone', () => {
        const aside = setAsideOf(
            project([
                item('placed'),
                item('overflow', { packId: null, setAside: 'slot-overflow' }),
                item('orphan', { packId: 'gone' }),
            ]),
        );

        expect(aside.map((one) => one.id)).toEqual(['overflow', 'orphan']);
    });
});
