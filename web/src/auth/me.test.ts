import { describe, expect, it } from 'vitest';

import type { Me } from '../api/generated/Me';
import { allows, landing, shownOn } from './me';
import { Permission } from '../api/generated/Permission';

const me = (permissions: string, isOwner = false): Me => ({
    id: 2,
    username: 'kenji',
    isOwner,
    permissions,
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
});

describe('allows', () => {
    it('should read the hexadecimal set against a generated constant', () => {
        expect(allows(me('101'), Permission.AuditView)).toBe(true);
        expect(allows(me('101'), Permission.UsersManage)).toBe(false);
        expect(allows(me('fff', true), Permission.LogsDownload)).toBe(true);
    });
});

describe('landing', () => {
    it('should open the overview for whoever may see the dashboard', () => {
        expect(landing(me('fff', true))).toBe('/');
        expect(landing(me('1'))).toBe('/');
    });

    it('should fall back to the first page the user may open, then to the settings and their account', () => {
        expect(landing(me('180'))).toBe('/settings');
        expect(landing(me('100'))).toBe('/audit');
        expect(landing(me('2'))).toBe('/settings');
        expect(landing(me('0'))).toBe('/settings');
    });
});

const nodeServer = (id: string, permissions: string) => ({ id, name: id, state: null, permissions });

describe('shownOn', () => {
    it("should read what the account holds on the node's server shown, not on the node as a whole", () => {
        const nodes = {
            nodes: [
                {
                    id: 'paris',
                    name: 'Paris',
                    state: 'online' as const,
                    since: null,
                    version: '0.1.0',
                    servers: [nodeServer('default', '3'), nodeServer('test', '0')],
                    key: 'ab12 cd34 ef56 7890',
                    pairingExpiresAt: null,
                    createdAt: '2026-12-08T00:00:00Z',
                    permissions: '3',
                    updateRequestedAt: null,
                    updateTo: null,
                },
            ],
        };

        expect(shownOn(me('0'), { node: 'paris', server: 'default' }, undefined, nodes).permissions).toBe(
            '3',
        );
        expect(shownOn(me('0'), { node: 'paris', server: 'test' }, undefined, nodes).permissions).toBe('0');
    });
});
