import { useEffect, useRef, useState, type RefObject } from 'react';

import type { RecordingRole } from '../api/recordings';
import type { ClipFrame, Timeline, Track } from './clip';

export const SPEEDS = [1, 2, 4] as const;
export type Speed = (typeof SPEEDS)[number];

export type PlaybackState = { position: number; playing: boolean; speed: Speed };

export type Playback = PlaybackState & {
    play: () => void;
    pause: () => void;
    seek: (position: number) => void;
    setSpeed: (speed: Speed) => void;
};

type Screen = {
    draw: (role: RecordingRole, frame: VideoFrame) => void;
    clear: (role: RecordingRole) => void;
};

type Lane = {
    track: Track;
    config: VideoDecoderConfig;
    decoder: VideoDecoder | null;
    /** The next frame to decode. */
    next: number;
    /** After a seek, the frames decoded on the way to it are not drawn. */
    drawFrom: number;
};

const dueAt = (lane: Lane, frame: ClipFrame) => frame.timestamp + lane.track.shift;

/**
 * Plays a recording's views on one clock: each frame is decoded when the clock reaches it, and a
 * seek decodes from the key frame before the new time without drawing the frames on the way.
 */
export class PlaybackEngine {
    position = 0;
    playing = false;
    speed: Speed = 1;
    private last: number | null = null;
    private readonly lanes: Lane[];

    constructor(
        private readonly timeline: Timeline,
        private readonly screen: Screen,
    ) {
        this.lanes = timeline.tracks.map((track) => ({
            track,
            config: {
                codec: track.clip.settings.codec,
                codedWidth: track.clip.settings.width,
                codedHeight: track.clip.settings.height,
            },
            decoder: null,
            next: 0,
            drawFrom: 0,
        }));
    }

    state(): PlaybackState {
        return { position: this.position, playing: this.playing, speed: this.speed };
    }

    play() {
        if (this.position >= this.timeline.length) {
            this.seek(0);
        }
        this.playing = true;
        this.last = null;
    }

    pause() {
        this.playing = false;
    }

    /** Moves the clock to `now`, an animation frame's time in milliseconds, and decodes what is due. */
    tick(now: number) {
        if (this.playing) {
            if (this.last !== null) {
                this.position = Math.min(
                    this.timeline.length,
                    this.position + (now - this.last) * 1000 * this.speed,
                );
            }
            this.last = now;
            if (this.position >= this.timeline.length) {
                this.playing = false;
            }
        }
        for (const lane of this.lanes) {
            this.feed(lane);
        }
    }

    seek(position: number) {
        this.position = Math.max(0, Math.min(this.timeline.length, position));
        this.last = null;
        for (const lane of this.lanes) {
            const { frames } = lane.track.clip;
            let shown: ClipFrame | undefined;
            let key = 0;
            for (const [index, frame] of frames.entries()) {
                if (dueAt(lane, frame) > this.position) {
                    break;
                }
                shown = frame;
                if (frame.type === 'key') {
                    key = index;
                }
            }
            this.stop(lane);
            lane.next = key;
            if (shown === undefined) {
                lane.drawFrom = 0;
                this.screen.clear(lane.track.role);
            } else {
                lane.drawFrom = dueAt(lane, shown);
                this.feed(lane);
            }
        }
    }

    close() {
        this.playing = false;
        for (const lane of this.lanes) {
            this.stop(lane);
        }
    }

    private stop(lane: Lane) {
        if (lane.decoder !== null && lane.decoder.state !== 'closed') {
            lane.decoder.close();
        }
        lane.decoder = null;
    }

    private feed(lane: Lane) {
        const { frames } = lane.track.clip;
        let frame = frames[lane.next];
        while (frame !== undefined && dueAt(lane, frame) <= this.position) {
            this.decode(lane, frame);
            lane.next += 1;
            frame = frames[lane.next];
        }
    }

    private decode(lane: Lane, frame: ClipFrame) {
        if (lane.decoder === null) {
            if (frame.type === 'delta') {
                return;
            }
            const drawFrom = lane.drawFrom;
            const decoder: VideoDecoder = new VideoDecoder({
                output: (picture) => {
                    if (lane.decoder !== decoder || picture.timestamp + lane.track.shift < drawFrom) {
                        picture.close();
                        return;
                    }
                    this.screen.draw(lane.track.role, picture);
                },
                // A frame the decoder could not take: it starts again from the next key frame.
                error: () => {
                    if (lane.decoder === decoder) {
                        lane.decoder = null;
                    }
                },
            });
            decoder.configure(lane.config);
            lane.decoder = decoder;
        }
        if (lane.decoder.state !== 'configured') {
            return;
        }
        lane.decoder.decode(
            new EncodedVideoChunk({ type: frame.type, timestamp: frame.timestamp, data: frame.data }),
        );
    }
}

/** The recording's views, drawn into the canvases of their roles while the component lives. */
export function usePlayback(
    timeline: Timeline | null,
    canvases: Record<RecordingRole, RefObject<HTMLCanvasElement | null>>,
): Playback {
    const [state, setState] = useState<PlaybackState>({ position: 0, playing: false, speed: 1 });
    const engine = useRef<PlaybackEngine | null>(null);

    useEffect(() => {
        if (timeline === null || typeof VideoDecoder === 'undefined') {
            return;
        }
        const playing = new PlaybackEngine(timeline, {
            draw: (role, frame) => {
                const target = canvases[role].current;
                if (target !== null) {
                    if (target.width !== frame.displayWidth || target.height !== frame.displayHeight) {
                        target.width = frame.displayWidth;
                        target.height = frame.displayHeight;
                    }
                    target.getContext('2d')?.drawImage(frame, 0, 0);
                }
                frame.close();
            },
            clear: (role) => {
                const target = canvases[role].current;
                target?.getContext('2d')?.clearRect(0, 0, target.width, target.height);
            },
        });
        engine.current = playing;
        playing.seek(0);
        playing.play();
        let shown = '';
        let painting = 0;
        const paint = (now: number) => {
            painting = requestAnimationFrame(paint);
            playing.tick(now);
            const next = playing.state();
            // A tenth of a second is as fine as the time and the bar show it.
            const key = `${Math.floor(next.position / 100_000)} ${next.playing} ${next.speed}`;
            if (key !== shown) {
                shown = key;
                setState(next);
            }
        };
        painting = requestAnimationFrame(paint);
        return () => {
            cancelAnimationFrame(painting);
            playing.close();
            engine.current = null;
        };
    }, [timeline, canvases]);

    const act = (change: (playing: PlaybackEngine) => void) => {
        const playing = engine.current;
        if (playing !== null) {
            change(playing);
            setState(playing.state());
        }
    };
    return {
        ...state,
        play: () => act((playing) => playing.play()),
        pause: () => act((playing) => playing.pause()),
        seek: (position) => act((playing) => playing.seek(position)),
        setSpeed: (speed) =>
            act((playing) => {
                playing.speed = speed;
            }),
    };
}
