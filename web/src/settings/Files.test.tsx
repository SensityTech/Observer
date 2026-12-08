import { cleanup, fireEvent } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { FileAccesses } from '../api/generated/FileAccesses';
import type { ServiceAccess } from '../api/generated/ServiceAccess';
import type { SftpListen } from '../api/generated/SftpListen';
import { en } from '../i18n/en';
import { openSettings } from './fixtures';

const words = en.files;

const DEPLOY: ServiceAccess = {
    id: 4,
    name: 'deploy',
    enabled: true,
    networks: [],
    groups: [],
    keys: [
        {
            id: 9,
            algorithm: 'ssh-ed25519',
            fingerprint: 'SHA256:leaked',
            comment: '+deploy',
            createdAt: '2026-12-01T00:00:00Z',
            expiresAt: '2027-03-01T00:00:00Z',
            lastUsedAt: null,
            lastUsedIp: null,
        },
    ],
    maxRate: 2_000_000,
    dailyBudget: null,
    budgetUsed: 0,
    lastLoginAt: null,
    lastLoginIp: null,
    version: 3,
};

/** The File access page, SFTP closed or open, and every route it asks answering as SFTP would. */
const serve = (open: boolean) => {
    const sent: string[] = [];
    const listen: SftpListen = {
        listen: '0.0.0.0:40126',
        pinned: false,
        open,
        fingerprint: null,
        refused: null,
    };
    const accesses: FileAccesses = { users: [], services: [DEPLOY] };
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            sent.push(route);
            if (route === 'GET /settings/sftp') {
                return Response.json(listen);
            }
            if (route === 'GET /files/accesses') {
                return Response.json(accesses);
            }
            if (route === 'GET /features') {
                return Response.json({ features: [] });
            }
            if (route === 'DELETE /files/services/4/key') {
                return new Response(null, { status: 204 });
            }
            if (route === 'GET /servers/default/files/groups' || route === 'GET /files/sessions') {
                return Response.json([]);
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

describe('File access', () => {
    beforeEach(() => {
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
        HTMLElement.prototype.hidePopover ??= () => {};
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it("should still revoke a pipeline's key while SFTP is off, and offer nothing else", async () => {
        const sent = serve(false);
        const { findByText, getByRole, findByRole, queryByRole } = await openSettings('/settings/files');

        expect(await findByText(words.whileOff)).not.toBeNull();
        expect(queryByRole('button', { name: words.newPipeline })).toBeNull();
        fireEvent.click(getByRole('button', { name: words.actionsFor('deploy') }));
        expect(queryByRole('menuitem', { name: words.edit, hidden: true })).toBeNull();
        expect(queryByRole('menuitem', { name: words.newKey, hidden: true })).toBeNull();
        fireEvent.click(getByRole('menuitem', { name: words.revokeKey, hidden: true }));
        fireEvent.click(await findByRole('button', { name: words.revokeKeyAction }));

        await vi.waitFor(() => expect(sent).toContain('DELETE /files/services/4/key'));
        expect(sent).not.toContain('GET /files/sessions');
    });

    it('should show a pipeline’s limits and its live sessions once SFTP listens', async () => {
        serve(true);
        const { findByText, findByRole } = await openSettings('/settings/files');

        expect(await findByText(words.rate('1.9 MB'))).not.toBeNull();
        expect(await findByRole('heading', { name: words.sessions.title })).not.toBeNull();
        expect(await findByText(words.sessions.none)).not.toBeNull();
        expect(await findByRole('heading', { name: words.limits.title })).not.toBeNull();
    });
});
