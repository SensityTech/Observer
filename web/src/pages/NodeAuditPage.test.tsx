import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Outlet,
    RouterProvider,
} from '@tanstack/react-router';
import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { NodeAuditEntry } from '../api/generated/NodeAuditEntry';
import type { NodeList } from '../api/generated/NodeList';
import { nodeAuditQuery } from '../api/nodeAudit';
import { nodesQuery } from '../api/nodes';
import { I18nProvider } from '../i18n/I18nProvider';
import { NodeAuditPage } from './NodeAuditPage';

const copy = (id: number, action: string, server: string | null): NodeAuditEntry => ({
    id,
    node: 'paris',
    seq: id,
    at: '2026-12-08T01:00:00.000Z',
    actorKind: 'hub',
    actorId: 7,
    actorName: 'hub:ada',
    ip: '192.0.2.9',
    userAgent: 'observer-hub',
    action,
    target: null,
    outcome: 'success',
    details: {},
    server,
    receivedAt: '2026-12-08T01:00:02.000Z',
});

const NODES: NodeList = {
    nodes: [
        {
            id: 'paris',
            name: 'Paris',
            state: 'online',
            since: null,
            version: '0.5.0',
            servers: [{ id: 'default', name: 'Main', state: 'online', permissions: '2' }],
            key: 'af91 c240 c644 fa8b',
            pairingExpiresAt: null,
            createdAt: '2026-12-08T00:00:00Z',
            permissions: '2',
            updateRequestedAt: null,
            updateTo: null,
        },
    ],
};

afterEach(cleanup);

describe('NodeAuditPage', () => {
    it("names each copy's node and server, and an action this hub does not know as the node wrote it", async () => {
        const client = new QueryClient({
            defaultOptions: { queries: { staleTime: Infinity, retry: false } },
        });
        client.setQueryData(nodesQuery.queryKey, NODES);
        client.setQueryData(nodeAuditQuery({}).queryKey, {
            pages: [
                {
                    entries: [
                        copy(2, 'launch_settings_changed', 'default'),
                        copy(1, 'something_newer', null),
                    ],
                    next: null,
                },
            ],
            pageParams: [undefined],
        });

        const root = createRootRoute({ component: Outlet });
        const router = createRouter({
            routeTree: root.addChildren([
                createRoute({ getParentRoute: () => root, path: '/audit/nodes', component: NodeAuditPage }),
            ]),
            history: createMemoryHistory({ initialEntries: ['/audit/nodes'] }),
        });
        const view = render(
            <QueryClientProvider client={client}>
                <I18nProvider>
                    <RouterProvider router={router} />
                </I18nProvider>
            </QueryClientProvider>,
        );

        const rows = await view.findAllByRole('row');
        expect(rows).toHaveLength(3);
        expect(rows[1]?.textContent).toContain('Paris');
        expect(rows[1]?.textContent).toContain('Main');
        expect(rows[1]?.textContent).toContain('hub:ada');
        expect(rows[2]?.textContent).toContain('something_newer');
        expect(view.getByText('All 2 entries shown')).toBeTruthy();
        expect(view.getByRole('button', { name: 'Nodes', pressed: true })).toBeTruthy();
    });
});
