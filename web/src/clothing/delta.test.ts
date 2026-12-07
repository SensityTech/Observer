import { describe, expect, it } from 'vitest';

import type { ClothingProjectDelta } from '../api/generated/clothing/ClothingProjectDelta';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Item } from '../api/generated/clothing/Item';
import { applyDelta } from './delta';
import { VIEW } from './fixtures';

/** What the server answers for a move from `before` to `after`, as `delta()` in the app crate builds it. */
function deltaOf(before: ClothingProjectView, after: ClothingProjectView): ClothingProjectDelta {
    const earlier = new Map(before.project.items.map((one) => [one.id, one]));
    const now = new Set(after.project.items.map((one) => one.id));
    const removed = before.project.items.filter((one) => !now.has(one.id)).map((one) => one.id);
    const expected = [
        ...before.project.items.filter((one) => now.has(one.id)).map((one) => one.id),
        ...after.project.items.filter((one) => !earlier.has(one.id)).map((one) => one.id),
    ];
    const ids = after.project.items.map((one) => one.id);
    const known = new Set(Object.keys(before.facts));
    return {
        revision: after.revision,
        project: { ...after.project, items: [] },
        items: after.project.items.filter(
            (one) => JSON.stringify(earlier.get(one.id)) !== JSON.stringify(one),
        ),
        removed,
        order: ids.join() === expected.join() ? null : ids,
        positions: after.positions,
        facts: Object.fromEntries(Object.entries(after.facts).filter(([digest]) => !known.has(digest))),
        forgotten: [...known].filter((digest) => !(digest in after.facts)),
        budgets: after.budgets,
        findings: after.findings,
        state: after.state,
        history: after.history,
        changed: after.changed,
    };
}

/** The view a move makes of `VIEW`: its garments, positions and facts as `change` leaves them. */
function moved(change: (items: Item[]) => Item[], facts = VIEW.facts): ClothingProjectView {
    const items = change(VIEW.project.items);
    return {
        ...VIEW,
        revision: VIEW.revision + 1,
        project: { ...VIEW.project, items },
        positions: items.map((_, index) => index),
        facts,
        history: { undo: { kind: 'edited', edit: 'renameItem', count: 1 }, redo: null },
        changed: items.slice(0, 1).map((one) => one.id),
    };
}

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
    const [first, second, ...rest] = VIEW.project.items;
    const digest = Object.keys(VIEW.facts)[0] ?? 'none';
    const moves: [string, ClothingProjectView][] = [
        [
            'a rename',
            moved((items) => items.map((one, index) => (index === 1 ? { ...one, label: 'boots' } : one))),
        ],
        ['a deletion', moved((items) => items.filter((one) => one.id !== second?.id))],
        ['an addition', moved((items) => [...items, { ...(first as Item), id: 'new-1', label: 'new' }])],
        ['a move to the front', moved(() => [second, first, ...rest].filter((one) => one !== undefined))],
        [
            'files forgotten and read',
            moved(
                (items) => items,
                Object.fromEntries([
                    ...Object.entries(VIEW.facts).filter(([key]) => key !== digest),
                    ['fresh-digest', VIEW.facts[digest]],
                ]) as ClothingProjectView['facts'],
            ),
        ],
        [
            'everything at once',
            moved((items) => [
                { ...(items[2] as Item), label: 'renamed' },
                ...items.filter((_, index) => index !== 2 && index !== 0),
                { ...(first as Item), id: 'new-2' },
            ]),
        ],
    ];

    it('should hold enough of the lab to move: garments, files, and an order sent when it changes', () => {
        expect(VIEW.project.items.length).toBeGreaterThanOrEqual(3);
        expect(digest).not.toBe('none');
        expect(deltaOf(VIEW, moves[3]![1]).order).not.toBeNull();
        expect(deltaOf(VIEW, moves[2]![1]).order).toBeNull();
    });

    it.each(moves)('should give back the view after %s, laid over the view before', (_, after) => {
        expect(applyDelta(VIEW, deltaOf(VIEW, after))).toEqual(after);
    });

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
