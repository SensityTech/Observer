import { useSyncExternalStore } from 'react';

/** The first server of every Observer, the one the panel shows until another is chosen. */
export const DEFAULT_SERVER = 'default';

const KEY = 'observer.server';
const listeners = new Set<() => void>();

const stored = (): string => {
    try {
        return localStorage.getItem(KEY) ?? DEFAULT_SERVER;
    } catch {
        return DEFAULT_SERVER;
    }
};

let current = stored();

/** The server the panel shows, whose routes the API calls go to. */
export const currentServer = () => current;

/** Shows another server; what the panel shows of the previous one is the caller's to drop. */
export const setCurrentServer = (id: string) => {
    if (id === current) {
        return;
    }
    current = id;
    try {
        localStorage.setItem(KEY, id);
    } catch {
        // A browser that refuses storage keeps the choice for this tab only.
    }
    for (const listener of listeners) {
        listener();
    }
};

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
};

export const useCurrentServer = () => useSyncExternalStore(subscribe, currentServer);

/** Follows the server shown, for what is not a component: the live socket. */
export const onServerChange = subscribe;

/** The API path `rest` of the server shown. */
export const serverPath = (rest: string) => `/servers/${encodeURIComponent(current)}${rest}`;
