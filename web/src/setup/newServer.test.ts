import { describe, expect, it } from 'vitest';

import { ApiError } from '../api/client';
import { en } from '../i18n/en';
import { newServerInput, refusedFor } from './newServer';

describe('newServerInput', () => {
    it('should read whole numbers within range, trimmed, and nothing else', () => {
        expect(
            newServerInput({ path: ' D:\\fresh ', port: ' 30120 ', players: '2048', key: ' cfxk_a_b ' }),
        ).toEqual({
            path: 'D:\\fresh',
            port: 30120,
            players: 2048,
            key: 'cfxk_a_b',
        });
        expect(newServerInput({ path: ' ', port: '0', players: '2049', key: '' })).toEqual({
            path: null,
            port: null,
            players: null,
            key: null,
        });
        for (const port of ['65536', '-1', '30120.5', '3e4', 'abc', '']) {
            expect(newServerInput({ path: 'x', port, players: '1', key: 'k' }).port).toBeNull();
        }
    });
});

describe('refusedFor', () => {
    const problems = en.serverSetup.folder.newServer.problems;

    it('should name only what a new server refusal names, among the known values', () => {
        const refused = new ApiError(422, 'new_server_refused', { folder: 'notEmpty', pathProblem: null });

        expect(refusedFor(refused, 'folder', problems)).toBe('notEmpty');
        expect(refusedFor(refused, 'port', en.serverSetup.folder.newServer.portProblems)).toBeNull();
        expect(
            refusedFor(new ApiError(422, 'new_server_refused', { folder: 'toString' }), 'folder', problems),
        ).toBeNull();
        expect(
            refusedFor(new ApiError(422, 'setup_blocked', { folder: 'notEmpty' }), 'folder', problems),
        ).toBeNull();
        expect(refusedFor(new Error('offline'), 'folder', problems)).toBeNull();
    });
});
