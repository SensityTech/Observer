import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { reauthSettingsQuery } from '../api/reauthentication';
import { saveSessionKey } from '../api/session';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { ReauthenticationCard } from './ReauthenticationCard';

vi.mock('@tanstack/react-router', () => ({ useBlocker: () => ({ status: 'idle' }) }));

const words = en.users.reauthentication;
const pressSave = () => fireEvent.keyDown(document.body, { key: 's', ctrlKey: true });

describe('Choosing how long the password entered again lasts', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should say what a choice takes away before saving it, and what always asks again', async () => {
        saveSessionKey('key');
        const sent: unknown[] = [];
        let stored: unknown = { window: 'tenMinutes' };
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init?: RequestInit) => {
                if (String(input) === '/api/settings/reauthentication' && init?.method === 'PUT') {
                    stored = JSON.parse(String(init.body));
                    sent.push(stored);
                    return new Response(null, { status: 204 });
                }
                return Response.json(stored);
            }),
        );
        const client = new QueryClient();
        render(
            <I18nProvider>
                <QueryClientProvider client={client}>
                    <ReauthenticationCard id="reauthentication" />
                </QueryClientProvider>
            </I18nProvider>,
        );

        await waitFor(() =>
            expect(client.getQueryData(reauthSettingsQuery.queryKey)).toEqual({ window: 'tenMinutes' }),
        );
        const save = screen.getByRole<HTMLButtonElement>('button', { name: words.save });
        expect(save.disabled).toBe(true);
        screen.getByText(words.alwaysAsked);
        expect(screen.queryByText(words.removes.signIn)).toBeNull();

        fireEvent.change(screen.getByLabelText(words.label), { target: { value: 'signIn' } });
        screen.getByText(words.removes.signIn);
        expect(save.disabled).toBe(false);
        expect(sent).toEqual([]);

        fireEvent.click(save);
        pressSave();
        await waitFor(() => expect(sent).toEqual([{ window: 'signIn' }]));
        await screen.findByText(words.saved);
        expect(client.getQueryData(reauthSettingsQuery.queryKey)).toEqual({ window: 'signIn' });
        expect(save.disabled).toBe(true);
    });
});
