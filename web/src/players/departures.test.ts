import { describe, expect, it } from 'vitest';

import type { DropLogRow } from '../api/generated/DropLogRow';
import type { OnlinePlayer } from '../api/generated/OnlinePlayer';
import { LEFT_FOR_MS } from '../api/drops';
import { departed } from './departures';

const NOW = Date.parse('2026-10-28T12:00:00Z');
const MINUTE = 60_000;

const ada = { id: 7, license: 'license:aa', name: 'Ada', label: null };
const bob = { id: 9, license: 'license:bb', name: 'Bob', label: null };

const drop = (
    id: number,
    minutes: number,
    fields: Partial<Pick<DropLogRow, 'player' | 'category' | 'kind'>> = {},
): DropLogRow => ({
    id,
    at: new Date(NOW - minutes * MINUTE).toISOString(),
    player: ada,
    category: 'quit',
    kind: null,
    resource: null,
    signatureId: null,
    signature: null,
    label: null,
    reason: null,
    lengthMs: null,
    loading: null,
    run: 1,
    generation: 1,
    synthesized: false,
    incident: false,
    stillListed: false,
    ...fields,
});

const online = (license: string) => ({ license }) as OnlinePlayer;
const ids = (rows: DropLogRow[], here: OnlinePlayer[] = []) =>
    departed(rows, here, NOW).map((departure) => departure.id);

describe('departed', () => {
    it('should list each player once, by their last departure', () => {
        expect(ids([drop(3, 1), drop(2, 5, { player: bob }), drop(1, 9)])).toEqual([3, 2]);
    });

    it('should leave out who came back, who left too long ago and who was never named', () => {
        const rows = [
            drop(4, 1, { player: bob }),
            drop(3, 2, { player: null }),
            drop(2, 29),
            drop(1, LEFT_FOR_MS / MINUTE, { player: { ...bob, license: 'license:cc' } }),
        ];

        expect(ids(rows, [online('license:bb')])).toEqual([2]);
    });

    it('should not list who the end of FXServer or of Observer cut off, even if they had left before', () => {
        const cleo = { ...bob, id: 11, license: 'license:cc' };
        const rows = [
            drop(6, 1, { category: 'serverStop' }),
            drop(5, 1, { category: 'serverCrash', player: bob }),
            drop(4, 1, { category: 'unknown', kind: 'lost', player: cleo }),
            drop(3, 8),
            drop(2, 9, { player: bob }),
            drop(1, 9, { player: cleo }),
        ];

        expect(ids(rows)).toEqual([]);
    });
});
