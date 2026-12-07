import type { Language } from '../api/generated/Language';
import { en, type Messages } from './en';
import { fr } from './fr';
import { completed } from './translation';

// English is the default whatever the browser's language: the operator picks another one explicitly.
export const DEFAULT_LOCALE = 'en';

/** Every language the panel speaks. A translation lacks nothing: what it misses reads in English. */
export const LOCALES = {
    en: { label: 'English', short: 'EN', messages: en },
    fr: { label: 'Français', short: 'FR', messages: completed<Messages>(en, fr) },
} satisfies Record<Language, { label: string; short: string; messages: Messages }>;

export type Locale = keyof typeof LOCALES;

export const isLocale = (value: unknown): value is Locale =>
    typeof value === 'string' && Object.hasOwn(LOCALES, value);
