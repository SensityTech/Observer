import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';

import type { NodeList } from '../api/generated/NodeList';
import { nodesQuery } from '../api/nodes';
import { useRealtime, useTopic } from '../live/context';
import { useCurrentPlace } from './current';
import { useNodes } from './places';

/**
 * Keeps the hub's list of nodes current from its topic, for the switcher, the Nodes settings and
 * the account's permissions on a node. A node shown that comes back online, or whose link a newer
 * one replaced, has its topics followed again: the hub ended them with the link they went through.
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

    const shown = place.node === null ? undefined : nodes?.nodes.find((node) => node.id === place.node);
    const state = shown?.state ?? null;
    // Online, `since` is when its link connected: another value is another link.
    const since = shown?.since ?? null;
    const seen = useRef({ node: place.node, state, since });
    useEffect(() => {
        const before = seen.current;
        seen.current = { node: place.node, state, since };
        const linked = state === 'online' && (before.state !== 'online' || before.since !== since);
        if (place.node !== null && before.node === place.node && before.state !== null && linked) {
            live.refollow();
        }
    }, [live, place.node, state, since]);
    return null;
}
