import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';

import { I18nContext, type I18n } from './context';
import {
    formatBitRate,
    formatBytes,
    formatDateTime,
    formatDuration,
    formatElapsed,
    formatMilliseconds,
    formatNumber,
    formatPercent,
    formatPlayTime,
    formatTimestamp,
} from './format';
import { catalogOf, isLoaded, loadCatalog } from './catalog';
import { DEFAULT_LOCALE, isLocale, type Locale } from './locales';

export { useI18n } from './context';

const STORAGE_KEY = 'observer.locale';

const savedLocale = (): Locale => {
    try {
        const saved = localStorage.getItem(STORAGE_KEY);
        return isLocale(saved) ? saved : DEFAULT_LOCALE;
    } catch {
        return DEFAULT_LOCALE;
    }
};

/** Loads the language this browser last read the panel in, before the panel first shows. */
export const loadSavedLocale = () => loadCatalog(savedLocale());

const firstLocale = (): Locale => {
    const saved = savedLocale();
    return isLoaded(saved) ? saved : DEFAULT_LOCALE;
};

export function I18nProvider({ children }: { children: ReactNode }) {
    const [locale, setLocaleState] = useState<Locale>(firstLocale);
    const wanted = useRef(locale);

    useEffect(() => {
        document.documentElement.lang = locale;
    }, [locale]);

    const value = useMemo<I18n>(
        () => ({
            locale,
            t: catalogOf(locale),
            setLocale: (next) => {
                // The panel keeps its language until the next one has loaded, and a language
                // that loads late never overrides one picked since.
                wanted.current = next;
                void loadCatalog(next).then(
                    () => {
                        if (wanted.current === next) {
                            setLocaleState(next);
                        }
                    },
                    () => undefined,
                );
                try {
                    localStorage.setItem(STORAGE_KEY, next);
                } catch {
                    // Private browsing: the choice lasts for this page only.
                }
            },
            format: {
                number: (number, options) => formatNumber(locale, number, options),
                bytes: (bytes, options) => formatBytes(locale, bytes, options),
                bitRate: (bytesPerSecond) => formatBitRate(locale, bytesPerSecond),
                percent: (percent) => formatPercent(locale, percent),
                milliseconds: (ms) => formatMilliseconds(locale, ms),
                dateTime: (date, options) => formatDateTime(locale, date, options),
                duration: (seconds) => formatDuration(locale, seconds),
                elapsed: (seconds) => formatElapsed(locale, seconds),
                playTime: (ms, options) => formatPlayTime(locale, ms, options),
                timestamp: (rfc3339, options) => formatTimestamp(new Date(rfc3339), options),
            },
        }),
        [locale],
    );

    return <I18nContext value={value}>{children}</I18nContext>;
}
