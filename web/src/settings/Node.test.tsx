import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { NodeLink } from '../api/generated/NodeLink';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const node = en.settings.node;

beforeAll(() => {
    // jsdom has the element but not its modal methods.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
});

/** The API, answering each `METHOD /path` from `routes`; anything else is not found. */
const serve = (routes: Record<string, (body: unknown) => Response>) => {
    const sent: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            const body: unknown = init.body === undefined ? undefined : JSON.parse(String(init.body));
            sent.push({ route, body });
            const answer = routes[route];
            return answer ? answer(body) : Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const LINK: NodeLink = {
    hub: null,
    settings: { hostCode: true, loopbackPanel: false },
};

const PAIRED: NodeLink = {
    hub: {
        url: 'wss://hub.example.com:40131',
        node: 'paris',
        hubKey: 'af91 c240 c644 fa8b',
        pinnedCertificate: true,
        pairedAt: '2026-12-08T01:00:00Z',
        link: 'revoked',
        since: '2026-12-08T01:10:00Z',
        error: 'node_not_paired',
        auditPending: 3,
    },
    settings: { hostCode: true, loopbackPanel: false },
};

describe('Node settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should pair with the string the hub showed', async () => {
        const sent = serve({
            'GET /settings/node': () => Response.json(LINK),
            'POST /settings/node/pair': () => Response.json(PAIRED),
        });
        await openSettings('/settings/node');

        fireEvent.click(screen.getByRole('button', { name: node.pairButton }));
        expect(await screen.findByText(node.pairingMissing)).not.toBeNull();
        fireEvent.change(screen.getByLabelText(node.pairing), {
            target: { value: '  observer-pair:1:abc \n' },
        });
        fireEvent.click(screen.getByRole('button', { name: node.pairButton }));

        await screen.findByText(node.paired('wss://hub.example.com:40131'));
        expect(sent.find(({ route }) => route === 'POST /settings/node/pair')?.body).toEqual({
            pairing: 'observer-pair:1:abc',
        });
        expect(screen.getByText(node.links.revoked)).not.toBeNull();
        expect(screen.getByText(node.revokedAbout)).not.toBeNull();
        expect(screen.getByText('af91 c240 c644 fa8b')).not.toBeNull();
    });

    it('should keep host code from the hub once saved', async () => {
        const sent = serve({
            'GET /settings/node': () => Response.json(PAIRED),
            'PUT /settings/node': (body) => Response.json({ ...PAIRED, settings: body }),
        });
        await openSettings('/settings/node');

        fireEvent.click(screen.getByRole('switch', { name: en.settings.items.nodeHostCode.label }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await screen.findByText(node.saved);
        expect(sent.find(({ route }) => route === 'PUT /settings/node')?.body).toEqual({
            hostCode: false,
            loopbackPanel: false,
        });
    });

    it('should ask before keeping the panel to its host, from a browser elsewhere', async () => {
        vi.stubGlobal('location', { ...window.location, hostname: 'panel.example.com' });
        const sent = serve({
            'GET /settings/node': () => Response.json(PAIRED),
            'PUT /settings/node': (body) => Response.json({ ...PAIRED, settings: body }),
        });
        await openSettings('/settings/node');

        fireEvent.click(screen.getByRole('switch', { name: en.settings.items.nodeLoopbackPanel.label }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));
        const dialog = await screen.findByRole('alertdialog', { name: node.awayTitle });
        expect(sent.some(({ route }) => route === 'PUT /settings/node')).toBe(false);
        fireEvent.click(within(dialog).getByRole('button', { name: node.awayConfirm }));

        await screen.findByText(node.saved);
        expect(sent.find(({ route }) => route === 'PUT /settings/node')?.body).toEqual({
            hostCode: true,
            loopbackPanel: true,
        });
    });
});

describe('Node settings, a link settling', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        vi.useRealTimers();
    });

    it('should read the link again until it is up, then stop', async () => {
        vi.useFakeTimers({ shouldAdvanceTime: true });
        const hub = PAIRED.hub as NonNullable<NodeLink['hub']>;
        const links: NodeLink[] = [
            { ...PAIRED, hub: { ...hub, link: 'connecting', error: null } },
            { ...PAIRED, hub: { ...hub, link: 'online', error: null } },
        ];
        const sent = serve({ 'GET /settings/node': () => Response.json(links.shift() ?? links[0]) });
        await openSettings('/settings/node');

        expect(screen.getByText(node.links.connecting)).not.toBeNull();
        await vi.advanceTimersByTimeAsync(3_500);
        expect(await screen.findByText(node.links.online)).not.toBeNull();
        await vi.advanceTimersByTimeAsync(10_000);

        expect(sent.filter(({ route }) => route === 'GET /settings/node')).toHaveLength(2);
    });
});
