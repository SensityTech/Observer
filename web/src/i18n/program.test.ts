import { describe, expect, it } from 'vitest';

import { en } from './english';
import { cfxServerWords } from './program';

describe('cfxServerWords', () => {
    it('should name cfx-server wherever the words name FXServer, in texts and in what functions say', () => {
        const words = cfxServerWords(en);

        expect(words.nav.artifacts).toBe('cfx-server builds');
        expect(words.server.autoStart).toBe('Start cfx-server with Observer');
        expect(words.audit.launchFailures.notABuild).toBe('Not a cfx-server build');
        expect(words.overview.start.nowScripts('chat')).toBe(
            'cfx-server is loading the server scripts of chat.',
        );
        const folder = { ...words.serverSetup.folder, clues: null, holdsBuild: null };
        const kept = { ...words, serverSetup: { ...words.serverSetup, edition: null, folder } };
        expect(JSON.stringify(kept)).not.toContain('FXServer');
    });

    it('should keep what a text is given as it is: a folder named FXServer stays so', () => {
        const words = cfxServerWords(en);

        expect(words.serverSetup.folder.continueWith('FXServer-Enhanced')).toBe(
            en.serverSetup.folder.continueWith('FXServer-Enhanced'),
        );
        expect(words.overview.start.nowScripts('FXServer-addons')).toBe(
            'cfx-server is loading the server scripts of FXServer-addons.',
        );
    });

    it('should keep both names where the edition step sets them side by side', () => {
        const words = cfxServerWords(en);

        expect(words.serverSetup.edition.about.redm).toBe(en.serverSetup.edition.about.redm);
        expect(words.serverSetup.edition.access).toContain("as it does FXServer's");
    });
});
