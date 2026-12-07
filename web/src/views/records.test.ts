import { describe, expect, it } from 'vitest';

import { record, settingsRecord as settings } from './fixtures';
import { readRecord } from './records';

describe('readRecord', () => {
    it('reads a frame and a key frame with their timestamp and bytes', () => {
        expect(readRecord(record(0, 50_000, new Uint8Array([1, 2])))).toEqual({
            kind: 'frame',
            timestamp: 50_000,
            data: new Uint8Array([1, 2]),
        });
        expect(readRecord(record(1, 0, new Uint8Array([9])))?.kind).toBe('key');
    });

    it('reads the settings the decoder is configured with', () => {
        expect(readRecord(settings({ codec: 'vp8', width: 960, height: 540, fps: 20 }))).toEqual({
            kind: 'settings',
            settings: { codec: 'vp8', width: 960, height: 540 },
        });
    });

    it('refuses a record cut short, of another kind, or with settings it cannot use', () => {
        const whole = record(0, 1, new Uint8Array([1, 2, 3]));
        expect(readRecord(whole.slice(0, whole.byteLength - 1))).toBeNull();
        expect(readRecord(new ArrayBuffer(5))).toBeNull();
        expect(readRecord(record(3, 0, new Uint8Array()))).toBeNull();
        expect(readRecord(settings({ codec: 'vp8', width: 0, height: 540 }))).toBeNull();
        expect(readRecord(record(2, 0, new TextEncoder().encode('not json')))).toBeNull();
    });
});
