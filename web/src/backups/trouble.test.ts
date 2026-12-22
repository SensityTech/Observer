import { describe, expect, it } from 'vitest';

import type { BackupRun } from '../api/generated/BackupRun';
import { FAILED, RUN, STORED } from './fixtures';
import { backupTrouble } from './trouble';

const NOW = Date.parse('2026-11-02T15:00:00Z');

describe('backupTrouble', () => {
    it('should name the last backup while a destination went without its copy, until one reaches them all', () => {
        const later: BackupRun = { ...STORED, id: 43 };

        expect(backupTrouble([RUN, STORED], NOW)).toBe(RUN);
        expect(backupTrouble([FAILED, RUN], NOW)).toBe(FAILED);
        expect(backupTrouble([later, FAILED], NOW)).toBeNull();
        expect(backupTrouble([], NOW)).toBeNull();
    });

    it('should look past the backup under way and the ones someone cancelled', () => {
        const running: BackupRun = { ...STORED, id: 44, finishedAt: null, outcome: null };
        const cancelled: BackupRun = { ...FAILED, id: 43, outcome: 'cancelled', error: 'cancelled' };

        expect(backupTrouble([running, cancelled, FAILED], NOW)).toBe(FAILED);
        expect(backupTrouble([running, cancelled, STORED], NOW)).toBeNull();
    });

    it('should let a failure go after a week without another backup', () => {
        expect(backupTrouble([FAILED], NOW + 6 * 86_400_000)).toBe(FAILED);
        expect(backupTrouble([FAILED], NOW + 8 * 86_400_000)).toBeNull();
    });
});
