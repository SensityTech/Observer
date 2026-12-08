import { queryOptions } from '@tanstack/react-query';

import { ApiError, getJson, send } from './client';
import type { NodeEntry } from './generated/NodeEntry';
import type { NodeLink } from './generated/NodeLink';
import type { NodeList } from './generated/NodeList';
import type { NodePairing } from './generated/NodePairing';
import type { NodeSettings } from './generated/NodeSettings';
import { serversQuery } from './servers';

const off = (error: unknown) => error instanceof ApiError && error.code === 'feature_disabled';

/**
 * A hub's nodes, null where the hub feature does not run. The `nodes` topic keeps it current once
 * read; this read is for before the socket, after it was down, and after a change.
 */
export const nodesQuery = queryOptions({
    queryKey: ['nodes'],
    queryFn: async ({ signal, client }): Promise<NodeList | null> => {
        // Asked only where the hub runs: anywhere else the route answers 404, which the browser
        // logs on every page. The list of servers says, to every account.
        if (!(await client.fetchQuery(serversQuery)).hub) {
            return null;
        }
        try {
            return await getJson<NodeList>('/nodes', signal);
        } catch (error) {
            if (off(error)) {
                return null;
            }
            throw error;
        }
    },
    staleTime: Infinity,
});

const node = (id: string) => `/nodes/${encodeURIComponent(id)}`;

export const addNode = (id: string, name: string) => send<NodePairing>('POST', '/nodes', { id, name });
/** A new pairing string for a node; the one it replaces no longer pairs. */
export const renewPairing = (id: string) => send<NodePairing>('POST', `${node(id)}/pairing`);
export const removeNode = (id: string) => send('DELETE', node(id));
/** Asks a node behind the hub's version to run it, which it does if its owner lets the hub. */
export const requestNodeUpdate = (id: string) => send<NodeEntry>('POST', `${node(id)}/update`);

/** What `valid_id` on the server takes, as for a server's id. */
export const MAX_NODE_ID = 32;
export const MAX_NODE_NAME = 64;

/** Whether a node's servers can be reached through the hub now. */
export const reachable = (entry: Pick<NodeEntry, 'state'>) => entry.state === 'online';

/** How often a link that is neither up nor refused is read again, to show it settle. */
const LINK_SETTLING_MS = 3_000;

/** This Observer as a node: its hub and what it allows it. Null where the node feature does not run. */
export const nodeLinkQuery = queryOptions({
    queryKey: ['node-link'],
    queryFn: async ({ signal }): Promise<NodeLink | null> => {
        try {
            return await getJson<NodeLink>('/settings/node', signal);
        } catch (error) {
            if (off(error)) {
                return null;
            }
            throw error;
        }
    },
    refetchInterval: (query) => {
        const link = query.state.data?.hub?.link;
        return link === undefined || link === 'online' || link === 'revoked' ? false : LINK_SETTLING_MS;
    },
});

const LINK = '/settings/node';

export const pairWithHub = (pairing: string) => send<NodeLink>('POST', `${LINK}/pair`, { pairing });
export const unpairFromHub = () => send<NodeLink>('DELETE', `${LINK}/pair`);
export const changeNodeSettings = (settings: NodeSettings) => send<NodeLink>('PUT', LINK, settings);
