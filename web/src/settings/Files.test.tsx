import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { fileSettingsQuery } from '../api/files';
import type { FileAccesses } from '../api/generated/FileAccesses';
import type { FileSettings } from '../api/generated/FileSettings';
import type { ServiceAccess } from '../api/generated/ServiceAccess';
import type { SftpListen } from '../api/generated/SftpListen';
import { en } from '../i18n/english';
import { DEFAULT_SERVER, setCurrentPlace, setCurrentServer } from '../servers/current';
import { openSettings, settle } from './fixtures';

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

const SETTINGS: FileSettings = {
    maxRate: 50_000_000,
    diskFloor: 2 * 1024 * 1024 * 1024,
    maxPending: 64,
    maxPendingPerNetwork: 8,
    version: 1,
};

/** The File access page, SFTP closed or open, and every route it asks answering as SFTP would. */
const serve = (open: boolean, saved: unknown[] = []) => {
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
            if (route === 'GET /files/settings') {
                return Response.json(SETTINGS);
            }
            if (route === 'PUT /files/settings') {
                saved.push(JSON.parse(String(init.body)));
                return Response.json({ ...SETTINGS, version: 2 });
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

    it('should keep a limit typed when another one changes meanwhile, and save it on Ctrl S', async () => {
        const saved: unknown[] = [];
        serve(true, saved);
        const { client } = await openSettings('/settings/files');
        const pending = await screen.findByLabelText(words.limits.pending);

        fireEvent.change(pending, { target: { value: '32' } });
        client.setQueryData(fileSettingsQuery.queryKey, { ...SETTINGS, maxPendingPerNetwork: 4, version: 2 });
        await settle();
        expect(pending).toHaveProperty('value', '32');
        expect(screen.getByLabelText(words.limits.perNetwork)).toHaveProperty('value', '4');
        fireEvent.keyDown(document.body, { key: 's', ctrlKey: true });

        expect(await screen.findByText(words.limits.saved)).not.toBeNull();
        expect(saved).toEqual([{ ...SETTINGS, maxPending: 32, maxPendingPerNetwork: 4, version: 2 }]);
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

        expect(await findByText('16 Mbit/s')).not.toBeNull();
        expect(await findByRole('heading', { name: words.sessions.title })).not.toBeNull();
        expect(await findByText(words.sessions.none)).not.toBeNull();
        expect(await findByRole('heading', { name: words.limits.title })).not.toBeNull();
    });

    it('should read a decimal comma, and send nothing when a limit holds no number', async () => {
        const saved: unknown[] = [];
        serve(true, saved);
        const { findByLabelText, getByRole, findByText } = await openSettings('/settings/files');
        const rate = await findByLabelText(words.limits.rate);

        fireEvent.change(rate, { target: { value: 'fast' } });
        fireEvent.click(getByRole('button', { name: words.limits.save }));
        expect(await findByText(words.amountInvalid)).not.toBeNull();
        expect(saved).toEqual([]);

        fireEvent.change(rate, { target: { value: '2,5' } });
        fireEvent.click(getByRole('button', { name: words.limits.save }));
        await vi.waitFor(() => expect(saved).toHaveLength(1));
        expect(saved[0]).toEqual({
            maxRate: 312_500,
            diskFloor: SETTINGS.diskFloor,
            maxPending: 64,
            maxPendingPerNetwork: 8,
            version: 1,
        });
    });
});

/** This Observer's SFTP, listening, and its group 1, which a node's server also has; the paths asked. */
const serveNodeGroups = () => {
    const asked: string[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            asked.push(route);
            const group = { id: 1, name: 'Maps', description: '', rules: [], reach: 'read', version: 1 };
            switch (route) {
                case 'GET /settings/sftp':
                    return Response.json({
                        listen: '0.0.0.0:40126',
                        pinned: false,
                        open: true,
                        fingerprint: null,
                        refused: null,
                    });
                case 'GET /servers/default/files/groups':
                case 'GET /nodes/paris/servers/default/files/groups':
                    return Response.json([group]);
                case 'GET /files/accesses':
                    return Response.json({ users: [], services: [] });
                default:
                    return Response.json({ code: 'not_found', params: {} }, { status: 404 });
            }
        }),
    );
    return asked;
};

describe('Files settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
        setCurrentServer(DEFAULT_SERVER);
    });

    it("should leave a node's file access to the node's panel, never pairing its groups with this Observer's people", async () => {
        setCurrentPlace({ node: 'paris', server: 'default' });
        const asked = serveNodeGroups();
        await openSettings('/settings/files');

        expect(await screen.findByText(en.files.onNode)).not.toBeNull();
        expect(screen.queryByText('Maps')).toBeNull();
        expect(screen.queryByRole('button', { name: en.files.newGroup })).toBeNull();
        expect(asked.filter((route) => route.includes('/files/') || route.includes('/sftp'))).toEqual([]);
    });
});
