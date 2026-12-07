import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { DiskResources } from './generated/DiskResources';
import type { ResourceAck } from './generated/ResourceAck';
import type { ResourceOrder } from './generated/ResourceOrder';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('/resources');

/** What the Resources page asks of one resource, by FXServer's own command of that name. */
export type ResourceVerb = 'start' | 'stop' | 'restart';

/**
 * Has FXServer start, stop or restart a resource. The answer comes once its console has the line:
 * the `server.resources` topic says what became of it.
 */
export const orderResource = (verb: ResourceVerb, order: ResourceOrder) =>
    send<ResourceAck>('POST', `${PATH()}/${verb}`, order);

/** The server folder's resources as FXServer would find them at its next start, read while it is stopped. */
export const diskResourcesQuery = queryOptions({
    queryKey: ['resources', 'disk'],
    queryFn: ({ signal }) => getJson<DiskResources>(`${PATH()}/disk`, signal),
});

/** Has FXServer read its resource folders again. */
export const rescanResources = () => send<ResourceAck>('POST', `${PATH()}/rescan`);
