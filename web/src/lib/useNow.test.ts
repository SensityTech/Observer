import { describe, expect, it } from 'vitest';

import { secondsSince, secondsUntil } from './useNow';

describe('secondsSince', () => {
    const start = '2026-10-28T14:00:00Z';
    const at = (seconds: number) => Date.parse(start) + seconds * 1000;

    it('should count whole seconds, then whole minutes', () => {
        expect(secondsSince(start, at(59.9))).toBe(59);
        expect(secondsSince(start, at(61))).toBe(60);
        expect(secondsSince(start, at(119))).toBe(60);
        expect(secondsSince(start, at(2 * 3600 + 14 * 60 + 30))).toBe(2 * 3600 + 14 * 60);
    });

    it('should never read a start in the future', () => {
        expect(secondsSince(start, at(-5))).toBe(0);
    });
});

describe('secondsUntil', () => {
    const restart = '2026-10-28T14:05:00Z';
    const at = (seconds: number) => Date.parse(restart) - seconds * 1000;

    it('should leave out a part of a second, which would read as a minute more', () => {
        expect(secondsUntil(restart, at(300.4))).toBe(300);
        expect(secondsUntil(restart, at(0.4))).toBe(0);
    });

    it('should have nothing left once the time passed', () => {
        expect(secondsUntil(restart, at(-5))).toBe(0);
    });
});
