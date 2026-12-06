import { describe, expect, it } from 'vitest';

import { comboOf } from './keys';
import { keepListed, NOTHING, pickOf, select, selectAll, stepOf, stepTo } from './selection';

const order = ['a', 'b', 'c', 'd', 'e'];
const ids = (selection: { ids: ReadonlySet<string> }) => [...selection.ids].toSorted();

describe('select', () => {
    it('should pick one item alone, and make it the anchor', () => {
        const picked = select(select(NOTHING, order, 'b', 'only'), order, 'd', 'only');
        expect(ids(picked)).toEqual(['d']);
        expect(picked.active).toBe('d');
        expect(picked.anchor).toBe('d');
    });

    it('should add and take out with Ctrl', () => {
        let selection = select(NOTHING, order, 'a', 'only');
        selection = select(selection, order, 'c', 'toggle');
        expect(ids(selection)).toEqual(['a', 'c']);
        selection = select(selection, order, 'a', 'toggle');
        expect(ids(selection)).toEqual(['c']);
    });

    it('should select from the anchor to the item with Shift, either way', () => {
        const fromB = select(NOTHING, order, 'b', 'only');
        expect(ids(select(fromB, order, 'd', 'range'))).toEqual(['b', 'c', 'd']);
        const fromD = select(NOTHING, order, 'd', 'only');
        const range = select(fromD, order, 'a', 'range');
        expect(ids(range)).toEqual(['a', 'b', 'c', 'd']);
        expect(range.anchor).toBe('d');
        expect(range.active).toBe('a');
    });

    it('should pick alone with Shift when there is no anchor yet', () => {
        expect(ids(select(NOTHING, order, 'c', 'range'))).toEqual(['c']);
    });

    it('should read the pick from the modifier keys', () => {
        expect(pickOf({ ctrlKey: false, metaKey: false, shiftKey: false })).toBe('only');
        expect(pickOf({ ctrlKey: false, metaKey: true, shiftKey: false })).toBe('toggle');
        expect(pickOf({ ctrlKey: true, metaKey: false, shiftKey: true })).toBe('range');
    });

    it('should select a whole slot, and keep only what is still listed', () => {
        const all = selectAll(order, 'c');
        expect(ids(all)).toEqual(order);
        const kept = keepListed(all, ['a', 'b']);
        expect(ids(kept)).toEqual(['a', 'b']);
        expect(kept.active).toBeNull();
    });
});

describe('stepTo', () => {
    it('should move by one across and by a row down and up', () => {
        expect(stepTo(4, 12, 6, 'right')).toBe(5);
        expect(stepTo(4, 12, 6, 'down')).toBe(10);
        expect(stepTo(10, 12, 6, 'up')).toBe(4);
        expect(stepTo(4, 12, 6, 'first')).toBe(0);
        expect(stepTo(4, 12, 6, 'last')).toBe(11);
    });

    it('should stay inside the grid at its edges', () => {
        expect(stepTo(0, 12, 6, 'left')).toBe(0);
        expect(stepTo(11, 12, 6, 'right')).toBe(11);
        expect(stepTo(2, 12, 6, 'up')).toBe(2);
        expect(stepTo(8, 10, 6, 'down')).toBe(8);
        expect(stepTo(0, 0, 6, 'right')).toBe(-1);
    });

    it('should read the arrows, Home and End, and nothing else', () => {
        expect(stepOf('ArrowDown')).toBe('down');
        expect(stepOf('Home')).toBe('first');
        expect(stepOf('Enter')).toBeNull();
    });
});

const key = (
    value: string,
    mods: Partial<Record<'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey', boolean>> = {},
) => comboOf({ key: value, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods });

describe('comboOf', () => {
    it('should name Ctrl and ⌘ alike', () => {
        expect(key('z', { ctrlKey: true })).toBe('mod+z');
        expect(key('Z', { metaKey: true, shiftKey: true })).toBe('mod+shift+z');
    });

    it('should leave Shift out of a symbol it made', () => {
        expect(key('?', { shiftKey: true })).toBe('?');
        expect(key('Delete')).toBe('delete');
        expect(key(' ')).toBe('space');
        expect(key('F2')).toBe('f2');
    });
});
