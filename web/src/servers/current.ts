import { useSyncExternalStore } from 'react';

/** The first server of every Observer, the one the panel shows until another is chosen. */
export const DEFAULT_SERVER = 'default';

/** Where the panel looks: a server of this Observer, or one of a node's on a hub. */
export type Place = { readonly node: string | null; readonly server: string };

const SERVER_KEY = 'observer.server';
const NODE_KEY = 'observer.node';
const listeners = new Set<() => void>();

const stored = (): Place => {
    try {
        return {
            node: localStorage.getItem(NODE_KEY),
            server: localStorage.getItem(SERVER_KEY) ?? DEFAULT_SERVER,
        };
    } catch {
        return { node: null, server: DEFAULT_SERVER };
    }
};

let current = stored();

/** The place the panel shows, whose server's routes the API calls go to. */
export const currentPlace = () => current;

/** The server shown, of this Observer or of the node shown. */
export const currentServer = () => current.server;

/** Shows another place; what the panel shows of the previous one is the caller's to drop. */
export const setCurrentPlace = (place: Place) => {
    if (place.node === current.node && place.server === current.server) {
        return;
    }
    current = { node: place.node, server: place.server };
    try {
        localStorage.setItem(SERVER_KEY, place.server);
        if (place.node === null) {
            localStorage.removeItem(NODE_KEY);
        } else {
            localStorage.setItem(NODE_KEY, place.node);
        }
    } catch {
        // A browser that refuses storage keeps the choice for this tab only.
    }
    for (const listener of listeners) {
        listener();
    }
};

/** Shows another server of this Observer. */
export const setCurrentServer = (id: string) => setCurrentPlace({ node: null, server: id });

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
};

export const useCurrentPlace = () => useSyncExternalStore(subscribe, currentPlace);

/** Whether the place shown is a node's server, whose features and host are the node's own. */
export const useOnNode = () => useSyncExternalStore(subscribe, currentPlace).node !== null;

/** The server shown; on a node, `useCurrentPlace` says which. */
export const useCurrentServer = () => useSyncExternalStore(subscribe, currentServer);

/** Follows the place shown, for what is not a component: the live socket. */
export const onServerChange = subscribe;

/** A key that differs between any two places. */
export const placeKey = (place: Place) =>
    place.node === null ? place.server : `${place.node}/${place.server}`;

/** The API path `rest` of the server shown, through the hub's relay for a node's. */
export const serverPath = (rest: string) => {
    const server = `/servers/${encodeURIComponent(current.server)}${rest}`;
    return current.node === null ? server : `/nodes/${encodeURIComponent(current.node)}${server}`;
};
