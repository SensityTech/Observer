import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';

import type { NodeList } from '../api/generated/NodeList';
import { nodesQuery } from '../api/nodes';
import { useRealtime, useTopic } from '../live/context';
import { useCurrentPlace } from './current';
import { useNodes } from './places';

/**
 * Keeps the hub's list of nodes current from its topic, for the switcher, the Nodes settings and
 * the account's permissions on a node. A node shown that comes back online has its topics followed
 * again: the hub ended them as it went.
 */
export function NodesFeed() {
    const client = useQueryClient();
    const live = useRealtime();
    const nodes = useNodes();
    const place = useCurrentPlace();
    const hub = nodes !== null && nodes !== undefined;
    const put = (list: NodeList) => client.setQueryData(nodesQuery.queryKey, list);
    useTopic(
        'nodes',
        {
            snapshot: put,
            event: put,
            // The hub turned off: the list says so once read again.
            refused: () => void client.invalidateQueries({ queryKey: nodesQuery.queryKey }),
        },
        hub,
    );

    const state =
        place.node === null ? null : (nodes?.nodes.find((node) => node.id === place.node)?.state ?? null);
    const seen = useRef({ node: place.node, state });
    useEffect(() => {
        const before = seen.current;
        seen.current = { node: place.node, state };
        const back = before.state !== null && before.state !== 'online' && state === 'online';
        if (place.node !== null && before.node === place.node && back) {
            live.refollow();
        }
    }, [live, place.node, state]);
    return null;
}
