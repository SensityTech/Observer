import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { NodeEntry } from '../api/generated/NodeEntry';
import { en } from '../i18n/english';
import { openSettings, OWNER } from './fixtures';

const nodes = en.settings.nodes;

beforeAll(() => {
    // jsdom has the element but not its modal methods.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
});

const entry = (overrides: Partial<NodeEntry>): NodeEntry => ({
    id: 'paris',
    name: 'Paris',
    state: 'online',
    since: '2026-12-08T01:00:00Z',
    version: '0.1.0',
    servers: [{ id: 'main', name: 'Main', state: 'online', permissions: 'fffff' }],
    key: 'ab12 cd34 ef56 7890',
    pairingExpiresAt: null,
    createdAt: '2026-12-07T08:00:00Z',
    permissions: 'fffff',
    updateRequestedAt: null,
    updateTo: null,
    ...overrides,
});

const hubServers = () => Response.json({ servers: [], several: false, hub: true });

/**
 * The API, answering each `METHOD /path` from `routes`; anything else is not found. The list of
 * servers says this Observer is a hub unless `routes` says otherwise.
 */
const serve = (routes: Record<string, (body: unknown) => Response>) => {
    const sent: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            const body: unknown = init.body === undefined ? undefined : JSON.parse(String(init.body));
            sent.push({ route, body });
            const answer = routes[route] ?? (route === 'GET /servers' ? hubServers : undefined);
            return answer ? answer(body) : Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

/** The row of the node of that name. */
const rowOf = (name: string) => {
    const row = screen.getByText(name).closest('li');
    if (row === null) {
        throw new Error(`no row for ${name}`);
    }
    return row;
};

describe('Nodes settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should say how to make this Observer a hub while it is none, without asking it for nodes', async () => {
        const sent = serve({
            'GET /servers': () => Response.json({ servers: [], several: false, hub: false }),
        });
        await openSettings('/settings/nodes');

        expect(await screen.findByText(nodes.off)).not.toBeNull();
        expect(screen.queryByRole('button', { name: nodes.addButton })).toBeNull();
        expect(sent.some(({ route }) => route === 'GET /nodes')).toBe(false);
    });

    it("should list each node with its state, its key and its servers' last known states", async () => {
        serve({
            'GET /nodes': () =>
                Response.json({
                    nodes: [
                        entry({}),
                        entry({ id: 'lyon', name: 'Lyon', state: 'offline', key: '1111 2222 3333 4444' }),
                        entry({
                            id: 'nice',
                            name: 'Nice',
                            state: 'pairing',
                            key: null,
                            servers: [],
                            pairingExpiresAt: '2000-01-01T00:00:00Z',
                        }),
                    ],
                }),
        });
        await openSettings('/settings/nodes');

        const [list] = within(screen.getByRole('region', { name: nodes.list })).getAllByRole('list');
        if (list === undefined) {
            throw new Error('no list of nodes');
        }
        const rows = within(list)
            .getAllByRole('listitem')
            .filter((item) => item.parentElement === list);
        expect(rows).toHaveLength(3);
        const [paris, lyon, nice] = rows as [HTMLElement, HTMLElement, HTMLElement];
        expect(within(paris).getByText(nodes.states.online)).not.toBeNull();
        expect(within(paris).getByText(/key ab12 cd34 ef56 7890/)).not.toBeNull();
        expect(within(lyon).getByText(nodes.states.offline)).not.toBeNull();
        expect(within(lyon).getByText(nodes.lastServers)).not.toBeNull();
        // Its string ran out though no event said so.
        expect(within(nice).getByText(nodes.states.expired)).not.toBeNull();
        expect(within(nice).getByText(nodes.expired)).not.toBeNull();
    });

    it('should show the pairing string of a node added once, and forget it when closed', async () => {
        const sent = serve({
            'GET /nodes': () => Response.json({ nodes: [] }),
            'POST /nodes': (body) =>
                Response.json(
                    {
                        node: entry({
                            ...(body as { id: string; name: string }),
                            state: 'pairing',
                            key: null,
                        }),
                        pairing: 'observer-pair:1:eyJ1cmwiOiJ3c3M6Ly9odWIifQ',
                        expiresAt: '2026-12-08T02:00:00Z',
                    },
                    { status: 201 },
                ),
        });
        await openSettings('/settings/nodes');

        expect(screen.getByText(nodes.empty)).not.toBeNull();
        fireEvent.change(screen.getByLabelText(nodes.name), { target: { value: 'Paris' } });
        fireEvent.change(screen.getByLabelText(nodes.id), { target: { value: 'Paris-1' } });
        fireEvent.click(screen.getByRole('button', { name: nodes.addButton }));

        const dialog = await screen.findByRole('dialog', { name: nodes.pairing.title('Paris') });
        expect(sent.find(({ route }) => route === 'POST /nodes')?.body).toEqual({
            id: 'paris-1',
            name: 'Paris',
        });
        expect(within(dialog).getByDisplayValue('observer-pair:1:eyJ1cmwiOiJ3c3M6Ly9odWIifQ')).not.toBeNull();
        fireEvent.click(within(dialog).getByRole('button', { name: nodes.pairing.done }));
        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
        expect(screen.queryByDisplayValue(/observer-pair/)).toBeNull();
    });

    it('should offer to update only a node behind the hub, and ask it once confirmed', async () => {
        const behind = entry({
            state: 'outdated',
            version: '0.0.9',
            since: '2026-12-08T04:00:00Z',
            updateTo: '0.1.0',
        });
        const newer = entry({ id: 'nice', name: 'Nice', state: 'outdated', version: '0.2.0' });
        const sent = serve({
            'GET /nodes': () =>
                Response.json({ nodes: [behind, newer, entry({ id: 'lyon', name: 'Lyon' })] }),
            'POST /nodes/paris/update': () =>
                Response.json({ ...behind, updateRequestedAt: '2026-12-08T05:00:00Z' }),
        });
        await openSettings('/settings/nodes');

        const asks = screen.getAllByRole('button', { name: nodes.askUpdate });
        expect(asks).toHaveLength(1);
        expect(within(rowOf('Paris')).getByText(nodes.behind('0.0.9', '0.1.0'))).not.toBeNull();
        expect(within(rowOf('Nice')).getByText(nodes.outdated('0.2.0'))).not.toBeNull();
        fireEvent.click(asks[0]!);

        const dialog = await screen.findByRole('dialog', { name: nodes.updateTitle('Paris', '0.1.0') });
        expect(within(dialog).getByText(nodes.updateAbout('Paris', '0.0.9', '0.1.0'))).not.toBeNull();
        expect(within(dialog).getByText(nodes.updateOnly('0.1.0'))).not.toBeNull();
        expect(sent.some(({ route }) => route === 'POST /nodes/paris/update')).toBe(false);
        fireEvent.click(within(dialog).getByRole('button', { name: nodes.updateConfirm }));

        await screen.findByText(nodes.updateAsked('Paris'));
        expect(sent.filter(({ route }) => route === 'POST /nodes/paris/update')).toHaveLength(1);
        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
        // The row says so at once, the live topic or not, and offers no second request.
        expect(
            within(rowOf('Paris')).getByText(/^Asked on .* to run Observer 0\.1\.0: the node hears it/),
        ).not.toBeNull();
        expect(screen.queryByRole('button', { name: nodes.askUpdate })).toBeNull();
    });

    it("should offer no update to an account that is not the hub's owner, whatever it holds", async () => {
        const sent = serve({
            'GET /nodes': () =>
                Response.json({ nodes: [entry({ state: 'outdated', version: '0.0.9', updateTo: '0.1.0' })] }),
        });
        await openSettings('/settings/nodes', {
            me: { ...OWNER, id: 2, username: 'grace', isOwner: false, permissions: '7ffffffffff' },
        });

        expect(await screen.findByText(en.settings.ownerOnly)).not.toBeNull();
        expect(screen.queryByRole('button', { name: nodes.askUpdate })).toBeNull();
        expect(sent.some(({ route }) => route.startsWith('POST'))).toBe(false);
    });

    it('should ask nothing when the request is cancelled', async () => {
        const sent = serve({
            'GET /nodes': () =>
                Response.json({ nodes: [entry({ state: 'outdated', version: '0.0.9', updateTo: '0.1.0' })] }),
        });
        await openSettings('/settings/nodes');

        fireEvent.click(screen.getByRole('button', { name: nodes.askUpdate }));
        const dialog = await screen.findByRole('dialog', { name: nodes.updateTitle('Paris', '0.1.0') });
        fireEvent.click(within(dialog).getByRole('button', { name: en.common.cancel }));

        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
        expect(sent.some(({ route }) => route.startsWith('POST'))).toBe(false);
    });

    it("should say in the panel's words why the hub refused the request", async () => {
        serve({
            'GET /nodes': () =>
                Response.json({ nodes: [entry({ state: 'outdated', version: '0.0.9', updateTo: '0.1.0' })] }),
            'POST /nodes/paris/update': () =>
                Response.json({ code: 'node_up_to_date', params: { version: '0.1.0' } }, { status: 409 }),
        });
        await openSettings('/settings/nodes');

        fireEvent.click(screen.getByRole('button', { name: nodes.askUpdate }));
        const dialog = await screen.findByRole('dialog', { name: nodes.updateTitle('Paris', '0.1.0') });
        fireEvent.click(within(dialog).getByRole('button', { name: nodes.updateConfirm }));

        expect(await screen.findByText(en.errors.node_up_to_date({ version: '0.1.0' }))).not.toBeNull();
        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    });

    it('should tell a request the node has yet to hear from one it was told at its last try', async () => {
        serve({
            'GET /nodes': () =>
                Response.json({
                    nodes: [
                        entry({
                            state: 'outdated',
                            version: '0.0.9',
                            updateTo: '0.1.0',
                            since: '2026-12-08T04:00:00Z',
                            updateRequestedAt: '2026-12-08T05:00:00Z',
                        }),
                        entry({
                            id: 'lyon',
                            name: 'Lyon',
                            state: 'outdated',
                            version: '0.0.9',
                            updateTo: '0.1.0',
                            since: '2026-12-08T05:01:00Z',
                            updateRequestedAt: '2026-12-08T05:00:00Z',
                        }),
                    ],
                }),
        });
        await openSettings('/settings/nodes');

        expect(
            within(rowOf('Paris')).getByText(/the node hears it as it next tries to connect/),
        ).not.toBeNull();
        expect(within(rowOf('Lyon')).getByText(/and last told on .*its audit log says why/)).not.toBeNull();
        expect(screen.queryByRole('button', { name: nodes.askUpdate })).toBeNull();
    });

    it('should remove a node only once asked again', async () => {
        const sent = serve({
            'GET /nodes': () => Response.json({ nodes: [entry({})] }),
            'DELETE /nodes/paris': () => new Response(null, { status: 204 }),
        });
        await openSettings('/settings/nodes');

        fireEvent.click(screen.getByRole('button', { name: nodes.remove('Paris') }));
        const dialog = await screen.findByRole('alertdialog', { name: nodes.removeTitle('Paris') });
        expect(sent.some(({ route }) => route === 'DELETE /nodes/paris')).toBe(false);
        fireEvent.click(within(dialog).getByRole('button', { name: nodes.removeConfirm }));

        await screen.findByText(nodes.removed);
        expect(sent.some(({ route }) => route === 'DELETE /nodes/paris')).toBe(true);
        // Read again, the live topic or not.
        await waitFor(() => expect(sent.filter(({ route }) => route === 'GET /nodes')).toHaveLength(2));
    });
});
