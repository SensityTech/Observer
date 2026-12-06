import { useMemo, type ReactNode } from 'react';

import type { ServerProgram } from '../api/generated/ServerProgram';
import { I18nContext, useI18n } from './context';
import type { Messages } from './en';

/** Branches that set the two programs side by side: their names stay as written. */
const KEPT = new Set(['serverSetup.edition', 'serverSetup.folder.clues', 'serverSetup.folder.holdsBuild']);

const renamed = (text: string) =>
    text
        .replaceAll('an FXServer', 'a cfx-server')
        .replaceAll('An FXServer', 'A cfx-server')
        .replaceAll('FXServer', 'cfx-server');

/** The texts inside what a function is given: names, paths and reasons, which stay as they are. */
function given(value: unknown): string[] {
    if (typeof value === 'string') {
        return [value];
    }
    if (Array.isArray(value)) {
        return value.flatMap(given);
    }
    if (value !== null && typeof value === 'object') {
        return Object.values(value).flatMap(given);
    }
    return [];
}

/** Stands in for a given text while the words around it are renamed. */
const token = (index: number) => `\u0000${index}\u0000`;

/** What a function says, renamed in its own words and never in what it was given. */
function renamedSaying(said: string, args: unknown[]) {
    const kept = [...new Set(given(args).filter((text) => text.includes('FXServer')))].toSorted(
        (one, other) => other.length - one.length,
    );
    let text = said;
    kept.forEach((each, index) => {
        text = text.replaceAll(each, token(index));
    });
    text = renamed(text);
    kept.forEach((each, index) => {
        text = text.replaceAll(token(index), each);
    });
    return text;
}

function rename(value: unknown, path: string): unknown {
    if (KEPT.has(path)) {
        return value;
    }
    if (typeof value === 'string') {
        return renamed(value);
    }
    if (typeof value === 'function') {
        return (...args: unknown[]) => {
            const said: unknown = value(...args);
            return typeof said === 'string' ? renamedSaying(said, args) : said;
        };
    }
    if (Array.isArray(value)) {
        return value.map((each, index) => rename(each, `${path}.${index}`));
    }
    if (value !== null && typeof value === 'object') {
        return Object.fromEntries(
            Object.entries(value).map(([key, each]) => [
                key,
                rename(each, path === '' ? key : `${path}.${key}`),
            ]),
        );
    }
    return value;
}

const renamedCatalogs = new WeakMap<Messages, Messages>();

/** The words with FXServer named cfx-server, for a server that runs it. */
export const cfxServerWords = (t: Messages): Messages => {
    let words = renamedCatalogs.get(t);
    if (words === undefined) {
        words = rename(t, '') as Messages;
        renamedCatalogs.set(t, words);
    }
    return words;
};

/** The words below it name the program `program` the server runs, FXServer while unknown. */
export function ProgramWords({ program, children }: { program: ServerProgram | null; children: ReactNode }) {
    const i18n = useI18n();
    const value = useMemo(
        () => (program === 'cfxServer' ? { ...i18n, t: cfxServerWords(i18n.t) } : i18n),
        [i18n, program],
    );
    return <I18nContext value={value}>{children}</I18nContext>;
}
