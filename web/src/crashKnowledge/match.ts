import type { CrashMatch } from '../api/generated/CrashMatch';
import type { CrashNote } from '../api/generated/CrashNote';
import type { Messages } from '../i18n/en';

type Words = Messages['crashKnowledge'];

/** What an entry matches, in words: its signature, or the parts of its pattern. */
export const describeMatch = (words: Words, forms: Record<string, string>, match: CrashMatch): string => {
    if (match.signature !== null) {
        return match.signature;
    }
    const offsets =
        match.offsetFrom === null && match.offsetTo === null
            ? null
            : words.match.offsets(match.offsetFrom ?? '0', match.offsetTo ?? '…');
    return [
        match.form === null ? null : words.match.form(forms[match.form] ?? match.form),
        match.label === null ? null : words.match.label(match.label),
        match.module === null ? null : words.match.module(match.module),
        match.gameBuild === null ? null : words.match.build(match.gameBuild),
        offsets,
        match.resource === null ? null : words.match.resource(match.resource),
        match.code === null ? null : words.match.code(match.code),
    ]
        .filter((part) => part !== null)
        .join(' · ');
};

/** Whether the entry holds every word of the search, in its texts or its match. */
export const noteMatches = (note: CrashNote, search: string): boolean => {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length === 0) {
        return true;
    }
    const { match, title, cause, playerFix, serverFix, resource } = note.note;
    const haystack = [
        title,
        cause,
        playerFix,
        serverFix,
        resource ?? '',
        note.author,
        ...Object.values(match).map((part) => (part === null ? '' : String(part))),
    ]
        .join('\n')
        .toLowerCase();
    return words.every((word) => haystack.includes(word));
};

/** The address of a link, when it is one a browser opens as a page: never `javascript:` or `data:`. */
export const safeLink = (link: string): string | null => {
    try {
        const url = new URL(link);
        return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
    } catch {
        return null;
    }
};
