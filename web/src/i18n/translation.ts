// A translation is written against the English catalog but never has to keep up with it: whatever
// it lacks, or no longer matches, reads in English. So a key added in `en.ts` breaks no build.

import type { Messages } from './en';

type AnyMessage = (...args: never[]) => unknown;

/**
 * What a translation may hold for a part of the catalog. A key the catalog dropped is no type
 * error, and a message whose kind changed (a sentence that took a value) is accepted, then read in
 * English: both only show in the coverage report.
 */
export type Translation<T> = T extends string
    ? string | AnyMessage
    : T extends (...args: infer A) => infer R
      ? ((...args: A) => R extends string ? string : R) | string
      : T extends readonly (infer E)[]
        ? readonly Translation<E>[]
        : T extends object
          ? { readonly [K in keyof T]?: Translation<T[K]> }
          : T;

/** One section of a translation, its messages typed by the English section of the same name. */
export const section = <K extends keyof Messages, T extends Translation<Messages[K]>>(_key: K, words: T): T =>
    words;

/** A part of a section, for a section long enough to span several files: `piece<Messages['a']['b']>()({…})`. */
export const piece =
    <T>() =>
    <W extends Translation<T>>(words: W): W =>
        words;

const isRecord = (value: unknown): value is Record<string, unknown> =>
    typeof value === 'object' && value !== null && !Array.isArray(value);

const sameKind = (source: unknown, translated: unknown) =>
    typeof source === typeof translated && Array.isArray(source) === Array.isArray(translated);

/** The catalog `source` with every message `translation` has, of the same kind, in its place. */
export function completed<T>(source: T, translation: unknown): T {
    if (isRecord(source)) {
        const words = isRecord(translation) ? translation : {};
        return Object.fromEntries(
            Object.entries(source).map(([key, each]) => [key, completed(each, words[key])]),
        ) as T;
    }
    if (Array.isArray(source)) {
        const words: unknown[] = Array.isArray(translation) ? translation : [];
        return source.map((each, index) => completed(each, words[index])) as T;
    }
    return sameKind(source, translation) ? (translation as T) : source;
}

export type Coverage = {
    /** Messages English has and the translation lacks: they read in English. */
    missing: string[];
    /** Messages the translation keeps that English no longer has: dead, to delete. */
    stale: string[];
    /** Messages of another kind than English's, a sentence for a function or the reverse: read in English. */
    mismatched: string[];
};

/** How far `translation` covers `source`, each message named by its path. */
export function coverage(source: unknown, translation: unknown, path = ''): Coverage {
    const found: Coverage = { missing: [], stale: [], mismatched: [] };
    const at = (key: string | number) => (path === '' ? String(key) : `${path}.${key}`);
    const add = (more: Coverage) => {
        found.missing.push(...more.missing);
        found.stale.push(...more.stale);
        found.mismatched.push(...more.mismatched);
    };
    if (isRecord(source) && isRecord(translation)) {
        for (const [key, each] of Object.entries(source)) {
            if (Object.hasOwn(translation, key)) {
                add(coverage(each, translation[key], at(key)));
            } else {
                found.missing.push(...leaves(each, at(key)));
            }
        }
        found.stale.push(
            ...Object.keys(translation)
                .filter((key) => !Object.hasOwn(source, key))
                .map(at),
        );
        return found;
    }
    if (Array.isArray(source) && Array.isArray(translation)) {
        source.forEach((each, index) => {
            if (index < translation.length) {
                add(coverage(each, translation[index], at(index)));
            } else {
                found.missing.push(...leaves(each, at(index)));
            }
        });
        found.stale.push(...translation.slice(source.length).map((_, index) => at(source.length + index)));
        return found;
    }
    if (!sameKind(source, translation)) {
        found.mismatched.push(path);
    }
    return found;
}

function leaves(value: unknown, path: string): string[] {
    if (isRecord(value)) {
        return Object.entries(value).flatMap(([key, each]) => leaves(each, `${path}.${key}`));
    }
    if (Array.isArray(value)) {
        return value.flatMap((each, index) => leaves(each, `${path}.${index}`));
    }
    return [path];
}
