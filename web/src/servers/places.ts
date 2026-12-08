import { useQuery } from '@tanstack/react-query';

import type { NodeEntry } from '../api/generated/NodeEntry';
import type { NodeList } from '../api/generated/NodeList';
import type { ServerList } from '../api/generated/ServerList';
import { nodesQuery } from '../api/nodes';
import { serversQuery } from '../api/servers';
import { DEFAULT_SERVER, useCurrentPlace, type Place } from './current';

/**
 * The place to show once the lists say `place` is gone: a server removed, a node removed, or the
 * hub turned off, gives way to the first server of what is left, this Observer's at last. An
 * account that holds nothing on this Observer's servers goes to the first node's server it holds
 * something on. A list not read yet keeps the place.
 */
export const resolvePlace = (
    place: Place,
    servers: ServerList | undefined,
    nodes: NodeList | null | undefined,
): Place => {
    const local = (): Place => {
        const here = servers?.servers[0]?.id;
        const there =
            servers?.servers.length === 0 ? nodes?.nodes.find((node) => node.servers.length > 0) : undefined;
        const first = there?.servers[0];
        return there === undefined || first === undefined
            ? { node: null, server: here ?? DEFAULT_SERVER }
            : { node: there.id, server: first.id };
    };
    if (place.node === null) {
        return servers === undefined || servers.servers.some((server) => server.id === place.server)
            ? place
            : local();
    }
    if (nodes === undefined) {
        return place;
    }
    const node = nodes?.nodes.find((each) => each.id === place.node);
    if (node === undefined) {
        return local();
    }
    if (node.servers.some((server) => server.id === place.server)) {
        return place;
    }
    const first = node.servers[0];
    return first === undefined ? local() : { node: node.id, server: first.id };
};

/** The hub's nodes: null where this Observer is no hub, undefined until read. */
export const useNodes = (enabled = true) => useQuery({ ...nodesQuery, enabled }).data;

/** The node shown, or null on this Observer's own servers and until the list is read. */
export const useShownNode = (): NodeEntry | null => {
    const place = useCurrentPlace();
    const nodes = useNodes(place.node !== null);
    return nodes?.nodes.find((node) => node.id === place.node) ?? null;
};

/** The servers of the place shown: this Observer's, or the node's as it last said. */
export const useShownServers = (): readonly { id: string; name: string }[] | undefined => {
    const place = useCurrentPlace();
    const servers = useQuery(serversQuery).data;
    const nodes = useNodes(place.node !== null);
    return place.node === null
        ? servers?.servers
        : nodes?.nodes.find((node) => node.id === place.node)?.servers;
};
