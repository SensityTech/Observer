import { describe, expect, it } from 'vitest';

import type { ClothingProjectDelta } from '../api/generated/clothing/ClothingProjectDelta';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Item } from '../api/generated/clothing/Item';
import { applyDelta } from './delta';

const item = (id: string, label = id) => ({ id, label }) as Item;

const view = (items: Item[]) =>
    ({
        project: { id: 'p', items },
        revision: 3,
        positions: items.map((_, index) => index),
        facts: { kept: { size: 1 }, gone: { size: 2 } },
        budgets: {},
        findings: [],
        state: { state: 'ready' },
        history: { undo: null, redo: null },
        changed: [],
    }) as unknown as ClothingProjectView;

const delta = (more: Partial<ClothingProjectDelta>) =>
    ({
        project: { id: 'p', items: [] },
        revision: 4,
        items: [],
        removed: [],
        order: null,
        positions: [],
        facts: {},
        forgotten: [],
        budgets: {},
        findings: [],
        state: { state: 'building' },
        history: { undo: null, redo: null },
        changed: [],
        ...more,
    }) as unknown as ClothingProjectDelta;

describe('applyDelta', () => {
    it('should change, take out and add garments, the others kept as they were held', () => {
        const held = view([item('a'), item('b'), item('c')]);

        const next = applyDelta(
            held,
            delta({
                items: [item('b', 'boots'), item('d')],
                removed: ['c'],
                positions: [0, 1, 2],
                facts: { added: { size: 3 } } as never,
                forgotten: ['gone'],
            }),
        );

        expect(next?.project.items.map((one) => one.label)).toEqual(['a', 'boots', 'd']);
        expect(next?.project.items[0]).toBe(held.project.items[0]);
        expect(Object.keys(next?.facts ?? {})).toEqual(['kept', 'added']);
        expect(next?.revision).toBe(4);
    });

    it('should follow the order given when the garments moved', () => {
        const next = applyDelta(
            view([item('a'), item('b')]),
            delta({ order: ['b', 'a'], positions: [0, 1] }),
        );

        expect(next?.project.items.map((one) => one.id)).toEqual(['b', 'a']);
    });

    it('should give up on a delta that does not fit the view held', () => {
        expect(applyDelta(view([item('a')]), delta({ removed: ['z'], positions: [] }))).toBeNull();
        expect(applyDelta(view([item('a')]), delta({ order: ['a', 'z'], positions: [0, 1] }))).toBeNull();
        expect(applyDelta(view([item('a')]), delta({ positions: [0, 1] }))).toBeNull();
    });
});
