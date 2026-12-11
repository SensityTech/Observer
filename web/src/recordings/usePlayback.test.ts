import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { RecordingRole } from '../api/recordings';
import { RECORDED, type Clip, type Timeline } from './clip';
import { PlaybackEngine } from './usePlayback';

/** What each view decoded and drew, as `role@timestamp`. */
let decoded: string[] = [];
let drawn: string[] = [];
let cleared: RecordingRole[] = [];

class FakeDecoder {
    state = 'unconfigured';
    constructor(
        private readonly init: { output: (frame: { timestamp: number; close: () => void }) => void },
    ) {}
    configure() {
        this.state = 'configured';
    }
    decode(chunk: { timestamp: number }) {
        decoded.push(String(chunk.timestamp));
        this.init.output({ timestamp: chunk.timestamp, close: () => {} });
    }
    close() {
        this.state = 'closed';
    }
}

class FakeChunk {
    readonly type: string;
    readonly timestamp: number;
    constructor({ type, timestamp }: { type: string; timestamp: number }) {
        this.type = type;
        this.timestamp = timestamp;
    }
}

/** Ten frames a second for `seconds`, a key frame every second, from `from` µs. */
const clip = (from: number, seconds: number): Clip => ({
    settings: RECORDED,
    frames: Array.from({ length: seconds * 10 }, (_, index) => ({
        type: index % 10 === 0 ? 'key' : 'delta',
        timestamp: from + index * 100_000,
        data: new Uint8Array([index]),
    })),
});

const engine = (timeline: Timeline) =>
    new PlaybackEngine(timeline, {
        draw: (role, frame) => drawn.push(`${role}@${(frame.timestamp / 1000).toString()}`),
        clear: (role) => cleared.push(role),
    });

describe('PlaybackEngine', () => {
    beforeEach(() => {
        decoded = [];
        drawn = [];
        cleared = [];
        vi.stubGlobal('VideoDecoder', FakeDecoder);
        vi.stubGlobal('EncodedVideoChunk', FakeChunk);
    });

    afterEach(() => {
        vi.unstubAllGlobals();
    });

    it('decodes each frame when the clock reaches it, not before', () => {
        const playing = engine({
            tracks: [{ role: 'victim', clip: clip(0, 3), shift: 0 }],
            length: 2_900_000,
            death: 2_900_000,
            startsAt: 0,
        });
        playing.seek(0);
        playing.play();
        playing.tick(1000);
        expect(drawn).toEqual(['victim@0']);
        playing.tick(1250);
        expect(drawn).toEqual(['victim@0', 'victim@100', 'victim@200']);
        playing.tick(1260);
        expect(drawn).toHaveLength(3);
    });

    it('plays four times as fast, and stops at the end', () => {
        const playing = engine({
            tracks: [{ role: 'victim', clip: clip(0, 3), shift: 0 }],
            length: 2_900_000,
            death: 2_900_000,
            startsAt: 0,
        });
        playing.seek(0);
        playing.speed = 4;
        playing.play();
        playing.tick(0);
        playing.tick(500);
        expect(playing.position).toBe(2_000_000);
        expect(drawn.at(-1)).toBe('victim@2000');
        playing.tick(1000);
        expect(playing.position).toBe(2_900_000);
        expect(playing.playing).toBe(false);
        expect(drawn).toHaveLength(30);
    });

    it('seeks from the key frame before the new time, drawing only the frame at it', () => {
        const playing = engine({
            tracks: [{ role: 'victim', clip: clip(0, 3), shift: 0 }],
            length: 2_900_000,
            death: 2_900_000,
            startsAt: 0,
        });
        playing.seek(1_450_000);
        expect(decoded).toEqual(['1000000', '1100000', '1200000', '1300000', '1400000']);
        expect(drawn).toEqual(['victim@1400']);
    });

    it('keeps two views on one clock, the later one blank until its first frame', () => {
        const playing = engine({
            tracks: [
                { role: 'victim', clip: clip(0, 3), shift: 0 },
                { role: 'killer', clip: clip(5_000_000, 1), shift: -3_000_000 },
            ],
            length: 2_900_000,
            death: 2_900_000,
            startsAt: 0,
        });
        playing.seek(1_000_000);
        expect(cleared).toEqual(['killer']);
        expect(drawn).toEqual(['victim@1000']);
        playing.play();
        playing.tick(0);
        playing.tick(1000);
        expect(drawn.filter((each) => each.startsWith('killer'))).toEqual(['killer@5000']);
        expect(drawn.at(-2)).toBe('victim@2000');
        playing.tick(1900);
        expect(drawn.filter((each) => each.startsWith('killer'))).toHaveLength(10);
    });

    it('plays from the start again once it has ended', () => {
        const playing = engine({
            tracks: [{ role: 'victim', clip: clip(0, 1), shift: 0 }],
            length: 900_000,
            death: 900_000,
            startsAt: 0,
        });
        playing.seek(900_000);
        drawn = [];
        playing.play();
        expect(playing.position).toBe(0);
        expect(drawn).toEqual(['victim@0']);
    });
});
