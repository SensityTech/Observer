import { describe, expect, it } from 'vitest';

import type { ConsoleWords } from '../api/generated/ConsoleWords';
import { completionAt, fill, sharedStart, type Spot } from './complete';

const WORDS: ConsoleWords = {
    commands: ['ensure', 'exec', 'quit', 'restart', 'set', 'sets', 'start', 'stop'],
    convars: ['sv_endpointPrivacy', 'sv_hostname', 'sv_maxClients', 'onesync'],
    setOnly: ['sv_licenseKey'],
    resources: ['chat', 'garage', 'garage-props', 'ox_lib', 'my hud'],
};

const words = (line: string, caret = line.length) =>
    completionAt(line, caret, WORDS)?.suggestions.map(({ word, kind }) => `${kind}:${word}`) ?? null;

describe('completionAt', () => {
    it("should offer the commands and the convars for a command's first word, whatever the case", () => {
        expect(words('s')).toEqual([
            'command:set',
            'command:sets',
            'command:start',
            'command:stop',
            'convar:sv_endpointPrivacy',
            'convar:sv_hostname',
            'convar:sv_maxClients',
        ]);
        expect(words('SV_H')).toEqual(['convar:sv_hostname']);
        expect(words('sv_licenseKey'), 'only `set` creates it: it is no command yet').toEqual([]);
    });

    it('should offer the resources after ensure, start, stop and restart, even before a letter is typed', () => {
        expect(words('ensure ')).toEqual([
            'resource:chat',
            'resource:garage',
            'resource:garage-props',
            'resource:my hud',
            'resource:ox_lib',
        ]);
        expect(words('Restart ga')).toEqual(['resource:garage', 'resource:garage-props']);
        expect(words('quit ga')).toBeNull();
        expect(words('ensure chat ga'), 'one resource a command').toBeNull();
    });

    it('should offer every convar after set and its kin, those set alone creates too', () => {
        expect(words('set sv_l')).toEqual(['convar:sv_licenseKey']);
        expect(words('sets sv_m')).toEqual(['convar:sv_maxClients']);
    });

    it('should complete the command the caret is in, as FXServer cuts them at a semicolon', () => {
        expect(words('say "a; b"; ensure ch')).toEqual(['resource:chat']);
        expect(words('stop chat;st')).toEqual(['command:start', 'command:stop']);
    });

    it('should offer nothing inside a quote, a comment or a word, nor for an empty first word', () => {
        expect(words('ensure "ch')).toBeNull();
        expect(words('ensure chat // st')).toBeNull();
        expect(words('ensure ch', 8), 'the caret is inside the word').toBeNull();
        expect(words('')).toBeNull();
        expect(words('   ')).toBeNull();
        expect(words('stop chat; ')).toBeNull();
    });

    it('should say where the word lies, to replace only what was typed of it', () => {
        expect(completionAt('stop chat; ensure ox', 20, WORDS)).toMatchObject({
            start: 18,
            end: 20,
            typed: 'ox',
        });
        expect(completionAt('ensure ', 7, WORDS)).toMatchObject({ start: 7, end: 7, typed: '' });
    });
});

describe('sharedStart', () => {
    it('should keep what every suggestion begins with, as the first one spells it', () => {
        const spot = completionAt('restart ga', 10, WORDS) as Spot;
        expect(sharedStart(spot.suggestions)).toBe('garage');
        expect(sharedStart((completionAt('s', 1, WORDS) as Spot).suggestions)).toBe('s');
        expect(sharedStart([])).toBe('');
    });
});

describe('fill', () => {
    it('should put a whole word followed by a space, and the caret after it', () => {
        const spot = completionAt('ensure ga', 9, WORDS) as Spot;
        expect(fill('ensure ga', spot, 'garage', true)).toEqual({ line: 'ensure garage ', caret: 14 });
    });

    it('should leave a shared start without a space, and keep what follows the caret', () => {
        const spot = completionAt('restart ga; quit', 10, WORDS) as Spot;
        expect(fill('restart ga; quit', spot, 'garage', false)).toEqual({
            line: 'restart garage; quit',
            caret: 14,
        });
    });

    it('should quote a name that would not stay one word', () => {
        const spot = completionAt('ensure my', 9, WORDS) as Spot;
        expect(fill('ensure my', spot, 'my hud', true)).toEqual({ line: 'ensure "my hud" ', caret: 16 });
    });
});
