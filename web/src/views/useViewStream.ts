import { useEffect, useState, type RefObject } from 'react';
import type { RemoteTrack, RemoteVideoTrack, Room } from 'livekit-client';

import { openView } from '../api/views';
import type { ApiError } from '../api/generated/ApiError';
import type { PlayerViewEnd } from '../api/generated/PlayerViewEnd';
import type { PlayerViewMessage } from '../api/generated/PlayerViewMessage';

export type ViewPhase =
    | 'connecting'
    | 'asking'
    | 'live'
    | 'stalled'
    | 'ended'
    | 'refused'
    | 'lost'
    | 'unreachable'
    /** The page's own policy forbids it the LiveKit server, which was set up or moved since it loaded. */
    | 'outdated'
    /** LiveKit's client could not be loaded: Observer has another one since it was updated. */
    | 'unloaded'
    | 'browser';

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

/** Whether this browser can receive a view: LiveKit's client needs WebRTC. */
const canReceive = () => typeof RTCPeerConnection !== 'undefined';

/** Seconds in a row without a new frame after which a picture is no longer live. */
const STILL_AFTER = 2;

/**
 * Whether what the page's policy blocked is the LiveKit server at `url`, by its socket or over HTTP.
 * Some browsers name no more of a blocked socket than its scheme.
 */
const isOf = (url: string, blocked: string) =>
    /^wss?$/.test(blocked) || (URL.canParse(blocked) && new URL(blocked).host === new URL(url).host);

/**
 * The view of the player under `netId`, shown in `video` while the component lives. Observer's
 * socket says where the view stands and where to join its room on the owner's LiveKit server; the
 * socket opens with the component and closes with it, which is when Observer records that the
 * viewer stopped.
 */
export function useViewStream(netId: number, video: RefObject<HTMLVideoElement | null>): ViewStream {
    const [stream, setStream] = useState<ViewStream>(() =>
        canReceive() ? START : { ...START, phase: 'browser' },
    );
    // Observer says that the game sends its view, not whether it reaches this browser.
    const [moving, setMoving] = useState(false);

    useEffect(() => {
        if (!canReceive()) {
            return;
        }
        let socket: WebSocket | null = null;
        let room: Room | null = null;
        let track: RemoteVideoTrack | null = null;
        let gone = false;
        // Ended, refused, or cut off from Observer or LiveKit: nothing said after that counts.
        let over = false;
        let last: { at: number; frames: number; bytes: number } | null = null;
        let still = 0;
        // Where the view's room is, once Observer said.
        let server: string | null = null;
        const update = (change: Partial<ViewStream>) => setStream((current) => ({ ...current, ...change }));

        // The first reason stays. Leaving at once spares the player's game from sending a view for nobody.
        const stop = (change: Partial<ViewStream>) => {
            if (gone || over) {
                return;
            }
            over = true;
            socket?.close();
            void room?.disconnect();
            update(change);
        };
        const forbidden = ({ effectiveDirective, blockedURI }: SecurityPolicyViolationEvent) => {
            if (effectiveDirective === 'connect-src' && server !== null && isOf(server, blockedURI)) {
                stop({ phase: 'outdated' });
            }
        };
        document.addEventListener('securitypolicyviolation', forbidden);
        // LiveKit's client loads with the first view, not with the panel.
        const join = async (url: string, token: string) => {
            server = url;
            const client = await import('livekit-client').catch(() => null);
            if (client === null) {
                stop({ phase: 'unloaded' });
                return;
            }
            if (gone || over) {
                return;
            }
            const { DisconnectReason, Room, RoomEvent, Track } = client;
            const joined = new Room({
                adaptiveStream: false,
                dynacast: false,
                // The browser may ask first, and the answer be to stay.
                disconnectOnPageLeave: false,
            });
            room = joined;
            joined.on(RoomEvent.Disconnected, (reason) => {
                // Observer closed the room, or put this browser out of it: its own socket says why.
                const byObserver =
                    reason === DisconnectReason.ROOM_DELETED ||
                    reason === DisconnectReason.PARTICIPANT_REMOVED;
                if (!byObserver) {
                    stop({ phase: 'unreachable' });
                }
            });
            joined.on(RoomEvent.TrackSubscribed, (subscribed: RemoteTrack) => {
                if (subscribed.kind !== Track.Kind.Video || video.current === null) {
                    return;
                }
                last = null;
                still = 0;
                track = subscribed as RemoteVideoTrack;
                track.attach(video.current);
            });
            joined.on(RoomEvent.TrackUnsubscribed, (unsubscribed) => {
                if (unsubscribed === track) {
                    track.detach();
                    track = null;
                    setMoving(false);
                    update({ size: null, fps: null, bytesPerSecond: null });
                }
            });
            await joined.connect(url, token, { autoSubscribe: true });
        };

        const message = (text: string) => {
            if (over) {
                return;
            }
            let parsed: PlayerViewMessage;
            try {
                parsed = JSON.parse(text) as PlayerViewMessage;
            } catch {
                return;
            }
            switch (parsed.type) {
                case 'hello':
                    update({ until: parsed.until });
                    join(parsed.livekit.url, parsed.livekit.token).catch(() =>
                        stop({ phase: 'unreachable' }),
                    );
                    break;
                case 'state':
                    update({ phase: parsed.state });
                    break;
                case 'viewers':
                    update({ viewers: parsed.count });
                    break;
                case 'ended':
                    stop({ phase: 'ended', reason: parsed.reason });
                    break;
                case 'refused':
                    stop({ phase: 'refused', refusal: parsed.error });
                    break;
            }
        };

        // What the picture is, at how many frames and bytes a second, from what WebRTC received.
        const tally = window.setInterval(() => {
            const watched = track;
            if (watched === null) {
                return;
            }
            void watched.getReceiverStats().then((stats) => {
                if (stats === undefined || gone || watched !== track) {
                    return;
                }
                const now = {
                    at: stats.timestamp,
                    frames: stats.framesDecoded,
                    bytes: stats.bytesReceived ?? 0,
                };
                const before = last;
                last = now;
                still = now.frames > (before?.frames ?? 0) ? 0 : still + 1;
                if (still === 0 || still >= STILL_AFTER) {
                    setMoving(still === 0);
                }
                const size =
                    stats.frameWidth !== undefined && stats.frameHeight !== undefined
                        ? { width: stats.frameWidth, height: stats.frameHeight }
                        : null;
                if (before === null || now.at <= before.at) {
                    update({ size });
                    return;
                }
                const seconds = (now.at - before.at) / 1000;
                update({
                    size,
                    fps: Math.round((now.frames - before.frames) / seconds),
                    bytesPerSecond: Math.round((now.bytes - before.bytes) / seconds),
                });
            });
        }, 1000);

        void openView(netId).then(
            (opened) => {
                if (gone) {
                    opened?.close();
                    return;
                }
                if (opened === null) {
                    stop({ phase: 'lost' });
                    return;
                }
                socket = opened;
                socket.addEventListener('message', (event: MessageEvent<unknown>) => {
                    if (typeof event.data === 'string') {
                        message(event.data);
                    }
                });
                socket.addEventListener('close', () => stop({ phase: 'lost' }));
            },
            () => stop({ phase: 'lost' }),
        );

        return () => {
            gone = true;
            window.clearInterval(tally);
            document.removeEventListener('securitypolicyviolation', forbidden);
            socket?.close();
            track?.detach();
            void room?.disconnect();
        };
    }, [netId, video]);

    if (stream.phase !== 'live' || moving) {
        return stream;
    }
    return { ...stream, phase: stream.size === null ? 'connecting' : 'stalled' };
}
