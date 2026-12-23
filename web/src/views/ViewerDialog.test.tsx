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
        options: { disconnectOnPageLeave?: boolean };
        url?: string;
        token?: string;
        left: boolean;
        emit: (event: string, ...args: unknown[]) => void;
    }[],
    unreachable: false,
}));

const livekitClient = vi.hoisted(() => () => {
    class Room {
        url?: string;
        token?: string;
        left = false;
        handlers = new Map<string, Handler>();
        constructor(readonly options: { disconnectOnPageLeave?: boolean }) {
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
        DisconnectReason: { PARTICIPANT_REMOVED: 4, ROOM_DELETED: 5 },
        Room,
        RoomEvent: {
            TrackSubscribed: 'trackSubscribed',
            TrackUnsubscribed: 'trackUnsubscribed',
            Disconnected: 'disconnected',
        },
        Track: { Kind: { Video: 'video' } },
    };
});

vi.mock('livekit-client', livekitClient);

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

    drop() {
        act(() => {
            this.dispatchEvent(new Event('close'));
        });
    }
}

/** A video track the room hands the dialog, whose receiver says what came, unless it is `still`. */
const videoTrack = () => {
    let frames = 0;
    let bytes = 0;
    let at = 0;
    const track = {
        kind: 'video',
        still: false,
        attach: vi.fn(),
        detach: vi.fn(),
        getReceiverStats: () => {
            frames += track.still ? 0 : 20;
            bytes += track.still ? 0 : 125_000;
            at += 1000;
            return Promise.resolve({
                type: 'video',
                timestamp: at,
                framesDecoded: frames,
                bytesReceived: bytes,
                // A browser gives no size before the first frame it decodes.
                ...(frames > 0 && { frameWidth: 960, frameHeight: 540 }),
            });
        },
    };
    return track;
};

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const aSecond = async () => {
    act(() => vi.advanceTimersByTime(1000));
    await settle();
};

/** The page's own policy stops a connection to `blockedURI`. */
const block = (blockedURI: string) => {
    const refused = new Event('securitypolicyviolation');
    Object.assign(refused, { effectiveDirective: 'connect-src', blockedURI });
    act(() => {
        document.dispatchEvent(refused);
    });
};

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
        await aSecond();
        await aSecond();

        expect(track.attach).toHaveBeenCalledWith(expect.any(HTMLVideoElement));
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        expect(screen.getByText(en.views.size(960, 540))).toBeTruthy();
        expect(screen.getByText(en.views.frameRate(20))).toBeTruthy();
    });

    it('says so when this browser cannot reach the LiveKit server, however live the game is there', async () => {
        livekit.unreachable = true;
        const socket = await open();
        socket?.say(HELLO);
        await settle();
        expect(screen.getByText(en.views.unreachable)).toBeTruthy();

        socket?.say({ type: 'state', state: 'live' });
        expect(screen.getByText(en.views.unreachable)).toBeTruthy();
        expect(screen.queryByText(en.views.states.live)).toBeNull();
        expect(socket?.closed).toBe(true);
    });

    it('says so when LiveKit lets go of this browser during a view', async () => {
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        act(() => livekit.rooms[0]?.emit('disconnected'));

        expect(screen.getByText(en.views.unreachable)).toBeTruthy();
        expect(socket?.closed).toBe(true);
    });

    it('calls a view live once its picture comes, not as soon as the game says that it sends one', async () => {
        vi.useFakeTimers({ toFake: ['setInterval'] });
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        await aSecond();
        expect(screen.getByText(en.views.states.connecting)).toBeTruthy();

        const track = videoTrack();
        track.still = true;
        act(() => livekit.rooms[0]?.emit('trackSubscribed', track));
        await aSecond();
        expect(screen.getByText(en.views.states.connecting)).toBeTruthy();

        track.still = false;
        await aSecond();
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
    });

    it('pauses on the last picture once no other comes, and takes the view up again after', async () => {
        vi.useFakeTimers({ toFake: ['setInterval'] });
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        const room = livekit.rooms[0];
        const track = videoTrack();
        act(() => room?.emit('trackSubscribed', track));
        await aSecond();
        await aSecond();

        track.still = true;
        await aSecond();
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        await aSecond();
        expect(screen.getByText(en.views.states.stalled)).toBeTruthy();
        expect(screen.getByText(en.views.stalledHint)).toBeTruthy();
        expect(document.querySelector('video')?.className).not.toContain('hidden');

        track.still = false;
        await aSecond();
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        expect(screen.getByText(en.views.size(960, 540))).toBeTruthy();

        // Another room of the same name, once LiveKit itself started again: another track, counted anew.
        act(() => room?.emit('trackUnsubscribed', track));
        expect(screen.getByText(en.views.states.connecting)).toBeTruthy();
        expect(screen.queryByText(en.views.size(960, 540))).toBeNull();
        act(() => room?.emit('trackSubscribed', videoTrack()));
        await aSecond();
        await aSecond();
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        expect(screen.getByText(en.views.frameRate(20))).toBeTruthy();
    });

    it('goes on saying that Observer was lost, whatever LiveKit does after', async () => {
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        socket?.drop();
        expect(screen.getByText(en.views.lost)).toBeTruthy();
        expect(livekit.rooms[0]?.left).toBe(true);

        act(() => livekit.rooms[0]?.emit('disconnected'));
        expect(screen.getByText(en.views.lost)).toBeTruthy();
        expect(screen.queryByText(en.views.unreachable)).toBeNull();
    });

    it('stays in the room when the browser asks whether to leave the page, as the answer may be no', async () => {
        const socket = await open();
        socket?.say(HELLO);
        await settle();

        expect(livekit.rooms[0]?.options.disconnectOnPageLeave).toBe(false);
    });

    it('leaves it to Observer to say why the view ended when it closes the room', async () => {
        const socket = await open();
        socket?.say(HELLO);
        socket?.say({ type: 'state', state: 'live' });
        await settle();
        act(() => livekit.rooms[0]?.emit('disconnected', 5));
        expect(screen.queryByText(en.views.unreachable)).toBeNull();

        socket?.say({ type: 'ended', reason: 'left' });
        expect(screen.getByText(en.views.ended.left('Ada'))).toBeTruthy();
    });

    it.each(['wss://live.example.com/rtc', 'https://live.example.com/rtc/validate', 'wss'])(
        'asks to load the page again when it is the page that may not connect to the LiveKit server: %s',
        async (blocked) => {
            const socket = await open();
            socket?.say(HELLO);
            await settle();
            block(blocked);

            expect(screen.getByText(en.views.outdated)).toBeTruthy();
            expect(screen.getByRole('button', { name: en.common.reload })).toBeTruthy();
            expect(livekit.rooms[0]?.left).toBe(true);
            expect(socket?.closed).toBe(true);
        },
    );

    it('goes on when the page may not connect to a server that is not the one of the view', async () => {
        const socket = await open();
        socket?.say(HELLO);
        await settle();
        block('wss://region.example.com/rtc');
        block('inline');

        expect(screen.queryByText(en.views.outdated)).toBeNull();
        expect(livekit.rooms[0]?.left).toBe(false);
        expect(socket?.closed).toBe(false);
    });

    it("asks to load the page again when LiveKit's client is gone, as after an update of Observer", async () => {
        vi.doMock('livekit-client', () => Promise.reject(new Error('not found')));
        const socket = await open();
        socket?.say(HELLO);
        await settle();
        await settle();
        vi.doMock('livekit-client', livekitClient);

        expect(screen.getByText(en.views.unloaded)).toBeTruthy();
        expect(screen.getByRole('button', { name: en.common.reload })).toBeTruthy();
        expect(socket?.closed).toBe(true);
    });

    it('says why a view could not begin, and why it ended, and leaves it', async () => {
        const refused = await open();
        refused?.say({ type: 'refused', error: { code: 'too_many_views', params: { max: 3 } } });
        expect(screen.getByText(en.errors.too_many_views({ max: 3 }))).toBeTruthy();
        cleanup();

        const ended = await open();
        ended?.say(HELLO);
        await settle();
        ended?.say({ type: 'ended', reason: 'left' });
        expect(screen.getByText(en.views.ended.left('Ada'))).toBeTruthy();
        expect(screen.queryByRole('button', { name: en.common.reload })).toBeNull();
        expect(livekit.rooms[0]?.left).toBe(true);
        expect(ended?.closed).toBe(true);
    });

    it('asks to load the page again when a view ends because the LiveKit server was changed', async () => {
        const socket = await open();
        socket?.say({ type: 'ended', reason: 'livekitChanged' });

        expect(screen.getByText(en.views.ended.livekitChanged())).toBeTruthy();
        expect(screen.getByRole('button', { name: en.common.reload })).toBeTruthy();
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
