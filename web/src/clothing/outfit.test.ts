import { describe, expect, it } from 'vitest';

import { ITEMS } from './fixtures';
import { outfitLayers, outfitOf } from './outfit';

const item = (id: string) => {
    const found = ITEMS.find((one) => one.id === id);
    if (found === undefined) {
        throw new Error(id);
    }
    return found;
};
const top = { ...item('feet_000'), id: 'jbib_000', slot: 'jbib' as const };
const female = { ...item('lowr_000'), id: 'lowr_f', gender: 'female' as const };
const garments = [...ITEMS, top, female];

describe('outfitOf', () => {
    it('should keep garments of the shown one’s gender with a model, one a slot, its own slot left to it', () => {
        const ids = ['feet_001', 'reserved', 'lowr_000', 'lowr_f', 'jbib_000', 'gone'];
        expect(outfitOf(ids, garments, item('feet_000')).map((garment) => garment.id)).toEqual([
            'lowr_000',
            'jbib_000',
        ]);
    });

    it('should draw the latest garment picked for a slot', () => {
        expect(outfitOf(['lowr_000', 'lowr_005'], garments, top).map((garment) => garment.id)).toEqual([
            'lowr_005',
        ]);
    });
});

describe('outfitLayers', () => {
    it('should draw each garment in its first texture, on the ped with its clip when asked', () => {
        const clip = { name: 'idle', file: 'clips.ycd' };
        const layers = outfitLayers('project-lab', [item('lowr_005'), top], 'male', clip);
        expect(layers.map((layer) => [layer.key, layer.texture])).toEqual([
            ['outfit-lowr_005-model-lowr_005-male-clips.ycd#idle', 'texture-lowr_005'],
            ['outfit-jbib_000-model-feet_000-male-clips.ycd#idle', 'texture-feet_000'],
        ]);
        expect(outfitLayers(null, [top], null, null)).toEqual([]);
    });
});
