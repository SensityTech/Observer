import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { ReauthSettings } from './generated/ReauthSettings';

/** The owner's alone. */
export const reauthSettingsQuery = queryOptions({
    queryKey: ['reauth-settings'],
    queryFn: ({ signal }) => getJson<ReauthSettings>('/settings/reauthentication', signal),
});

export const changeReauthSettings = (settings: ReauthSettings) =>
    send('PUT', '/settings/reauthentication', settings);
