import type { Language } from '../api/generated/Language';

// English is the default whatever the browser's language: the operator picks another one explicitly.
export const DEFAULT_LOCALE = 'en';

/** Every language the panel speaks. Their words load in `catalog.ts`. */
export const LOCALES = {
    en: { label: 'English', short: 'EN' },
    fr: { label: 'Français', short: 'FR' },
} satisfies Record<Language, { label: string; short: string }>;

export type Locale = keyof typeof LOCALES;

export const isLocale = (value: unknown): value is Locale =>
    typeof value === 'string' && Object.hasOwn(LOCALES, value);
