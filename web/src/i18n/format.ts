// Locale-aware formatting. Message catalogs and components both go through these helpers, so a
// number or a size reads the same way everywhere in a given language.

export type PluralForms = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };

const pluralRules = new Map<string, Intl.PluralRules>();

export const plural = (locale: string, count: number, forms: PluralForms) => {
    let rules = pluralRules.get(locale);
    if (rules === undefined) {
        rules = new Intl.PluralRules(locale);
        pluralRules.set(locale, rules);
    }
    return forms[rules.select(count)] ?? forms.other;
};

const numberFormats = new Map<string, Intl.NumberFormat>();

export const formatNumber = (locale: string, value: number, options?: Intl.NumberFormatOptions) => {
    const key = options === undefined ? locale : `${locale} ${JSON.stringify(options)}`;
    let format = numberFormats.get(key);
    if (format === undefined) {
        format = new Intl.NumberFormat(locale, options);
        numberFormats.set(key, format);
    }
    return format.format(value);
};

/** Three significant digits and one decimal at most: `6.8 ms`, `22.1 GB`, `412 ms`, `182%`. */
export const FIGURE = {
    maximumSignificantDigits: 3,
    maximumFractionDigits: 1,
    roundingPriority: 'lessPrecision',
} satisfies Intl.NumberFormatOptions;

const figure = (locale: string, value: number) => formatNumber(locale, value, FIGURE);

/** The language part of a tag: `fr` for `fr-FR`. */
const languageOf = (locale: string) => locale.split('-')[0] ?? locale;

const ENGLISH_BYTES = [' KB', ' MB', ' GB', ' TB'];

/** Each language's units, after the number: French counts octets, `Ko` to `To`. */
const BYTE_UNITS: Record<string, readonly string[]> = {
    en: ENGLISH_BYTES,
    fr: ['\u00a0Ko', '\u00a0Mo', '\u00a0Go', '\u00a0To'],
};

const byteUnits = (locale: string) => BYTE_UNITS[languageOf(locale)] ?? ENGLISH_BYTES;

type Spans = { second: string; minute: string; hour: string; day: string; hourMinute: string };

const ENGLISH_SPANS: Spans = { second: ' s', minute: ' min', hour: 'h', day: 'd', hourMinute: 'm' };

/**
 * How each language writes a span's units after its number. English packs the compound ones,
 * `2h 14m`; French keeps a space before each, `2 h 14 min`, as it writes `15 min`.
 */
const SPANS: Record<string, Spans> = {
    en: ENGLISH_SPANS,
    fr: { second: '\u00a0s', minute: '\u00a0min', hour: '\u00a0h', day: '\u00a0j', hourMinute: '\u00a0min' },
};

const spans = (locale: string) => SPANS[languageOf(locale)] ?? ENGLISH_SPANS;

/**
 * Memory and disk in multiples of 1024 labelled `KB` to `TB`, as Windows' Task Manager shows them,
 * so a host of 64 GiB reads `64 GB`. Whole bytes take Intl's long name: `512 bytes`. A `signed`
 * growth reads `+180 MB`, and `0 bytes` once it rounds to nothing either way. `digits` fixes the
 * decimals, for a scale whose marks would read alike: `1.13 MB`.
 */
export const formatBytes = (
    locale: string,
    bytes: number,
    { signed = false, digits }: { signed?: boolean; digits?: number } = {},
) => {
    const signDisplay = signed ? 'exceptZero' : 'auto';
    // Rates come with decimals: 1023.6 bytes a second would read `1,024 bytes` once rounded.
    if (Math.round(Math.abs(bytes)) < 1024) {
        return formatNumber(locale, bytes, {
            style: 'unit',
            unit: 'byte',
            unitDisplay: 'long',
            maximumFractionDigits: 0,
            signDisplay,
        });
    }
    const units = byteUnits(locale);
    let value = bytes / 1024;
    let unit = 0;
    while (Math.abs(value) >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }
    const decimals =
        digits === undefined ? FIGURE : { minimumFractionDigits: digits, maximumFractionDigits: digits };
    return `${formatNumber(locale, value, { ...decimals, signDisplay })}${units[unit] ?? ''}`;
};

const BIT_RATE_UNITS = ['bit/s', 'kbit/s', 'Mbit/s', 'Gbit/s'] as const;

/** A rate in bytes per second, as networks quote it: bits, in multiples of 1000. */
export const formatBitRate = (locale: string, bytesPerSecond: number) => {
    let value = bytesPerSecond * 8;
    let unit = 0;
    while (Math.abs(value) >= 1000 && unit < BIT_RATE_UNITS.length - 1) {
        value /= 1000;
        unit += 1;
    }
    return `${figure(locale, value)} ${BIT_RATE_UNITS[unit]}`;
};

/** A percentage as the API gives it, `182.0` for 182%, written against its number. */
export const formatPercent = (locale: string, percent: number) =>
    formatNumber(locale, percent / 100, { ...FIGURE, style: 'percent' });

/** Under a millisecond, two significant digits: a fast disk reads `0.04 ms`, not `0 ms`. */
export const formatMilliseconds = (locale: string, ms: number) =>
    `${Math.abs(ms) < 1 ? formatNumber(locale, ms, { maximumSignificantDigits: 2 }) : figure(locale, ms)} ms`;

/**
 * A span of time as the panel words it: `12 s`, `15 min`, `2h 14m`, `3h`, `3d 4h`. Intl's own
 * relative formats read `3 hr.`, so the units are written out here and only the numbers localised.
 */
export const formatDuration = (locale: string, totalSeconds: number) => {
    const n = (value: number) => formatNumber(locale, value);
    const unit = spans(locale);
    const seconds = Math.max(0, Math.ceil(totalSeconds));
    if (seconds < 60) {
        return `${n(seconds)}${unit.second}`;
    }
    if (seconds < 3600) {
        return `${n(Math.ceil(seconds / 60))}${unit.minute}`;
    }
    const minutes = Math.floor(seconds / 60);
    if (minutes < 24 * 60) {
        const hours = Math.floor(minutes / 60);
        return minutes % 60 === 0
            ? `${n(hours)}${unit.hour}`
            : `${n(hours)}${unit.hour} ${n(minutes % 60)}${unit.hourMinute}`;
    }
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);
    return hours % 24 === 0 ? `${n(days)}${unit.day}` : `${n(days)}${unit.day} ${n(hours % 24)}${unit.hour}`;
};

/**
 * A time that runs, to the second under an hour: `45 s`, `2 min 32 s`, then as a duration. Rounded
 * down: a counter never shows time that has not passed.
 */
export const formatElapsed = (locale: string, totalSeconds: number) => {
    const seconds = Math.max(0, Math.floor(totalSeconds));
    if (seconds < 60 || seconds >= 3600) {
        return formatDuration(locale, seconds);
    }
    const n = (value: number) => formatNumber(locale, value);
    const unit = spans(locale);
    const minutes = `${n(Math.floor(seconds / 60))}${unit.minute}`;
    return seconds % 60 === 0 ? minutes : `${minutes} ${n(seconds % 60)}${unit.second}`;
};

/**
 * Play time, in the hours players and txAdmin count it in, never in days: `0h`, `45 s`, `15 min`,
 * `2h 14m`, `312h`. Past 100 hours the minutes are noise and left out. Rounded down: time not
 * played yet is never shown. A `signed` difference reads `+2h 14m`, its sign written by Intl on
 * the first figure.
 */
export const formatPlayTime = (locale: string, ms: number, { signed = false } = {}) => {
    const n = (value: number) => formatNumber(locale, value);
    const unit = spans(locale);
    const first = (value: number) =>
        formatNumber(locale, ms < 0 ? -value : value, { signDisplay: signed ? 'exceptZero' : 'auto' });
    const seconds = Math.floor(Math.abs(signed ? ms : Math.max(0, ms)) / 1000);
    if (seconds === 0) {
        return `${n(0)}${unit.hour}`;
    }
    if (seconds < 60) {
        return `${first(seconds)}${unit.second}`;
    }
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) {
        return `${first(minutes)}${unit.minute}`;
    }
    const hours = Math.floor(minutes / 60);
    return hours >= 100 || minutes % 60 === 0
        ? `${first(hours)}${unit.hour}`
        : `${first(hours)}${unit.hour} ${n(minutes % 60)}${unit.hourMinute}`;
};

const pad = (value: number) => String(value).padStart(2, '0');

/** Tables and logs read dates in ISO order in every language: `2026-10-28 14:02:07`, local time. */
export const formatTimestamp = (date: Date, { seconds = true } = {}) => {
    const day = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
    const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
    return seconds ? `${day} ${time}:${pad(date.getSeconds())}` : `${day} ${time}`;
};

export const formatDateTime = (locale: string, date: Date, options?: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(locale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        hourCycle: 'h23',
        ...options,
    }).format(date);

// Schedule times read in the schedule's zone on every screen, never in the browser's.

/** `zone` when this browser knows it, else UTC. */
export const knownZone = (zone: string) => {
    try {
        return new Intl.DateTimeFormat('en', { timeZone: zone }).resolvedOptions().timeZone ? zone : 'UTC';
    } catch {
        return 'UTC';
    }
};

/** A wall time in `zone` on a 24-hour clock: `04:00`, or `04:00:07` with its seconds. */
export const formatClock = (
    locale: string,
    instant: string | number,
    zone: string,
    { seconds = false } = {},
) =>
    new Intl.DateTimeFormat(locale, {
        hour: '2-digit',
        minute: '2-digit',
        second: seconds ? '2-digit' : undefined,
        hourCycle: 'h23',
        timeZone: knownZone(zone),
    }).format(new Date(instant));

/**
 * A day in `zone`: `Wed 29 Oct`, or `29 Oct` without the weekday. Intl gives the names; the order
 * stays the panel's in every language, as the timestamps' does.
 */
export const formatDay = (
    locale: string,
    instant: string | number,
    zone: string,
    { weekday = true } = {},
) => {
    const parts = new Intl.DateTimeFormat(locale, {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
        timeZone: knownZone(zone),
    }).formatToParts(new Date(instant));
    const part = (type: Intl.DateTimeFormatPartTypes) =>
        parts.find((each) => each.type === type)?.value ?? '';
    const day = `${part('day')} ${part('month')}`;
    return weekday ? `${part('weekday')} ${day}` : day;
};

/** The day of `instant` in `zone`, as `2026-10-29`, to tell whether two instants share one. */
export const zoneDate = (instant: string | number, zone: string) =>
    new Intl.DateTimeFormat('en-CA', {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        timeZone: knownZone(zone),
    }).format(new Date(instant));

/** The offset of `zone` at `instant`: `UTC+1`, `UTC+5:30`, `UTC`. */
export const zoneOffset = (locale: string, zone: string, instant: string | number) => {
    const name = new Intl.DateTimeFormat(locale, { timeZoneName: 'shortOffset', timeZone: knownZone(zone) })
        .formatToParts(new Date(instant))
        .find((part) => part.type === 'timeZoneName')?.value;
    const offset = (name ?? 'GMT').replace('GMT', 'UTC');
    return offset === 'UTC+0' ? 'UTC' : offset;
};

/** A calendar day the API gives as `2026-10-28`, named as `formatDay` names one, never moved by a zone. */
export const formatCalendarDay = (locale: string, day: string, { weekday = true } = {}) =>
    formatDay(locale, `${day}T12:00:00Z`, 'UTC', { weekday });
