import { en, type Messages } from './en';
import type { Locale } from './locales';
import { completed } from './translation';

const TRANSLATIONS = {
    fr: () => import('./fr').then((module) => module.fr),
} satisfies Record<Exclude<Locale, 'en'>, () => Promise<unknown>>;

const english = { ...en } as Messages;
const translated = new Map<Locale, { words: unknown; catalog: Messages }>();
const loading = new Map<Locale, Promise<Messages>>();

/** Adds sections of `en/` to every catalog: each section's module calls it as it loads. */
export function addWords(sections: Partial<Messages>) {
    Object.assign(english, sections);
    for (const { words, catalog } of translated.values()) {
        Object.assign(catalog, completed(sections, words));
    }
}

/** The catalog of `locale` once it is loaded; English, which always is, until then. */
export const catalogOf = (locale: Locale): Messages =>
    locale === 'en' ? english : (translated.get(locale)?.catalog ?? english);

export const isLoaded = (locale: Locale) => locale === 'en' || translated.has(locale);

/** Loads a translation; whatever it lacks reads in English. */
export function loadCatalog(locale: Locale): Promise<Messages> {
    if (locale === 'en' || translated.has(locale)) {
        return Promise.resolve(catalogOf(locale));
    }
    const pending =
        loading.get(locale) ??
        TRANSLATIONS[locale]().then((words) => {
            const catalog = completed(english, words);
            translated.set(locale, { words, catalog });
            return catalog;
        });
    loading.set(locale, pending);
    return pending;
}
