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
    // Cut off from LiveKit for now, which Observer does not know: it goes on saying that the view is live.
    const [cut, setCut] = useState(false);

    useEffect(() => {
        if (!canReceive()) {
            return;
        }
        let socket: WebSocket | null = null;
        let room: Room | null = null;
        let track: RemoteVideoTrack | null = null;
        let gone = false;
        // Ended, refused or out of LiveKit's reach: nothing said after that counts.
        let over = false;
        let last: { at: number; frames: number; bytes: number } | null = null;
        // LiveKit's client tries to get back to its server, for up to a minute.
        let retrying = false;
        const update = (change: Partial<ViewStream>) => setStream((current) => ({ ...current, ...change }));

        // No picture can come: leaving at once spares the player's game from sending it.
        const fail = (phase: 'unreachable' | 'outdated') => {
            if (gone || over) {
                return;
            }
            over = true;
            socket?.close();
            void room?.disconnect();
            update({ phase });
        };
        const forbidden = ({ effectiveDirective }: SecurityPolicyViolationEvent) => {
            if (effectiveDirective === 'connect-src') {
                fail('outdated');
            }
        };
        // LiveKit's client loads with the first view, not with the panel.
        const join = async (url: string, token: string) => {
            const { DisconnectReason, Room, RoomEvent, Track } = await import('livekit-client');
            if (gone) {
                return;
            }
            const joined = new Room({ adaptiveStream: false, dynacast: false });
            room = joined;
            document.addEventListener('securitypolicyviolation', forbidden);
            joined.on(RoomEvent.Disconnected, (reason) => {
                // Observer closed the room, or put this browser out of it: its own socket says why.
                const byObserver =
                    reason === DisconnectReason.ROOM_DELETED ||
                    reason === DisconnectReason.PARTICIPANT_REMOVED;
                if (!byObserver) {
                    fail('unreachable');
                }
            });
            // The picture may still come while only the signal is lost: the tally says whether it does.
            joined.on(RoomEvent.SignalReconnecting, () => {
                retrying = true;
            });
            joined.on(RoomEvent.Reconnecting, () => {
                retrying = true;
                setCut(true);
            });
            joined.on(RoomEvent.Reconnected, () => {
                retrying = false;
                setCut(false);
            });
            joined.on(RoomEvent.TrackSubscribed, (subscribed: RemoteTrack) => {
                if (subscribed.kind !== Track.Kind.Video || video.current === null) {
                    return;
                }
                last = null;
                track = subscribed as RemoteVideoTrack;
                track.attach(video.current);
            });
            joined.on(RoomEvent.TrackUnsubscribed, (unsubscribed) => {
                if (unsubscribed === track) {
                    track.detach();
                    track = null;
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
                    join(parsed.livekit.url, parsed.livekit.token).catch(() => fail('unreachable'));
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

        // What the picture is, at how many frames and bytes a second, from what WebRTC received.
        const tally = window.setInterval(() => {
            const watched = track;
            if (watched === null) {
                return;
            }
            void watched.getReceiverStats().then((stats) => {
                if (stats === undefined || gone) {
                    return;
                }
                const now = {
                    at: stats.timestamp,
                    frames: stats.framesDecoded,
                    bytes: stats.bytesReceived ?? 0,
                };
                const before = last;
                last = now;
                const size =
                    stats.frameWidth !== undefined && stats.frameHeight !== undefined
                        ? { width: stats.frameWidth, height: stats.frameHeight }
                        : null;
                if (before === null || now.at <= before.at) {
                    update({ size });
                    return;
                }
                setCut(retrying && now.frames === before.frames);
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
                    update({ phase: 'lost' });
                    return;
                }
                socket = opened;
                socket.addEventListener('message', (event: MessageEvent<unknown>) => {
                    if (typeof event.data === 'string') {
                        message(event.data);
                    }
                });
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
            window.clearInterval(tally);
            document.removeEventListener('securitypolicyviolation', forbidden);
            socket?.close();
            track?.detach();
            void room?.disconnect();
        };
    }, [netId, video]);

    return cut && stream.phase === 'live' ? { ...stream, phase: 'connecting' } : stream;
}
