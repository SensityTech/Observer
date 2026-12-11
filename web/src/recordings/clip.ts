import type { RecordingRole } from '../api/recordings';
import { readRecords, type StreamSettings } from '../views/records';

export type ClipFrame = { type: 'key' | 'delta'; timestamp: number; data: Uint8Array };

/** One player's recorded view: what to configure the decoder with, then frames from a key frame on. */
export type Clip = { settings: StreamSettings; frames: ClipFrame[] };

/** What a game records at when its recording says nothing of it (the contract's fixed quality). */
export const RECORDED: StreamSettings = { codec: 'vp8', width: 640, height: 360 };

// Timestamps at or past this many microseconds count from the Unix epoch (September 2001): two games
// then share a clock. Below it, each counts from its own start and only the ends can be lined up.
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
 * The views of one recording on a single time. Games that stamp their frames on the epoch line up
 * frame by frame, and the death sits at the recording's moment; otherwise each view ends at the end.
 */
export const lineUp = (clips: { role: RecordingRole; clip: Clip }[], at: string): Timeline | null => {
    if (clips.length === 0) {
        return null;
    }
    const first = (clip: Clip) => clip.frames[0]?.timestamp ?? 0;
    const last = (clip: Clip) => clip.frames.at(-1)?.timestamp ?? 0;
    const died = Date.parse(at) * 1000;
    if (clips.every(({ clip }) => first(clip) >= EPOCH_FROM)) {
        const start = Math.min(...clips.map(({ clip }) => first(clip)));
        const end = Math.max(...clips.map(({ clip }) => last(clip)));
        const length = end - start;
        return {
            tracks: clips.map(({ role, clip }) => ({ role, clip, shift: -start })),
            length,
            death: died >= start && died <= end ? died - start : length,
            startsAt: start / 1000,
        };
    }
    const length = Math.max(...clips.map(({ clip }) => last(clip) - first(clip)));
    return {
        tracks: clips.map(({ role, clip }) => ({ role, clip, shift: length - last(clip) })),
        length,
        death: length,
        startsAt: (died - length) / 1000,
    };
};
