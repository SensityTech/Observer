import { useEffect, useState, type RefObject } from 'react';

import { openView } from '../api/views';
import type { ApiError } from '../api/generated/ApiError';
import type { PlayerViewEnd } from '../api/generated/PlayerViewEnd';
import type { PlayerViewMessage } from '../api/generated/PlayerViewMessage';
import { readRecord, type StreamSettings } from './records';

export type ViewPhase =
    'connecting' | 'asking' | 'live' | 'stalled' | 'ended' | 'refused' | 'lost' | 'browser';

export type ViewStream = {
    phase: ViewPhase;
    /** When the view ends at the latest, once Observer said. */
    until: string | null;
    reason: PlayerViewEnd | null;
    refusal: ApiError | null;
    viewers: number | null;
    size: { width: number; height: number } | null;
    fps: number | null;
    bytesPerSecond: number | null;
};

// The game sends its frames four times a second. Each is decoded at its own time, this long after the
// first one came, so that the next batch is in before the last frame of one is due.
const PLAYOUT_DELAY_MS = 400;
// Further behind or ahead than this, the view takes its time from the frames it holds again.
const RESYNC_AFTER_MS = 1000;

type Chunk = { type: 'key' | 'delta'; timestamp: number; data: Uint8Array };

const START: ViewStream = {
    phase: 'connecting',
    until: null,
    reason: null,
    refusal: null,
    viewers: null,
    size: null,
    fps: null,
    bytesPerSecond: null,
};

/**
 * The view of the player under `netId`, decoded into `canvas` while the component lives: the socket
 * opens with it and closes with it, which is when Observer records that the viewer stopped.
 */
export function useViewStream(netId: number, canvas: RefObject<HTMLCanvasElement | null>): ViewStream {
    const [stream, setStream] = useState<ViewStream>(() =>
        typeof VideoDecoder === 'undefined' ? { ...START, phase: 'browser' } : START,
    );

    useEffect(() => {
        if (typeof VideoDecoder === 'undefined') {
            return;
        }
        let socket: WebSocket | null = null;
        let gone = false;
        // Ended or refused, the socket's close that follows is no lost connection.
        let over = false;
        let decoder: VideoDecoder | null = null;
        let config: VideoDecoderConfig | null = null;
        // Frames need the key frame before them: after a new configuration or an error, they wait.
        let waitingKey = true;
        let frames = 0;
        let bytes = 0;
        let pending: Chunk[] = [];
        // What to add to a frame's timestamp, in milliseconds, to get the moment it is due.
        let offset: number | null = null;
        let painting = 0;
        const update = (change: Partial<ViewStream>) => setStream((current) => ({ ...current, ...change }));

        const draw = (frame: VideoFrame) => {
            const target = canvas.current;
            if (target !== null) {
                if (target.width !== frame.displayWidth || target.height !== frame.displayHeight) {
                    target.width = frame.displayWidth;
                    target.height = frame.displayHeight;
                }
                target.getContext('2d')?.drawImage(frame, 0, 0);
            }
            frame.close();
            frames += 1;
        };
        const configure = (settings: StreamSettings) => {
            decoder?.close();
            config = {
                codec: settings.codec,
                codedWidth: settings.width,
                codedHeight: settings.height,
                optimizeForLatency: true,
            };
            decoder = new VideoDecoder({
                output: draw,
                error: () => {
                    // A frame the decoder could not take: start again from the next key frame.
                    waitingKey = true;
                    decoder = null;
                },
            });
            decoder.configure(config);
            waitingKey = true;
            pending = [];
            offset = null;
            update({ size: { width: settings.width, height: settings.height } });
        };
        const decode = ({ type, timestamp, data }: Chunk) => {
            if (type === 'delta' && waitingKey) {
                return;
            }
            if (decoder === null && config !== null) {
                decoder = new VideoDecoder({ output: draw, error: () => (decoder = null) });
                decoder.configure(config);
            }
            if (decoder === null || decoder.state !== 'configured') {
                return;
            }
            waitingKey = false;
            decoder.decode(new EncodedVideoChunk({ type, timestamp, data }));
        };
        const play = (now: number) => {
            painting = requestAnimationFrame(play);
            const first = pending[0];
            if (first === undefined) {
                return;
            }
            let base = offset;
            if (base === null || first.timestamp / 1000 + base - now > PLAYOUT_DELAY_MS + RESYNC_AFTER_MS) {
                base = now + PLAYOUT_DELAY_MS - first.timestamp / 1000;
            } else if (now - (first.timestamp / 1000 + base) > RESYNC_AFTER_MS) {
                base = now + PLAYOUT_DELAY_MS - (pending.at(-1) ?? first).timestamp / 1000;
            }
            offset = base;
            let next = pending[0];
            while (next !== undefined && next.timestamp / 1000 + base <= now) {
                pending.shift();
                decode(next);
                next = pending[0];
            }
        };
        painting = requestAnimationFrame(play);
        const message = (text: string) => {
            let parsed: PlayerViewMessage;
            try {
                parsed = JSON.parse(text) as PlayerViewMessage;
            } catch {
                return;
            }
            switch (parsed.type) {
                case 'hello':
                    update({ until: parsed.until });
                    break;
                case 'state':
                    update({ phase: parsed.state });
                    break;
                case 'viewers':
                    update({ viewers: parsed.count });
                    break;
                case 'ended':
                    over = true;
                    update({ phase: 'ended', reason: parsed.reason });
                    break;
                case 'refused':
                    over = true;
                    update({ phase: 'refused', refusal: parsed.error });
                    break;
            }
        };
        const receive = (event: MessageEvent<unknown>) => {
            if (typeof event.data === 'string') {
                message(event.data);
                return;
            }
            if (!(event.data instanceof ArrayBuffer)) {
                return;
            }
            bytes += event.data.byteLength;
            const record = readRecord(event.data);
            if (record === null) {
                return;
            }
            if (record.kind === 'settings') {
                configure(record.settings);
            } else if (config !== null) {
                pending.push({
                    type: record.kind === 'key' ? 'key' : 'delta',
                    timestamp: record.timestamp,
                    data: record.data,
                });
            }
        };

        const tally = window.setInterval(() => {
            const fps = frames;
            const bytesPerSecond = bytes;
            frames = 0;
            bytes = 0;
            setStream((current) =>
                current.fps === fps && current.bytesPerSecond === bytesPerSecond
                    ? current
                    : { ...current, fps, bytesPerSecond },
            );
        }, 1000);

        void openView(netId).then(
            (opened) => {
                if (gone) {
                    opened?.close();
                    return;
                }
                if (opened === null) {
                    update({ phase: 'lost' });
                    return;
                }
                socket = opened;
                socket.addEventListener('message', receive);
                socket.addEventListener('close', () => {
                    if (!gone && !over) {
                        update({ phase: 'lost' });
                    }
                });
            },
            () => {
                if (!gone) {
                    update({ phase: 'lost' });
                }
            },
        );

        return () => {
            gone = true;
            cancelAnimationFrame(painting);
            window.clearInterval(tally);
            socket?.close();
            if (decoder !== null && decoder.state !== 'closed') {
                decoder.close();
            }
        };
    }, [netId, canvas]);

    return stream;
}
