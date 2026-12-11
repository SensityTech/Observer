import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { meQuery } from '../api/auth';
import type { Me } from '../api/generated/Me';
import type { NodeEntry } from '../api/generated/NodeEntry';
import type { NodeList } from '../api/generated/NodeList';
import type { ServerList } from '../api/generated/ServerList';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import {
    currentPlace,
    currentServer,
    DEFAULT_SERVER,
    serverPath,
    setCurrentPlace,
    setCurrentServer,
} from './current';
import { ServerSwitcher } from './ServerSwitcher';

const entry = (id: string, name: string, state: ServerList['servers'][number]['state']) => ({
    id,
    name,
    version: 1,
    createdAt: '2026-12-07T08:00:00Z',
    state,
    permissions: '1',
});

const node = (id: string, name: string, state: NodeEntry['state'], servers: string[]): NodeEntry => ({
    id,
    name,
    state,
    since: '2026-12-08T01:00:00Z',
    version: '0.9.0',
    servers: servers.map((server) => ({
        id: server,
        name: server.toUpperCase(),
        state: 'online',
        permissions: '1',
    })),
    key: 'ab12 cd34 ef56 7890',
    pairingExpiresAt: null,
    createdAt: '2026-12-07T08:00:00Z',
    permissions: '1',
    updateRequestedAt: null,
    updateTo: null,
});

/** The paths the panel asked the API for, in order. */
const askedPaths = () => vi.mocked(fetch).mock.calls.map(([url]) => String(url));

/**
 * The switcher, the API answering `list` for the servers and `nodes` for a hub's, or that it is
 * none: only a hub says so in its list, and has nodes to answer.
 */
const shown = (
    list: Omit<ServerList, 'hub'>,
    client = new QueryClient({ defaultOptions: { queries: { retry: false } } }),
    nodes: NodeList | null = null,
) => {
    vi.stubGlobal(
        'fetch',
        vi.fn(async (url: string) => {
            if (!url.endsWith('/api/nodes')) {
                return Response.json({ ...list, hub: nodes !== null });
            }
            return nodes === null
                ? Response.json({ code: 'feature_disabled' }, { status: 404 })
                : Response.json(nodes);
        }),
    );
    return render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <ServerSwitcher />
            </QueryClientProvider>
        </I18nProvider>,
    );
};

describe('ServerSwitcher', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        setCurrentServer(DEFAULT_SERVER);
    });

    it('should stay out of the rail while Observer runs one server', async () => {
        const { queryByLabelText } = shown({
            servers: [entry('default', 'Server', 'online')],
            several: false,
        });

        await waitFor(() => expect(fetch).toHaveBeenCalled());
        expect(queryByLabelText(en.shell.serverSwitch)).toBeNull();
    });

    it('should show another server once chosen, and say which do not run', async () => {
        const { findByLabelText, getByRole } = shown({
            servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', null)],
            several: true,
        });

        const select = (await findByLabelText(en.shell.serverSwitch)) as HTMLSelectElement;
        expect(getByRole('option', { name: en.shell.serverIdle('Test') })).not.toBeNull();
        fireEvent.change(select, { target: { value: 'test' } });

        expect(currentServer()).toBe('test');
        expect(localStorage.getItem('observer.server')).toBe('test');
    });

    it('should keep the account as it shows another server, and drop what the previous one showed', async () => {
        const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
        const me: Me = {
            id: 1,
            username: 'ada',
            isOwner: true,
            permissions: '1',
            mustChangePassword: false,
            twoFactor: false,
            mustSetUpTwoFactor: false,
            discord: false,
            language: null,
        };
        client.setQueryData(meQuery.queryKey, me);
        client.setQueryData(['players'], ['shown on the first server']);
        client.setQueryData(['servers', 'default', 'setup', 'discovery'], ['a folder of the first host']);
        const { findByLabelText } = shown(
            {
                servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', 'online')],
                several: true,
            },
            client,
        );

        const select = (await findByLabelText(en.shell.serverSwitch)) as HTMLSelectElement;
        fireEvent.change(select, { target: { value: 'test' } });

        expect(client.getQueryData(meQuery.queryKey)).toBe(me);
        expect(client.getQueryData(['players'])).toBeUndefined();
        expect(client.getQueryData(['servers', 'default', 'setup', 'discovery'])).toBeUndefined();
    });

    it('should show the first server the account may see when the one shown is not among them', async () => {
        const { findByLabelText } = shown({
            servers: [entry('test', 'Test', 'online'), entry('staging', 'Staging', 'stopped')],
            several: true,
        });

        await findByLabelText(en.shell.serverSwitch);
        await waitFor(() => expect(currentServer()).toBe('test'));
    });

    it('should go back to the first server when the one shown is gone', async () => {
        setCurrentServer('gone');
        const { findByLabelText } = shown({
            servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', 'stopped')],
            several: true,
        });

        await findByLabelText(en.shell.serverSwitch);
        expect(currentServer()).toBe(DEFAULT_SERVER);
    });

    it('should never ask an Observer that is no hub for its nodes, which it would answer with a 404', async () => {
        shown({
            servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', null)],
            several: true,
        });
        await waitFor(() => expect(askedPaths()).toContain('/api/servers'));
        await act(() => new Promise((resolve) => setTimeout(resolve, 0)));

        expect(askedPaths()).not.toContain('/api/nodes');
    });

    it("should offer a hub's nodes, then the servers of the node chosen, whose calls go through the hub", async () => {
        const { findByLabelText, getByRole } = shown(
            { servers: [entry('default', 'Los Santos', 'online')], several: false },
            undefined,
            {
                nodes: [
                    node('paris', 'Paris', 'online', ['main', 'test']),
                    node('lyon', 'Lyon', 'offline', ['main']),
                    node('nice', 'Nice', 'pairing', []),
                ],
            },
        );

        const nodes = (await findByLabelText(en.shell.nodeSwitch)) as HTMLSelectElement;
        expect(getByRole('option', { name: en.shell.thisObserver })).not.toBeNull();
        expect(getByRole('option', { name: en.shell.nodeAway('Lyon', 'offline') })).not.toBeNull();
        expect(() => getByRole('option', { name: 'Nice' })).toThrow();
        fireEvent.change(nodes, { target: { value: 'paris' } });

        expect(currentPlace()).toEqual({ node: 'paris', server: 'main' });
        expect(serverPath('/console')).toBe('/nodes/paris/servers/main/console');
        const servers = (await findByLabelText(en.shell.serverSwitch)) as HTMLSelectElement;
        fireEvent.change(servers, { target: { value: 'test' } });
        expect(currentPlace()).toEqual({ node: 'paris', server: 'test' });

        fireEvent.change(nodes, { target: { value: '' } });
        expect(currentPlace()).toEqual({ node: null, server: 'default' });
        expect(serverPath('/console')).toBe('/servers/default/console');
    });

    it("should show an account that holds nothing here the first node's server it holds something on", async () => {
        const { findByLabelText, getByRole } = shown({ servers: [], several: true }, undefined, {
            nodes: [node('paris', 'Paris', 'online', ['main'])],
        });

        await findByLabelText(en.shell.nodeSwitch);
        await waitFor(() => expect(currentPlace()).toEqual({ node: 'paris', server: 'main' }));
        expect(() => getByRole('option', { name: en.shell.thisObserver })).toThrow();
    });

    it("should go back to this Observer's servers once the node shown is gone, or the hub turned off", async () => {
        setCurrentPlace({ node: 'gone', server: 'main' });
        shown({ servers: [entry('default', 'Los Santos', 'online')], several: false }, undefined, {
            nodes: [node('paris', 'Paris', 'online', ['main'])],
        });
        await waitFor(() => expect(currentPlace()).toEqual({ node: null, server: 'default' }));
        cleanup();

        setCurrentPlace({ node: 'paris', server: 'main' });
        shown({ servers: [entry('default', 'Los Santos', 'online')], several: false });
        await waitFor(() => expect(currentPlace()).toEqual({ node: null, server: 'default' }));
        expect(localStorage.getItem('observer.node')).toBeNull();
    });
});
