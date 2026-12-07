import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { CrashNote } from '../api/generated/CrashNote';
import { I18nProvider } from '../i18n/I18nProvider';
import { NoteBody } from './NoteBody';

/** An entry as a hostile file could carry it, once the server let it through. */
const imported: CrashNote = {
    id: 3,
    key: '0123456789abcdef0123456789abcdef',
    origin: 'imported',
    note: {
        match: {
            signature: null,
            form: null,
            label: null,
            module: 'GTA5.exe',
            gameBuild: null,
            offsetFrom: null,
            offsetTo: null,
            resource: null,
            code: null,
        },
        title: 'Crash',
        cause: '<img src=x onerror="alert(1)"><b>bold</b>',
        playerFix: '',
        serverFix: 'Restart.',
        resource: null,
        links: ['https://forum.cfx.re/t/1', 'javascript:alert(1)'],
        confidence: 'suspected',
    },
    author: 'a community',
    written: '2026-12-07T10:00:00Z',
    editedBy: null,
    edited: null,
    version: 1,
    findings: 0,
};

describe('NoteBody', () => {
    afterEach(cleanup);

    it('shows what others wrote as text, and opens only http and https links', () => {
        const { container } = render(
            <I18nProvider>
                <NoteBody note={imported} />
            </I18nProvider>,
        );
        expect(screen.getByText(imported.note.cause)).toBeTruthy();
        expect(container.querySelector('img')).toBeNull();
        expect(container.querySelector('b')).toBeNull();
        const links = [...container.querySelectorAll('a')];
        expect(links.map((link) => link.getAttribute('href'))).toEqual(['https://forum.cfx.re/t/1']);
        expect(links[0]?.getAttribute('rel')).toBe('noopener noreferrer nofollow');
        expect(screen.getByText('javascript:alert(1)').closest('a')).toBeNull();
    });
});
