/// <reference types="vitest/jsdom" />
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { catalogOf, isLoaded, loadCatalog } from './catalog';
import { I18nProvider, useI18n } from './I18nProvider';
import type { Locale } from './locales';

function Shown() {
    const { locale, setLocale, t } = useI18n();
    return (
        <>
            <p>{`${locale}: ${t.common.cancel}`}</p>
            <button type="button" onClick={() => setLocale('fr')}>
                fr
            </button>
            <button type="button" onClick={() => setLocale('en')}>
                en
            </button>
        </>
    );
}

const choose = (locale: Locale) => fireEvent.click(screen.getByRole('button', { name: locale }));

const shown = () =>
    render(
        <I18nProvider>
            <Shown />
        </I18nProvider>,
    );

// In this order: French loads once per file, and the first test needs it not loaded yet.
describe('I18nProvider', () => {
    afterEach(() => {
        cleanup();
        localStorage.clear();
    });

    it('should keep the language picked last when one picked before it loads later', async () => {
        expect(isLoaded('fr')).toBe(false);
        shown();

        choose('fr');
        choose('en');
        await act(() => loadCatalog('fr'));

        expect(screen.getByText('en: Cancel')).toBeDefined();
        expect(localStorage.getItem('observer.locale')).toBe('en');
    });

    it('should switch to French once its words have loaded', async () => {
        shown();
        expect(screen.getByText('en: Cancel')).toBeDefined();

        choose('fr');
        await act(() => loadCatalog('fr'));

        expect(screen.getByText('fr: Annuler')).toBeDefined();
        expect(localStorage.getItem('observer.locale')).toBe('fr');
    });
});

describe('the catalog', () => {
    it('should give a section of en/ that loads after French its French words', async () => {
        const french = await loadCatalog('fr');
        expect(Object.hasOwn(french, 'about')).toBe(false);

        await import('./en/about');

        expect(catalogOf('en').about.title).toBe('About');
        expect(catalogOf('fr').about.title).toBe('À propos');
    });
});
