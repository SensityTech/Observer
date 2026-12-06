import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { DiscordRedirect } from './generated/DiscordRedirect';
import type { DiscordRole } from './generated/DiscordRole';
import type { DiscordSettings } from './generated/DiscordSettings';
import type { DiscordSettingsRequest } from './generated/DiscordSettingsRequest';
import type { DiscordSignIn } from './generated/DiscordSignIn';
import type { LoginResponse } from './generated/LoginResponse';
import type { Role } from './generated/Role';

/** Whether the sign-in page offers Discord. */
export const discordSignInQuery = queryOptions({
    queryKey: ['discord', 'sign-in'],
    queryFn: ({ signal }) => getJson<DiscordSignIn>('/auth/discord', signal),
    staleTime: 60_000,
});

/** The owner's Discord application, or null before it is set up. */
export const discordSettingsQuery = queryOptions({
    queryKey: ['discord', 'settings'],
    queryFn: ({ signal }) => getJson<DiscordSettings | null>('/settings/discord', signal),
});

/** The roles of the community's Discord server, as its bot reads them. */
export const discordRolesQuery = queryOptions({
    queryKey: ['discord', 'roles'],
    queryFn: ({ signal }) => getJson<DiscordRole[]>('/settings/discord/roles', signal),
    staleTime: 60_000,
    retry: false,
});

export const startDiscordSignIn = () => send<DiscordRedirect>('POST', '/auth/discord/start', {});

export const finishDiscordSignIn = (grant: string, remember: boolean) =>
    send<LoginResponse>('POST', '/auth/discord/finish', { grant, remember });

export const startDiscordReauth = (returnTo: string) =>
    send<DiscordRedirect>('POST', '/auth/discord/reauth', { returnTo });

export const saveDiscordSettings = (request: DiscordSettingsRequest) =>
    send<DiscordSettings>('PUT', '/settings/discord', request);

export const removeDiscordSettings = () => send('DELETE', '/settings/discord');

export const linkDiscordRoles = (role: number, links: string[], version: number) =>
    send<Role>('PUT', `/roles/${role}/discord`, { links, version });

/** Where `remember` waits while the browser is at Discord. */
const REMEMBER_KEY = 'observer.discordRemember';

export const rememberAcrossDiscord = (remember: boolean) => {
    try {
        sessionStorage.setItem(REMEMBER_KEY, remember ? '1' : '0');
    } catch {
        // A browser that keeps nothing signs in for the session only.
    }
};

export const rememberedAcrossDiscord = () => {
    try {
        const kept = sessionStorage.getItem(REMEMBER_KEY) === '1';
        sessionStorage.removeItem(REMEMBER_KEY);
        return kept;
    } catch {
        return false;
    }
};

/** What Discord's way back left in the address's fragment: a grant, or why it failed. */
export type DiscordReturn = { grant: string } | { code: string; params: Record<string, string> } | null;

export const readDiscordReturn = (): DiscordReturn => {
    const fragment = new URLSearchParams(window.location.hash.slice(1));
    const grant = fragment.get('discord');
    const code = fragment.get('discord-error');
    if (grant !== null) {
        return { grant };
    }
    if (code === null) {
        return null;
    }
    const reason = fragment.get('reason');
    return { code, params: reason === null ? {} : { reason } };
};

/** The grant opens a session: it leaves the address, and the history, once read. */
export const forgetDiscordReturn = () => {
    if (readDiscordReturn() !== null) {
        window.history.replaceState(
            window.history.state,
            '',
            window.location.pathname + window.location.search,
        );
    }
};
