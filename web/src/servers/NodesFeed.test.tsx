import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { NodeEntry } from '../api/generated/NodeEntry';
import type { NodeList } from '../api/generated/NodeList';
import { nodesQuery } from '../api/nodes';
import { LiveContext } from '../live/context';
import type { Realtime } from '../live/realtime';
import { DEFAULT_SERVER, setCurrentPlace, setCurrentServer } from './current';
import { NodesFeed } from './NodesFeed';

const paris = (state: NodeEntry['state'], since: string): NodeEntry => ({
    id: 'paris',
    name: 'Paris',
    state,
    since,
    version: '0.1.0',
    servers: [{ id: 'default', name: 'Server', state: 'online', permissions: 'fffff' }],
    key: 'ab12 cd34 ef56 7890',
    pairingExpiresAt: null,
    createdAt: '2026-12-07T08:00:00Z',
    permissions: 'fffff',
    updateRequestedAt: null,
    updateTo: null,
});

/** The feed on node paris's server, the list as the topic last gave it; how often the topics started over. */
const feed = () => {
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });
    const live = { watch: vi.fn(() => () => {}), refollow: vi.fn() };
    // React Query tells its watchers on a later task: each list is seen before the next comes.
    const list = (...nodes: NodeEntry[]) => {
        const given: NodeList = { nodes };
        return act(async () => {
            client.setQueryData(nodesQuery.queryKey, given);
            await new Promise((resolve) => setTimeout(resolve, 0));
        });
    };
    setCurrentPlace({ node: 'paris', server: 'default' });
    const first: NodeList = { nodes: [paris('online', '2026-12-08T01:00:00Z')] };
    client.setQueryData(nodesQuery.queryKey, first);
    render(
        <QueryClientProvider client={client}>
            <LiveContext value={live as unknown as Realtime}>
                <NodesFeed />
            </LiveContext>
        </QueryClientProvider>,
    );
    return { list, refollow: live.refollow };
};

describe('NodesFeed', () => {
    afterEach(() => {
        cleanup();
        setCurrentServer(DEFAULT_SERVER);
    });

    it("should follow the shown node's topics again once it is back online", async () => {
        const { list, refollow } = feed();

        await list(paris('offline', '2026-12-08T01:05:00Z'));
        expect(refollow).not.toHaveBeenCalled();
        await list(paris('online', '2026-12-08T01:06:00Z'));

        await waitFor(() => expect(refollow).toHaveBeenCalledOnce());
    });

    it('should follow them again when a newer link replaced the one they went through, the node online throughout', async () => {
        const { list, refollow } = feed();

        await list(paris('online', '2026-12-08T01:00:00Z'));
        expect(refollow).not.toHaveBeenCalled();
        await list(paris('online', '2026-12-08T01:07:00Z'));

        await waitFor(() => expect(refollow).toHaveBeenCalledOnce());
    });
});
