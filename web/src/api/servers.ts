import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { ServerAdd } from './generated/ServerAdd';
import type { ServerEntry } from './generated/ServerEntry';
import type { ServerList } from './generated/ServerList';
import type { ServerOrder } from './generated/ServerOrder';
import type { ServerRename } from './generated/ServerRename';

/** Read again every so often: what each server's FXServer does shows in the switcher. */
const LIST_EVERY_MS = 10_000;

export const serversQuery = queryOptions({
    queryKey: ['servers'],
    queryFn: ({ signal }) => getJson<ServerList>('/servers', signal),
    refetchInterval: LIST_EVERY_MS,
});

const MANAGE = '/settings/servers';

export const addServer = (server: ServerAdd) => send<ServerEntry>('POST', MANAGE, server);
export const renameServer = (id: string, rename: ServerRename) =>
    send('PATCH', `${MANAGE}/${encodeURIComponent(id)}`, rename);
export const removeServer = (id: string) => send('DELETE', `${MANAGE}/${encodeURIComponent(id)}`);
export const reorderServers = (order: ServerOrder) => send('PUT', MANAGE, order);

/** What `valid_id` on the server takes: lowercase letters, digits and hyphens, neither first nor last. */
export const MAX_SERVER_ID = 32;
export const MAX_SERVER_NAME = 64;
export const validServerId = (id: string) =>
    id.length >= 1 &&
    id.length <= MAX_SERVER_ID &&
    /^[a-z0-9-]+$/.test(id) &&
    !id.startsWith('-') &&
    !id.endsWith('-');
