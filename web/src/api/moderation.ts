import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { AnnouncementRequest } from './generated/AnnouncementRequest';
import type { DirectMessageRequest } from './generated/DirectMessageRequest';
import type { DropsRange } from './generated/DropsRange';
import type { KickAllRequest } from './generated/KickAllRequest';
import type { KickedAll } from './generated/KickedAll';
import type { KickRequest } from './generated/KickRequest';
import type { KickSettings } from './generated/KickSettings';
import type { ModerationCounts } from './generated/ModerationCounts';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('');

/** A connected player an action addresses: their server ID, and who the panel showed under it. */
export type Target = { netId: number; name: string; license: string | null };

export const kickPlayer = (target: Target, reason: string) =>
    send('POST', `${PATH()}/kicks`, {
        player: target.netId,
        license: target.license,
        reason,
    } satisfies KickRequest);

export const kickEveryone = (reason: string) =>
    send<KickedAll>('POST', `${PATH()}/kicks/all`, { reason } satisfies KickAllRequest);

export const announce = (message: string) =>
    send('POST', `${PATH()}/announcements`, { message } satisfies AnnouncementRequest);

export const messagePlayer = (target: Target, message: string) =>
    send('POST', `${PATH()}/messages`, {
        player: target.netId,
        license: target.license,
        message,
    } satisfies DirectMessageRequest);

export const kickSettingsQuery = queryOptions({
    queryKey: ['kicks', 'settings'],
    queryFn: ({ signal }) => getJson<KickSettings>(`${PATH()}/kicks/settings`, signal),
});

export const saveKickSettings = (settings: KickSettings) =>
    send<KickSettings>('PUT', `${PATH()}/kicks/settings`, settings);

export const MAX_KICK_REASON = 200;
export const MAX_KICK_MESSAGE = 600;
/** The longest announcement or direct message, in characters. */
export const MAX_TEXT = 400;

/** The players the staff kicked and the bans it made over a range ending now, as counts. */
export const moderationCountsQuery = (range: DropsRange) =>
    queryOptions({
        queryKey: ['moderation', 'counts', range],
        queryFn: ({ signal }) =>
            getJson<ModerationCounts>(`${PATH()}/moderation/counts?range=${range}`, signal),
        refetchInterval: 60_000,
    });
