import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { Me } from '../api/generated/Me';
import { saveSessionKey } from '../api/session';
import { twoFactorQuery } from '../api/twoFactor';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { TwoFactorCard } from './TwoFactorCard';

const ADA: Me = {
    id: 1,
    username: 'ada',
    isOwner: true,
    permissions: 'fffff',
    mustChangePassword: false,
    twoFactor: true,
    mustSetUpTwoFactor: false,
    discord: false,
};

describe('Turning two-factor authentication off', () => {
    beforeAll(() => {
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

    it('should send the password with a code, and keep the password when only the code was wrong', async () => {
        saveSessionKey('key');
        const sent: unknown[] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init?: RequestInit) => {
                if (String(input) === '/api/account/two-factor/disable') {
                    sent.push(JSON.parse(String(init?.body)));
                    return sent.length === 1
                        ? Response.json({ code: 'invalid_two_factor_code', params: {} }, { status: 401 })
                        : new Response(null, { status: 204 });
                }
                return Response.json({
                    enabled: true,
                    enabledAt: null,
                    required: false,
                    recoveryCodesLeft: 10,
                });
            }),
        );
        const client = new QueryClient();
        client.setQueryData(twoFactorQuery.queryKey, {
            enabled: true,
            enabledAt: null,
            required: false,
            recoveryCodesLeft: 10,
        });
        render(
            <I18nProvider>
                <QueryClientProvider client={client}>
                    <MeContext value={ADA}>
                        <TwoFactorCard id="two-factor" />
                    </MeContext>
                </QueryClientProvider>
            </I18nProvider>,
        );

        fireEvent.click(screen.getByRole('button', { name: en.myAccount.twoFactor.turnOff }));
        const password = screen.getByLabelText(en.myAccount.twoFactor.password);
        fireEvent.change(password, { target: { value: 'correct horse' } });
        fireEvent.click(screen.getAllByRole('button', { name: en.myAccount.twoFactor.turnOff }).at(-1)!);
        expect(await screen.findAllByText(en.validation.required)).toHaveLength(1);
        expect(sent).toEqual([]);

        fireEvent.change(screen.getByLabelText(en.reauth.code), { target: { value: '123456' } });
        fireEvent.click(screen.getAllByRole('button', { name: en.myAccount.twoFactor.turnOff }).at(-1)!);
        expect(await screen.findByText(en.errors.invalid_two_factor_code)).not.toBeNull();
        expect((password as HTMLInputElement).value).toBe('correct horse');

        fireEvent.change(screen.getByLabelText(en.reauth.code), { target: { value: 'abcde-fgh23' } });
        fireEvent.click(screen.getAllByRole('button', { name: en.myAccount.twoFactor.turnOff }).at(-1)!);
        await waitFor(() => expect(screen.getByText(en.myAccount.twoFactor.turnedOff)).not.toBeNull());
        expect(sent).toEqual([
            { password: 'correct horse', code: '123456' },
            { password: 'correct horse', code: 'abcde-fgh23' },
        ]);
    });
});
