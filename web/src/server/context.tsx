import { createContext, use, useState, type ReactNode } from 'react';

import type { ServerStatus } from '../api/generated/ServerStatus';
import { useTopic } from '../live/context';

type ServerStatusState = {
    /** Null until the topic's snapshot, and while the link is down. */
    status: ServerStatus | null;
    /** The server's name, kept while the link is down. */
    name: string | null;
    /** The account does not hold the dashboard permission the topic needs. */
    refused: boolean;
};

const UNKNOWN: ServerStatusState = { status: null, name: null, refused: false };

const known = (status: ServerStatus): ServerStatusState => ({ status, name: status.name, refused: false });

const ServerStatusContext = createContext(UNKNOWN);

/**
 * Follows `server.status` once for the whole shell: each event is the whole status, so the status
 * bar, the controls and the pages read the same one, however late they mount.
 */
export function ServerStatusProvider({ children }: { children: ReactNode }) {
    const [state, setState] = useState(UNKNOWN);
    useTopic('server.status', {
        snapshot: (status) => setState(known(status)),
        event: (status) => setState(known(status)),
        refused: () => setState({ ...UNKNOWN, refused: true }),
        cleared: () => setState((current) => ({ ...current, status: null })),
    });
    return <ServerStatusContext value={state}>{children}</ServerStatusContext>;
}

export const useServerStatus = () => use(ServerStatusContext);
