import { describe, expect, it } from 'vitest';

import { record, settingsRecord } from '../views/fixtures';
import { lineUp, readClip, RECORDED, type Clip } from './clip';

const join = (...parts: ArrayBuffer[]) => {
    const bytes = new Uint8Array(parts.reduce((total, part) => total + part.byteLength, 0));
    let offset = 0;
    for (const part of parts) {
        bytes.set(new Uint8Array(part), offset);
        offset += part.byteLength;
    }
    return bytes.buffer;
};

const frame = (kind: number, timestamp: number) => record(kind, timestamp, new Uint8Array([kind]));

/** A clip of frames every `step` µs from `from`, a key frame each `keyEvery`. */
const clip = (from: number, count: number, step = 66_000, keyEvery = 30): Clip => ({
    settings: RECORDED,
    frames: Array.from({ length: count }, (_, index) => ({
        type: index % keyEvery === 0 ? 'key' : 'delta',
        timestamp: from + index * step,
        data: new Uint8Array([index]),
    })),
});

describe('readClip', () => {
    it('reads every record of a recording, one after the other, with its settings', () => {
        const read = readClip(
            join(
                settingsRecord({ codec: 'vp8', width: 1280, height: 720, fps: 15, death: 99_000 }),
                frame(1, 1_000),
                frame(0, 67_000),
                frame(0, 133_000),
            ),
        );
        expect(read?.settings).toEqual({ codec: 'vp8', width: 1280, height: 720, death: 99_000 });
        expect(read?.frames.map(({ type, timestamp }) => [type, timestamp])).toEqual([
            ['key', 1_000],
            ['delta', 67_000],
            ['delta', 133_000],
        ]);
    });

    it('takes the recorded quality without settings, and starts at the first key frame', () => {
        const read = readClip(join(frame(0, 1), frame(1, 2), frame(0, 3)));
        expect(read?.settings).toEqual(RECORDED);
        expect(read?.frames.map(({ timestamp }) => timestamp)).toEqual([2, 3]);
    });

    it('stops at a record cut short, and reads nothing from a file without a key frame', () => {
        const whole = join(frame(1, 1), frame(0, 2));
        expect(readClip(whole.slice(0, whole.byteLength - 1))?.frames).toHaveLength(1);
        expect(readClip(join(frame(0, 1)))).toBeNull();
        expect(readClip(new ArrayBuffer(0))).toBeNull();
    });
});

describe('lineUp', () => {
    it('lines the views up on the death each game reports, and draws the death there', () => {
        // The victim's game kept 20 s before its death, the killer's 12 s: both count from 0.
        const victim = { ...clip(0, 330), settings: { ...RECORDED, death: 20_000_000 } };
        const killer = { ...clip(0, 210), settings: { ...RECORDED, death: 12_000_000 } };
        const timeline = lineUp(
            [
                { role: 'victim', clip: victim },
                { role: 'killer', clip: killer },
            ],
            '2026-12-11T21:42:07Z',
        );

        expect(timeline?.death).toBe(20_000_000);
        expect(timeline?.tracks.map(({ shift }) => shift)).toEqual([0, 8_000_000]);
        expect(timeline?.length).toBe(8_000_000 + 209 * 66_000);
        expect(timeline?.startsAt).toBe(Date.parse('2026-12-11T21:42:07Z') - 20_000);
    });

    const epoch = Date.parse('2026-12-11T21:42:07Z') * 1000;

    it('puts views stamped on the epoch on one clock, the death at its moment', () => {
        const victim = clip(epoch - 120_000_000, 1800);
        const killer = clip(epoch - 100_000_000, 1700);
        const timeline = lineUp(
            [
                { role: 'victim', clip: victim },
                { role: 'killer', clip: killer },
            ],
            '2026-12-11T21:42:07Z',
        );
        expect(timeline?.tracks.map(({ shift }) => shift)).toEqual([
            -(epoch - 120_000_000),
            -(epoch - 120_000_000),
        ]);
        expect(timeline?.length).toBe(20_000_000 + 1699 * 66_000);
        expect(timeline?.death).toBe(120_000_000);
        expect(timeline?.startsAt).toBe((epoch - 120_000_000) / 1000);
    });

    it('lines up views of their own clocks by their ends, the death at the end', () => {
        const timeline = lineUp(
            [
                { role: 'victim', clip: clip(5_000, 100) },
                { role: 'killer', clip: clip(900_000, 50) },
            ],
            '2026-12-11T21:42:07Z',
        );
        const length = 99 * 66_000;
        expect(timeline?.length).toBe(length);
        expect(timeline?.death).toBe(length);
        expect(
            timeline?.tracks.map(({ clip: { frames }, shift }) => (frames.at(-1)?.timestamp ?? 0) + shift),
        ).toEqual([length, length]);
    });

    it('draws the death at the end when its moment falls outside the views', () => {
        const timeline = lineUp(
            [{ role: 'victim', clip: clip(epoch - 200_000_000, 100) }],
            '2026-12-11T21:42:07Z',
        );
        expect(timeline?.death).toBe(timeline?.length);
    });
});
