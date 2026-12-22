import { describe, expect, it } from 'vitest';

import { fullDisk, nearlyFull } from './disk';
import { diskSample, GB } from './fixtures';

describe('nearlyFull', () => {
    it('should want a tenth of a small disk, and no more than 20 GB of a large one', () => {
        expect(nearlyFull({ free: 9 * GB, total: 100 * GB })).toBe(true);
        expect(nearlyFull({ free: 11 * GB, total: 100 * GB })).toBe(false);
        expect(nearlyFull({ free: 19 * GB, total: 4000 * GB })).toBe(true);
        expect(nearlyFull({ free: 21 * GB, total: 4000 * GB })).toBe(false);
    });
});

describe('fullDisk', () => {
    it('should hold until a fifth more room is left, and look past the samples without a measure', () => {
        const near = [diskSample(5, 9), diskSample(10, 11), diskSample(15, null)];

        expect(fullDisk(near)).toEqual({ free: 11 * GB, total: 100 * GB });
        expect(fullDisk([...near, diskSample(20, 12.5), diskSample(25, 11)])).toBeNull();
        expect(fullDisk([diskSample(5, null)])).toBeNull();
        expect(fullDisk([])).toBeNull();
    });
});
