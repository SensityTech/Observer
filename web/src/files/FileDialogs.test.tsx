import { describe, expect, it } from 'vitest';

import { MEGABIT_RATE, editedAmount, opened, typedAmount } from './FileDialogs';

describe('Amounts typed in the Files fields', () => {
    it('should read a decimal comma or point, and tell an empty field from one holding no number', () => {
        expect(typedAmount('2,5', MEGABIT_RATE)).toBe(312_500);
        expect(typedAmount(' 2.5 ', MEGABIT_RATE)).toBe(312_500);
        expect(typedAmount('', MEGABIT_RATE)).toBeNull();
        expect(typedAmount('2 Mbit/s', MEGABIT_RATE)).toBeUndefined();
        expect(typedAmount('-1', MEGABIT_RATE)).toBeUndefined();
        expect(typedAmount('0', MEGABIT_RATE)).toBeUndefined();
        expect(typedAmount('0', MEGABIT_RATE, true)).toBe(0);
    });

    it('should send back the stored value of a field nobody edited, whatever its rounding shows', () => {
        const rate = opened(15_625, MEGABIT_RATE);

        expect(rate.text).toBe('0.13');
        expect(editedAmount('0.13', rate, MEGABIT_RATE)).toBe(15_625);
        expect(editedAmount('0.2', rate, MEGABIT_RATE)).toBe(25_000);
    });
});
