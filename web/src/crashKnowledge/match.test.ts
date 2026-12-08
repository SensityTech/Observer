import { describe, expect, it } from 'vitest';

import type { CrashMatch } from '../api/generated/CrashMatch';
import type { CrashNote } from '../api/generated/CrashNote';
import { en } from '../i18n/english';
import { describeMatch, noteMatches, safeLink } from './match';

const nothing: CrashMatch = {
    signature: null,
    form: null,
    label: null,
    module: null,
    gameBuild: null,
    offsetFrom: null,
    offsetTo: null,
    resource: null,
    code: null,
};

const note = (match: Partial<CrashMatch>): CrashNote => ({
    id: 1,
    key: '0123456789abcdef0123456789abcdef',
    origin: 'server',
    note: {
        match: { ...nothing, ...match },
        title: 'Streaming memory runs out',
        cause: 'Too many large textures.',
        playerFix: '',
        serverFix: 'Shrink the cars pack.',
        resource: 'cars',
        links: [],
        confidence: 'likely',
    },
    author: 'ada',
    written: '2026-12-07T10:00:00Z',
    editedBy: null,
    edited: null,
    version: 1,
    findings: 0,
});

describe('describeMatch', () => {
    const forms = en.drops.signatures.forms;
    it('writes a whole signature as it is', () => {
        expect(
            describeMatch(en.crashKnowledge, forms, { ...nothing, signature: 'error:ERR_GFX_D3D_INIT' }),
        ).toBe('error:ERR_GFX_D3D_INIT');
    });

    it('names each part of a pattern', () => {
        expect(
            describeMatch(en.crashKnowledge, forms, {
                ...nothing,
                form: 'hash',
                module: 'GTA5.exe',
                gameBuild: 3095,
                offsetFrom: '1A0000',
                offsetTo: null,
            }),
        ).toBe('form Code name · module GTA5.exe · game build 3095 · offset 1A0000 to …');
    });
});

describe('noteMatches', () => {
    it('finds every word of the search in the texts or the match', () => {
        const entry = note({ module: 'gta-streaming-five.dll' });
        expect(noteMatches(entry, '')).toBe(true);
        expect(noteMatches(entry, 'STREAMING cars')).toBe(true);
        expect(noteMatches(entry, 'textures ada')).toBe(true);
        expect(noteMatches(entry, 'streaming d3d')).toBe(false);
    });
});

describe('safeLink', () => {
    it('opens only http and https addresses', () => {
        expect(safeLink('https://forum.cfx.re/t/1')).toBe('https://forum.cfx.re/t/1');
        expect(safeLink('javascript:alert(1)')).toBeNull();
        expect(safeLink('data:text/html,<b>')).toBeNull();
        expect(safeLink('not a link')).toBeNull();
    });
});
