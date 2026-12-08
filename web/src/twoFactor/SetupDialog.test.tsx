import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { saveSessionKey } from '../api/session';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { SetupDialog } from './SetupDialog';

const CODES = ['abcde-fgh23', 'jkmnp-qrst4', 'vwxyz-01234', '56789-abcde', 'fghjk-mnpqr'];

describe('Setting two-factor authentication up', () => {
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

    it('should take the password, show the key, turn it on with a code and show the recovery codes once', async () => {
        saveSessionKey('key');
        const sent: [string, unknown][] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init: RequestInit) => {
                const body: unknown = JSON.parse(String(init.body));
                sent.push([String(input), body]);
                if (String(input) === '/api/account/two-factor/setup') {
                    return Response.json({
                        secret: 'JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP',
                        uri: 'otpauth://totp/Observer:ada?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=Observer',
                        qr: { size: 21, path: 'M0 0h7v1h-7z' },
                    });
                }
                return Response.json({ codes: CODES });
            }),
        );
        const done = vi.fn();
        render(
            <I18nProvider>
                <QueryClientProvider client={new QueryClient()}>
                    <SetupDialog onClose={() => {}} onDone={done} />
                </QueryClientProvider>
            </I18nProvider>,
        );

        fireEvent.change(screen.getByLabelText(en.twoFactorSetup.password), {
            target: { value: 'secret words' },
        });
        fireEvent.click(screen.getByRole('button', { name: en.twoFactorSetup.continue }));

        expect(await screen.findByRole('img', { name: en.twoFactorSetup.qr })).not.toBeNull();
        expect((screen.getByLabelText(en.twoFactorSetup.key) as HTMLInputElement).value).toBe(
            'JBSW Y3DP EHPK 3PXP JBSW Y3DP EHPK 3PXP',
        );
        fireEvent.change(screen.getByLabelText(en.twoFactorSetup.code), { target: { value: '123456' } });
        fireEvent.click(screen.getByRole('button', { name: en.twoFactorSetup.verify }));

        const list = await screen.findByRole('list', { name: en.twoFactorSetup.codesLabel });
        expect(list.textContent).toContain('vwxyz-01234');
        expect(sent).toEqual([
            ['/api/account/two-factor/setup', { password: 'secret words' }],
            ['/api/account/two-factor/confirm', { code: '123456' }],
        ]);
        fireEvent.click(screen.getByRole('button', { name: en.twoFactorSetup.saved }));
        await waitFor(() => expect(done).toHaveBeenCalled());
    });
});
