import { cleanup, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/en';
import { DEFAULT_SERVER, setCurrentPlace, setCurrentServer } from '../servers/current';
import { openSettings } from './fixtures';

/** This Observer's SFTP, listening, and its group 1, which a node's server also has; the paths asked. */
const serve = () => {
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
        const asked = serve();
        await openSettings('/settings/files');

        expect(await screen.findByText(en.files.onNode)).not.toBeNull();
        expect(screen.queryByText('Maps')).toBeNull();
        expect(screen.queryByRole('button', { name: en.files.newGroup })).toBeNull();
        expect(asked.filter((route) => route.includes('/files/') || route.includes('/sftp'))).toEqual([]);
    });
});
