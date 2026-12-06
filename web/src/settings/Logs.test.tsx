import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { LogsSettings } from '../api/generated/LogsSettings';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { en } from '../i18n/en';
import { openSettings } from './fixtures';

const words = en.settings.logs;

/** Reads the settings without the permission to change them. */
const READER: Me = {
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: Permission.SettingsView.toString(16),
    mustChangePassword: false,
    discord: false,
};

/** The Log channels category over a server that keeps `now`, each save kept in the list returned. */
const serve = (now: LogsSettings) => {
    const sent: unknown[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            if (route === 'GET /servers/default/logs/settings') {
                return Response.json(now);
            }
            if (route === 'PUT /servers/default/logs/settings') {
                const body = JSON.parse(String(init.body)) as LogsSettings;
                sent.push(body);
                return Response.json(body);
            }
            if (route === 'GET /servers/default/logs/channels') {
                return Response.json({ channels: [] });
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const retention = (days: number) => screen.getByRole<HTMLInputElement>('radio', { name: words.days(days) });
const field = () =>
    screen.getByRole<HTMLInputElement>('combobox', { name: en.settings.items.logsPrivate.label });

describe('Log channels settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should save another retention and the channels made private, in name order', async () => {
        const sent = serve({ retentionDays: 30, privateChannels: ['money'] });
        await openSettings('/settings/logs');

        expect(retention(30).checked).toBe(true);
        expect(screen.getByText('money')).toBeTruthy();

        fireEvent.click(retention(90));
        fireEvent.change(field(), { target: { value: 'Admin' } });
        fireEvent.click(screen.getByRole('button', { name: words.add }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await waitFor(() => expect(screen.getByText(words.saved)).toBeTruthy());
        expect(sent).toEqual([{ retentionDays: 90, privateChannels: ['admin', 'money'] }]);
    });

    it("should refuse a name that is no resource's channel, and make a channel public again", async () => {
        const sent = serve({ retentionDays: 30, privateChannels: ['money'] });
        await openSettings('/settings/logs');

        fireEvent.change(field(), { target: { value: 'observer.bans' } });
        fireEvent.click(screen.getByRole('button', { name: words.add }));
        expect(screen.getByText(words.invalid)).toBeTruthy();
        expect(field().getAttribute('aria-invalid')).toBe('true');

        fireEvent.click(screen.getByRole('button', { name: words.remove('money') }));
        expect(screen.getByText(words.none)).toBeTruthy();
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await waitFor(() => expect(sent).toEqual([{ retentionDays: 30, privateChannels: [] }]));
    });

    it('should let an account without the permission to change settings read them only', async () => {
        serve({ retentionDays: 7, privateChannels: [] });
        await openSettings('/settings/logs', { me: READER });

        expect(screen.getByText(words.readOnly)).toBeTruthy();
        expect(retention(7).checked).toBe(true);
        expect(retention(30).matches(':disabled')).toBe(true);
    });
});
