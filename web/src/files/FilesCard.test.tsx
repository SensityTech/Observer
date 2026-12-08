import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { MyFileAccess } from '../api/generated/MyFileAccess';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { FilesCard } from './FilesCard';

const MINE: MyFileAccess = { login: 'ada', groups: [], keys: [], folders: [], running: true };

/** The card, `GET /api/account/files` answering `status` with `body`. */
const card = (status: number, body: unknown) => {
    vi.stubGlobal(
        'fetch',
        vi.fn(
            async () =>
                new Response(JSON.stringify(body), {
                    status,
                    headers: { 'content-type': 'application/json' },
                }),
        ),
    );
    return render(
        <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
            <I18nProvider>
                <FilesCard />
            </I18nProvider>
        </QueryClientProvider>,
    );
};

describe('FilesCard', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it("should show the account's login while SFTP runs", async () => {
        const { findByText } = card(200, MINE);

        expect(await findByText(en.myAccount.files.login)).not.toBeNull();
    });

    it('should name the folder of each server at the root once the groups are on several', async () => {
        const { findByText } = card(200, { ...MINE, folders: ['default', 'test'] });

        expect(await findByText(en.myAccount.files.folders('/default, /test'))).not.toBeNull();
    });

    it('should offer only to remove the keys while SFTP is off', async () => {
        const key = {
            id: 1,
            algorithm: 'ssh-ed25519',
            fingerprint: 'SHA256:leaked',
            comment: '',
            createdAt: '2026-12-08T00:00:00Z',
            expiresAt: null,
            lastUsedAt: null,
            lastUsedIp: null,
        };

        const { findByText, queryByText, getByRole } = card(200, { ...MINE, running: false, keys: [key] });

        expect(await findByText(en.myAccount.files.off)).not.toBeNull();
        expect(getByRole('button', { name: en.myAccount.files.removeNamed('SHA256:leaked') })).not.toBeNull();
        expect(queryByText(en.myAccount.files.add)).toBeNull();
    });

    it('should stay away while SFTP does not run', async () => {
        const off = { code: 'feature_disabled', params: { feature: 'sftp', held: 'notConfigured' } };

        const { container } = card(404, off);

        await waitFor(() => expect(container.innerHTML).toBe(''));
    });
});
