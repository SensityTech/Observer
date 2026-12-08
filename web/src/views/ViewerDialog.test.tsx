import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { record, settingsRecord } from './fixtures';
import { ViewerDialog } from './ViewerDialog';

/** The view's socket, which the test speaks for. */
class FakeSocket extends EventTarget {
    static opened: FakeSocket[] = [];
    binaryType = 'blob';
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
        const message = new MessageEvent('message', {
            data: data instanceof ArrayBuffer ? data : JSON.stringify(data),
        });
        act(() => {
            this.dispatchEvent(message);
        });
    }
}

/** What reaches the decoder, in order. */
let decoded: string[] = [];

class FakeDecoder {
    state = 'unconfigured';
    configure() {
        this.state = 'configured';
    }
    decode(chunk: { type: string }) {
        decoded.push(chunk.type);
    }
    close() {
        this.state = 'closed';
    }
}

class FakeChunk {
    readonly type: string;
    constructor({ type }: { type: string }) {
        this.type = type;
    }
}

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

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
        decoded = [];
        vi.stubGlobal('WebSocket', FakeSocket);
        vi.stubGlobal('VideoDecoder', FakeDecoder);
        vi.stubGlobal('EncodedVideoChunk', FakeChunk);
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('opens the view of the player under their server id, with the ticket and its protocol', async () => {
        const socket = await open();

        expect(socket?.url).toBe('ws://localhost:3000/api/servers/default/views/4?ticket=ticket');
        expect(socket?.protocol).toBe('observer.view.v1');
        expect(screen.getByText(en.views.states.connecting)).toBeTruthy();
        expect(screen.getByText(en.views.privacy('Ada'))).toBeTruthy();
    });

    it('decodes from the first key frame once the settings came', async () => {
        const socket = await open();
        socket?.say({ type: 'hello', netId: 4, name: 'Ada', until: '2026-12-07T12:30:00Z' });
        socket?.say({ type: 'state', state: 'live' });
        socket?.say(record(0, 0, new Uint8Array([1])));
        socket?.say(settingsRecord({ codec: 'vp8', width: 960, height: 540 }));
        socket?.say(record(0, 1, new Uint8Array([2])));
        socket?.say(record(1, 2, new Uint8Array([3])));
        socket?.say(record(0, 3, new Uint8Array([4])));

        expect(decoded).toEqual(['key', 'delta']);
        expect(screen.getByText(en.views.states.live)).toBeTruthy();
        expect(screen.getByText(en.views.size(960, 540))).toBeTruthy();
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

    it('closes the socket when the dialog goes, which ends the watching', async () => {
        const socket = await open();
        cleanup();
        expect(socket?.closed).toBe(true);
    });

    it('says so in a browser without WebCodecs', async () => {
        vi.stubGlobal('VideoDecoder', undefined);
        await open();
        expect(screen.getByText(en.views.browser)).toBeTruthy();
        expect(FakeSocket.opened).toHaveLength(0);
    });
});
