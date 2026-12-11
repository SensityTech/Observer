import type { RecordingRole } from '../api/recordings';
import { readRecords, type StreamSettings } from '../views/records';

export type ClipFrame = { type: 'key' | 'delta'; timestamp: number; data: Uint8Array };

/** One player's recorded view: what to configure the decoder with, then frames from a key frame on. */
export type Clip = { settings: StreamSettings; frames: ClipFrame[] };

/** What a game records at when its recording says nothing of it (the contract's fixed quality). */
export const RECORDED: StreamSettings = { codec: 'vp8', width: 640, height: 360 };

// Timestamps at or past this many microseconds count from the Unix epoch (September 2001), on the
// server's clock: two views then share it. Below it, each counts from its own start.
const EPOCH_FROM = 1e15;

/** A `.pov` file: its settings, else the recorded quality, and its frames from the first key frame. */
export const readClip = (buffer: ArrayBuffer): Clip | null => {
    let settings = RECORDED;
    const frames: ClipFrame[] = [];
    for (const record of readRecords(buffer)) {
        if (record.kind === 'settings') {
            if (frames.length === 0) {
                settings = record.settings;
            }
        } else if (record.kind === 'key' || frames.length > 0) {
            frames.push({
                type: record.kind === 'key' ? 'key' : 'delta',
                timestamp: record.timestamp,
                data: record.data,
            });
        }
    }
    return frames.length === 0 ? null : { settings, frames };
};

/** A clip placed on the recording's time: a frame is due at its timestamp plus `shift`, in µs. */
export type Track = { role: RecordingRole; clip: Clip; shift: number };

export type Timeline = {
    tracks: Track[];
    /** From the first frame of either view to the last, in µs. */
    length: number;
    /** Where the death falls, in µs from the start. */
    death: number;
    /** The moment the timeline starts, in milliseconds since the epoch. */
    startsAt: number;
};

/**
 * The views of one recording on a single time. Each game says when the death came on its own clock:
 * the views line up there, and the death is drawn there. Without it, views stamped on a shared epoch
 * line up frame by frame, and others end together.
 */
export const lineUp = (clips: { role: RecordingRole; clip: Clip }[], at: string): Timeline | null => {
    if (clips.length === 0) {
        return null;
    }
    const first = (clip: Clip) => clip.frames[0]?.timestamp ?? 0;
    const last = (clip: Clip) => clip.frames.at(-1)?.timestamp ?? 0;
    const deaths = clips.map(({ clip }) => clip.settings.death);
    let shifts: number[];
    let death: number | null = null;
    if (deaths.every((each) => each !== undefined)) {
        death = Math.max(...clips.map(({ clip }) => (clip.settings.death ?? 0) - first(clip)));
        shifts = clips.map(({ clip }) => (death ?? 0) - (clip.settings.death ?? 0));
    } else if (clips.every(({ clip }) => first(clip) >= EPOCH_FROM)) {
        const start = Math.min(...clips.map(({ clip }) => first(clip)));
        shifts = clips.map(() => -start);
        const stamped = deaths.find((each) => each !== undefined) ?? Date.parse(at) * 1000;
        death = stamped - start;
    } else {
        const longest = Math.max(...clips.map(({ clip }) => last(clip) - first(clip)));
        shifts = clips.map(({ clip }) => longest - last(clip));
    }
    const length = Math.max(...clips.map(({ clip }, index) => last(clip) + (shifts[index] ?? 0)));
    const drawn = death !== null && death >= 0 && death <= length ? death : length;
    return {
        tracks: clips.map(({ role, clip }, index) => ({ role, clip, shift: shifts[index] ?? 0 })),
        length,
        death: drawn,
        startsAt: Date.parse(at) - drawn / 1000,
    };
};
