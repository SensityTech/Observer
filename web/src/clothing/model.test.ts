import { describe, expect, it } from 'vitest';

import type { Item } from '../api/generated/clothing/Item';
import { sortGarments } from './model';

const item = (id: string, label: string, more: Partial<Item> = {}) =>
    ({ id, label, kind: 'drawable', textures: [], ...more }) as Item;

describe('sortGarments', () => {
    const items = [
        item('a', 'jacket_10', { textures: [{} as never] }),
        item('b', 'reserved', { kind: 'dummy' }),
        item('c', 'jacket_2', { textures: [{} as never, {} as never] }),
        item('d', 'coat'),
    ];
    const weights: Record<string, number> = { a: 5, b: 0, c: 9, d: 5 };
    const triangles: Record<string, number> = { a: 1200, b: 0, c: 300, d: 4800 };
    const sorted = (by: Parameters<typeof sortGarments>[1]) =>
        sortGarments(items, by, {
            weight: (garment) => weights[garment.id] ?? 0,
            polygons: (garment) => triangles[garment.id] ?? 0,
        }).map((garment) => garment.id);

    it('should keep the places when sorted by place', () => {
        expect(sorted('place')).toEqual(['a', 'b', 'c', 'd']);
    });

    it('should order names as people read numbers, reserved places last', () => {
        expect(sorted('name')).toEqual(['d', 'c', 'a', 'b']);
    });

    it('should put the heaviest first and keep the places of equal ones', () => {
        expect(sorted('weight')).toEqual(['c', 'a', 'd', 'b']);
    });

    it('should put the garments with the most triangles first', () => {
        expect(sorted('polygons')).toEqual(['d', 'a', 'c', 'b']);
    });

    it('should put the garments with the most textures first', () => {
        expect(sorted('textures')).toEqual(['c', 'a', 'd', 'b']);
    });
});
