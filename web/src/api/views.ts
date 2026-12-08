import { queryOptions } from '@tanstack/react-query';

import { getJson } from './client';
import type { PlayerViews } from './generated/PlayerViews';
import type { PlayerViewsStatus } from './generated/PlayerViewsStatus';
import { requestTicket } from './live';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('/views');
export const VIEW_PROTOCOL = 'observer.view.v1';

/** Whether the views run, which the server answers while they are off. */
export const viewsStatusQuery = queryOptions({
    queryKey: ['views', 'status'],
    queryFn: ({ signal }) => getJson<PlayerViewsStatus>(`${PATH()}/status`, signal),
    retry: false,
});

/** The views under way and their limits, while the feature runs. */
export const viewsQuery = queryOptions({
    queryKey: ['views'],
    queryFn: ({ signal }) => getJson<PlayerViews>(PATH(), signal),
    refetchInterval: 15_000,
    retry: false,
});

/** The socket of the view of the player under `netId`, with a ticket in its URL as the live socket's. */
export const openView = async (netId: number): Promise<WebSocket | null> => {
    const ticket = await requestTicket();
    if (ticket === null) {
        return null;
    }
    const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
    const url = `${scheme}://${location.host}/api${PATH()}/${netId}?ticket=${encodeURIComponent(ticket)}`;
    const socket = new WebSocket(url, VIEW_PROTOCOL);
    socket.binaryType = 'arraybuffer';
    return socket;
};
