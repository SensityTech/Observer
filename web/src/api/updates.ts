import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { DeclineUpdate } from './generated/DeclineUpdate';
import type { InstallUpdate } from './generated/InstallUpdate';
import type { UpdateSettings } from './generated/UpdateSettings';
import type { UpdatesView } from './generated/UpdatesView';

/** The newest release and the install under way: the owner's alone. */
export const updatesQuery = queryOptions({
    queryKey: ['updates'],
    queryFn: ({ signal }) => getJson<UpdatesView>('/updates', signal),
    retry: false,
});

/** Answered once GitHub has. */
export const checkUpdates = () => send<UpdatesView>('POST', '/updates/check');

export const installUpdate = (request: InstallUpdate) =>
    send<UpdatesView>('POST', '/updates/install', request);

export const cancelUpdate = () => send<UpdatesView>('DELETE', '/updates/install');

/** Leaves a release to the owner: it never installs by itself, and the panel stops offering it. */
export const declineUpdate = (request: DeclineUpdate) =>
    send<UpdatesView>('POST', '/updates/decline', request);

/** Whether newer stable releases install by themselves: the owner's, with the password again. */
export const changeUpdateSettings = (settings: UpdateSettings) =>
    send<UpdatesView>('PUT', '/updates/settings', settings);

/** An install under way, which the panel follows closely. */
export const isUpdating = (view: UpdatesView | undefined) => view?.job?.state === 'running';
