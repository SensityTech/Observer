import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ServerList } from '../api/generated/ServerList';
import { en } from '../i18n/en';
import { I18nProvider } from '../i18n/I18nProvider';
import { currentServer, DEFAULT_SERVER, setCurrentServer } from './current';
import { ServerSwitcher } from './ServerSwitcher';

const entry = (id: string, name: string, state: ServerList['servers'][number]['state']) => ({
    id,
    name,
    version: 1,
    createdAt: '2026-12-07T08:00:00Z',
    state,
    permissions: '1',
});

const shown = (list: ServerList) => {
    vi.stubGlobal(
        'fetch',
        vi.fn(async () => Response.json(list)),
    );
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <ServerSwitcher />
            </QueryClientProvider>
        </I18nProvider>,
    );
};

describe('ServerSwitcher', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        setCurrentServer(DEFAULT_SERVER);
    });

    it('should stay out of the rail while Observer runs one server', async () => {
        const { queryByLabelText } = shown({
            servers: [entry('default', 'Server', 'online')],
            several: false,
        });

        await waitFor(() => expect(fetch).toHaveBeenCalled());
        expect(queryByLabelText(en.shell.serverSwitch)).toBeNull();
    });

    it('should show another server once chosen, and say which do not run', async () => {
        const { findByLabelText, getByRole } = shown({
            servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', null)],
            several: true,
        });

        const select = (await findByLabelText(en.shell.serverSwitch)) as HTMLSelectElement;
        expect(getByRole('option', { name: en.shell.serverIdle('Test') })).not.toBeNull();
        fireEvent.change(select, { target: { value: 'test' } });

        expect(currentServer()).toBe('test');
        expect(localStorage.getItem('observer.server')).toBe('test');
    });

    it('should show the first server the account may see when the one shown is not among them', async () => {
        const { findByLabelText } = shown({
            servers: [entry('test', 'Test', 'online'), entry('staging', 'Staging', 'stopped')],
            several: true,
        });

        await findByLabelText(en.shell.serverSwitch);
        await waitFor(() => expect(currentServer()).toBe('test'));
    });

    it('should go back to the first server when the one shown is gone', async () => {
        setCurrentServer('gone');
        const { findByLabelText } = shown({
            servers: [entry('default', 'Los Santos', 'online'), entry('test', 'Test', 'stopped')],
            several: true,
        });

        await findByLabelText(en.shell.serverSwitch);
        expect(currentServer()).toBe(DEFAULT_SERVER);
    });
});
