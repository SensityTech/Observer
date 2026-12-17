import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { LiveKitSettings } from './generated/LiveKitSettings';
import type { LiveKitSettingsRequest } from './generated/LiveKitSettingsRequest';

/** The owner's LiveKit server, or null before it is set up. */
export const livekitSettingsQuery = queryOptions({
    queryKey: ['livekit', 'settings'],
    queryFn: ({ signal }) => getJson<LiveKitSettings | null>('/settings/livekit', signal),
});

export const saveLiveKitSettings = (request: LiveKitSettingsRequest) =>
    send<LiveKitSettings>('PUT', '/settings/livekit', request);

export const removeLiveKitSettings = () => send('DELETE', '/settings/livekit');
