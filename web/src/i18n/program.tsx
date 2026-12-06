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
            return typeof said === 'string' ? renamed(said) : said;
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
