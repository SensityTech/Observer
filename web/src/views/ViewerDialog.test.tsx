import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { ViewerDialog } from './ViewerDialog';

type Handler = (...args: unknown[]) => void;

/** The rooms the dialog joined, and whether the next one fails to connect. */
const livekit = vi.hoisted(() => ({
    rooms: [] as {
        url?: string;
        token?: string;
        left: boolean;
        emit: (event: string, ...args: unknown[]) => void;
    }[],
    unreachable: false,
}));

vi.mock('livekit-client', () => {
    class Room {
        url?: string;
        token?: string;
        left = false;
        handlers = new Map<string, Handler>();
        constructor() {
            livekit.rooms.push(this);
        }
        on(event: string, handler: Handler) {
            this.handlers.set(event, handler);
            return this;
        }
        connect(url: string, token: string) {
            this.url = url;
            this.token = token;
            return livekit.unreachable ? Promise.reject(new Error('unreachable')) : Promise.resolve();
        }
        disconnect() {
            this.left = true;
            return Promise.resolve();
        }
        emit(event: string, ...args: unknown[]) {
            this.handlers.get(event)?.(...args);
        }
    }
    return {
        Room,
        RoomEvent: { TrackSubscribed: 'trackSubscribed', TrackUnsubscribed: 'trackUnsubscribed' },
        Track: { Kind: { Video: 'video' } },
    };
});

/** The view's socket, which the test speaks for. */
class FakeSocket extends EventTarget {
    static opened: FakeSocket[] = [];
    closed = false;

    constructor(
        readonly url: string,
        readonly protocol: string,
    ) {
        super();
        FakeSocket.opened.push(this);
    }

    close() {
        this.closed = true;
    }

    say(data: unknown) {
        const message = new MessageEvent('message', { data: JSON.stringify(data) });
        act(() => {
            this.dispatchEvent(message);
        });
    }
}

/** A video track the room hands the dialog, whose receiver says what came. */
const videoTrack = () => {
    let frames = 0;
    let bytes = 0;
    let at = 0;
    return {
        kind: 'video',
        attach: vi.fn(),
        detach: vi.fn(),
        getReceiverStats: () => {
            frames += 20;
            bytes += 125_000;
            at += 1000;
            return Promise.resolve({
                type: 'video',
                timestamp: at,
                framesDecoded: frames,
                bytesReceived: bytes,
                frameWidth: 960,
                frameHeight: 540,
            });
        },
    };
};

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const HELLO = {
    type: 'hello',
    netId: 4,
    name: 'Ada',
    until: '2026-12-07T12:30:00Z',
    livekit: { url: 'wss://live.example.com', token: 'viewer token' },
};

const open = async () => {
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: RequestInfo | URL) => {
            const url = new URL(String(input), 'http://localhost');
            if (url.pathname === '/api/auth/ws-ticket') {
                return Response.json({ ticket: 'ticket' });
            }
            return Response.json({ views: [], limits: { players: 3, viewers: 10, minutes: 30 } });
        }),
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <ViewerDialog watched={{ netId: 4, name: 'Ada' }} onClose={() => {}} />
            </QueryClientProvider>
        </I18nProvider>,
    );
    await settle();
    await settle();
    return FakeSocket.opened.at(-1);
};

describe('ViewerDialog', () => {
    beforeAll(() => {
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

    beforeEach(() => {
        FakeSocket.opened = [];
        livekit.rooms = [];
        livekit.unreachable = false;
        vi.stubGlobal('WebSocket', FakeSocket);
        vi.stubGlobal('RTCPeerConnection', vi.fn());
    });

    afterEach(() => {
        cleanup();
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('opens the view of the player under their server id, with the ticket and its protocol', async () => {
        const socket = await open();

        expect(socket?.url).toBe('ws://localhost:3000/api/servers/default/views/4?ticket=ticket');
        expect(socket?.protocol).toBe('observer.view.v2');
        expect(screen.getByText(en.views.states.connecting)).toBeTruthy();
        expect(screen.getByText(en.views.privacy('Ada'))).toBeTruthy();
    });

    it('joins the room the hello names and shows the video LiveKit sends, with what it measures', async () => {
        vi.useFakeTimers({ toFake: ['setInterval'] });
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        const room = livekit.rooms[0];
        expect(room?.url).toBe('wss://live.example.com');
        expect(room?.token).toBe('viewer token');

        const track = videoTrack();
        act(() => room?.emit('trackSubscribed', track));
        act(() => vi.advanceTimersByTime(1000));
        await settle();
        act(() => vi.advanceTimersByTime(1000));
        await settle();

        expect(track.attach).toHaveBeenCalledWith(expect.any(HTMLVideoElement));
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        expect(screen.getByText(en.views.size(960, 540))).toBeTruthy();
        expect(screen.getByText(en.views.frameRate(20))).toBeTruthy();
    });

    it('says so when this browser cannot reach the LiveKit server', async () => {
        livekit.unreachable = true;
        const socket = await open();
        socket?.say(HELLO);
        await settle();

        expect(screen.getByText(en.views.unreachable)).toBeTruthy();
    });

    it('says why a view could not begin, and why it ended', async () => {
        const refused = await open();
        refused?.say({ type: 'refused', error: { code: 'too_many_views', params: { max: 3 } } });
        expect(screen.getByText(en.errors.too_many_views({ max: 3 }))).toBeTruthy();
        cleanup();

        const ended = await open();
        ended?.say({ type: 'ended', reason: 'left' });
        expect(screen.getByText(en.views.ended.left('Ada'))).toBeTruthy();
    });

    it('closes the socket and leaves the room when the dialog goes, which ends the watching', async () => {
        const socket = await open();
        socket?.say(HELLO);
        await settle();
        cleanup();
        expect(socket?.closed).toBe(true);
        expect(livekit.rooms[0]?.left).toBe(true);
    });

    it('says so in a browser without WebRTC', async () => {
        vi.stubGlobal('RTCPeerConnection', undefined);
        await open();
        expect(screen.getByText(en.views.browser)).toBeTruthy();
        expect(FakeSocket.opened).toHaveLength(0);
    });
});
