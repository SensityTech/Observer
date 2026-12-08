import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { LogsSettings } from '../api/generated/LogsSettings';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const words = en.settings.logs;

/** Reads the settings without the permission to change them. */
const READER: Me = {
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: Permission.SettingsView.toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

const ROLES = [
    { id: 4, name: 'Anticheat' },
    { id: 7, name: 'Moderators' },
];

/** The Log channels category over a server that keeps `now`, each save kept in the list returned. */
const serve = (
    stored: Omit<LogsSettings, 'channels' | 'alerts'> & Partial<Pick<LogsSettings, 'channels' | 'alerts'>>,
) => {
    const now: LogsSettings = { channels: [], alerts: [], ...stored };
    const sent: unknown[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            if (route === 'GET /servers/default/logs/settings') {
                return Response.json({ settings: now, roles: ROLES });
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
    beforeEach(() => {
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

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
        expect(sent).toEqual([
            { retentionDays: 90, privateChannels: ['admin', 'money'], channels: [], alerts: [] },
        ]);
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

        await waitFor(() =>
            expect(sent).toEqual([{ retentionDays: 30, privateChannels: [], channels: [], alerts: [] }]),
        );
    });

    it('should give a channel its own retention and the roles that read it', async () => {
        const sent = serve({
            retentionDays: 30,
            privateChannels: [],
            channels: [{ name: 'bans', retentionDays: null, roles: [7] }],
        });
        await openSettings('/settings/logs');

        expect(screen.getByText('Moderators')).toBeTruthy();
        const channels = screen.getByRole<HTMLInputElement>('combobox', {
            name: en.settings.items.logsChannels.label,
        });
        fireEvent.change(channels, { target: { value: 'anticheat' } });
        fireEvent.click(screen.getByRole('button', { name: words.addChannel }));
        fireEvent.change(screen.getByRole('combobox', { name: words.addRole('#anticheat') }), {
            target: { value: '4' },
        });
        fireEvent.change(screen.getByRole('combobox', { name: words.keepFor('#anticheat') }), {
            target: { value: '365' },
        });
        fireEvent.click(screen.getByRole('button', { name: words.removeRole('Moderators', '#bans') }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await waitFor(() =>
            expect(sent).toEqual([
                {
                    retentionDays: 30,
                    privateChannels: [],
                    channels: [
                        { name: 'anticheat', retentionDays: 365, roles: [4] },
                        { name: 'bans', retentionDays: null, roles: [] },
                    ],
                    alerts: [],
                },
            ]),
        );
    });

    it('should add an alert rule that narrows to something, and turn another off', async () => {
        const alerts = en.settings.logs.alerts;
        const sent = serve({
            retentionDays: 30,
            privateChannels: [],
            alerts: [
                {
                    id: 3,
                    name: 'Errors',
                    enabled: true,
                    channels: [],
                    search: '',
                    level: 'error',
                    notify: true,
                    finding: false,
                },
            ],
        });
        await openSettings('/settings/logs');

        fireEvent.click(screen.getByRole('switch', { name: alerts.enabled('Errors') }));
        fireEvent.click(screen.getByRole('button', { name: alerts.add }));
        fireEvent.change(screen.getByLabelText(alerts.name), { target: { value: 'Aimbot' } });
        fireEvent.click(screen.getByRole('button', { name: alerts.submitAdd }));
        expect(screen.getByText(alerts.narrowsNothing)).toBeTruthy();
        fireEvent.change(screen.getByLabelText(alerts.channels), {
            target: { value: 'anticheat bank.money' },
        });
        fireEvent.click(screen.getByRole('button', { name: alerts.submitAdd }));
        expect(screen.getByText(alerts.channelWrong('bank.money'))).toBeTruthy();
        fireEvent.change(screen.getByLabelText(alerts.channels), { target: { value: 'anticheat' } });
        fireEvent.change(screen.getByLabelText(alerts.search), { target: { value: 'aimbot' } });
        fireEvent.click(screen.getByRole('checkbox', { name: alerts.finding }));
        fireEvent.click(screen.getByRole('button', { name: alerts.submitAdd }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await waitFor(() =>
            expect(sent).toEqual([
                {
                    retentionDays: 30,
                    privateChannels: [],
                    channels: [],
                    alerts: [
                        {
                            id: 3,
                            name: 'Errors',
                            enabled: false,
                            channels: [],
                            search: '',
                            level: 'error',
                            notify: true,
                            finding: false,
                        },
                        {
                            id: 4,
                            name: 'Aimbot',
                            enabled: true,
                            channels: ['anticheat'],
                            search: 'aimbot',
                            level: null,
                            notify: true,
                            finding: true,
                        },
                    ],
                },
            ]),
        );
    });

    it('should let an account without the permission to change settings read them only', async () => {
        serve({ retentionDays: 7, privateChannels: [] });
        await openSettings('/settings/logs', { me: READER });

        expect(screen.getByText(words.readOnly)).toBeTruthy();
        expect(retention(7).checked).toBe(true);
        expect(retention(30).matches(':disabled')).toBe(true);
    });
});
