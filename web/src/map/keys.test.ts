import { describe, expect, it } from 'vitest';

import { LEAP, NUDGE, mapKey } from './keys';

describe('the map’s keys', () => {
    it('should bring into view what lies the way an arrow points, farther with Shift', () => {
        expect(mapKey('ArrowLeft', false)).toEqual({ kind: 'move', x: NUDGE, y: 0 });
        expect(mapKey('ArrowRight', false)).toEqual({ kind: 'move', x: -NUDGE, y: 0 });
        expect(mapKey('ArrowUp', true)).toEqual({ kind: 'move', x: 0, y: LEAP });
        expect(mapKey('ArrowDown', true)).toEqual({ kind: 'move', x: 0, y: -LEAP });
        expect(LEAP).toBeGreaterThan(NUDGE);
    });

    it('should zoom with + and -, whichever key of the layout gives them, and show the whole map with 0 or Home', () => {
        for (const key of ['+', '=']) {
            expect(mapKey(key, key === '+')).toEqual({ kind: 'zoom', closer: true });
        }
        for (const key of ['-', '_']) {
            expect(mapKey(key, key === '_')).toEqual({ kind: 'zoom', closer: false });
        }
        expect(mapKey('0', true)).toEqual({ kind: 'whole' });
        expect(mapKey('Home', false)).toEqual({ kind: 'whole' });
    });

    it('should leave every other key alone', () => {
        for (const key of ['Enter', ' ', 'Tab', 'Escape', 'a', '1', 'End', 'PageDown']) {
            expect(mapKey(key, false)).toBeNull();
        }
    });
});
