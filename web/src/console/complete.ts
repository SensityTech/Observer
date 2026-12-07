// Completion of the command line. It reads the line the way FXServer will (`Console.cpp`, as
// `observer-fxserver/src/command.rs` reproduces it): commands cut at `;` outside quotes, words cut
// at blanks, quotes grouping one. It only ever fills the field: sending stays the user's Enter.

import type { ConsoleWords } from '../api/generated/ConsoleWords';

export type WordKind = 'command' | 'convar' | 'resource';

export type Suggestion = { word: string; kind: WordKind };

/** The word the caret ends, where it lies in the line, and what may take its place. */
export type Spot = { start: number; end: number; typed: string; suggestions: Suggestion[] };

/** The commands whose first argument is a resource FXServer knows. */
const RESOURCE_COMMANDS = new Set(['ensure', 'start', 'stop', 'restart']);
/** The commands whose first argument is a convar's name (`Console.Variables.cpp`). */
const CONVAR_COMMANDS = new Set(['set', 'seta', 'sets', 'setr', 'toggle', 'vstr']);

/** FXServer's blanks: the space and what comes before it, and bytes past ASCII. */
const blank = (char: string) => {
    const code = char.charCodeAt(0);
    return code <= 32 || code > 127;
};

const opensComment = (text: string, at: number) =>
    text[at] === '#' || text.startsWith('//', at) || text.startsWith('/*', at);

/** The words of `command` up to its end, or null when the end falls in a quote or a comment. */
const wordsOf = (command: string): { starts: number[]; words: string[] } | null => {
    const starts: number[] = [];
    const words: string[] = [];
    let at = 0;
    while (at < command.length) {
        while (at < command.length && blank(command[at] ?? '')) {
            at += 1;
        }
        if (at >= command.length) {
            break;
        }
        if (opensComment(command, at) || command[at] === '"') {
            return null;
        }
        const start = at;
        while (at < command.length && !blank(command[at] ?? '') && command[at] !== '"') {
            if (opensComment(command, at)) {
                return null;
            }
            at += 1;
        }
        if (command[at] === '"') {
            return null;
        }
        starts.push(start);
        words.push(command.slice(start, at));
    }
    return { starts, words };
};

/** Whether a word goes in the line as it is, or needs quotes to stay one word. */
const written = (word: string) =>
    [...word].some((char) => blank(char)) || /[;#]|\/\/|\/\*/.test(word) ? `"${word}"` : word;

const startsWith = (word: string, typed: string) => word.toLowerCase().startsWith(typed.toLowerCase());

const sorted = (suggestions: Suggestion[]) =>
    suggestions.toSorted((a, b) => a.word.localeCompare(b.word, 'en', { sensitivity: 'base' }));

/** Each word once, whatever its case, the first kind it came with kept. */
const once = (suggestions: Suggestion[]) => {
    const seen = new Set<string>();
    return suggestions.filter(({ word }) => {
        const key = word.toLowerCase();
        if (seen.has(key)) {
            return false;
        }
        seen.add(key);
        return true;
    });
};

/**
 * What may complete the word the caret ends in `line`: a command or a convar as a command's first
 * word, a resource after `ensure`, `start`, `stop` and `restart`, a convar after `set` and its
 * kin. Null when the caret is inside a word, a quote or a comment, or when nothing is typed of a
 * command's first word, so that Tab still leaves an empty field.
 */
export const completionAt = (line: string, caret: number, words: ConsoleWords): Spot | null => {
    const after = line[caret];
    if (after !== undefined && !blank(after) && after !== ';') {
        return null;
    }
    const before = line.slice(0, caret);
    let quoted = false;
    let commandStart = 0;
    for (let at = 0; at < before.length; at += 1) {
        if (before[at] === '"') {
            quoted = !quoted;
        } else if (before[at] === ';' && !quoted) {
            commandStart = at + 1;
        }
    }
    if (quoted) {
        return null;
    }
    const command = before.slice(commandStart);
    const parsed = wordsOf(command);
    if (parsed === null) {
        return null;
    }
    const ended = command.length === 0 || blank(command.at(-1) ?? ' ');
    const index = ended ? parsed.words.length : parsed.words.length - 1;
    const typed = ended ? '' : (parsed.words.at(-1) ?? '');
    const start = ended ? caret : commandStart + (parsed.starts.at(-1) ?? 0);

    let suggestions: Suggestion[];
    if (index === 0) {
        if (typed === '') {
            return null;
        }
        suggestions = [
            ...words.commands.map((word): Suggestion => ({ word, kind: 'command' })),
            ...words.convars.map((word): Suggestion => ({ word, kind: 'convar' })),
        ];
    } else if (index === 1 && RESOURCE_COMMANDS.has(parsed.words[0]?.toLowerCase() ?? '')) {
        suggestions = words.resources.map((word) => ({ word, kind: 'resource' }));
    } else if (index === 1 && CONVAR_COMMANDS.has(parsed.words[0]?.toLowerCase() ?? '')) {
        suggestions = [...words.convars, ...words.setOnly].map((word) => ({ word, kind: 'convar' }));
    } else {
        return null;
    }
    const kept = suggestions.filter(({ word }) => !word.includes('"') && startsWith(word, typed));
    return { start, end: caret, typed, suggestions: sorted(once(kept)) };
};

/** What every suggestion begins with, as the first one spells it. */
export const sharedStart = (suggestions: readonly Suggestion[]) => {
    const [first, ...rest] = suggestions;
    if (first === undefined) {
        return '';
    }
    let length = first.word.length;
    for (const { word } of rest) {
        let same = 0;
        while (
            same < length &&
            same < word.length &&
            word[same]?.toLowerCase() === first.word[same]?.toLowerCase()
        ) {
            same += 1;
        }
        length = same;
    }
    return first.word.slice(0, length);
};

/**
 * The line with `word` in the spot's place, and where the caret goes. A whole word is followed by
 * a space, for the next one; a shared start is not.
 */
export const fill = (
    line: string,
    spot: Spot,
    word: string,
    whole: boolean,
): { line: string; caret: number } => {
    const text = whole ? written(word) : word;
    const rest = line.slice(spot.end);
    const space = whole && !rest.startsWith(' ') ? ' ' : '';
    const caret = spot.start + text.length + (whole ? 1 : 0);
    return { line: line.slice(0, spot.start) + text + space + rest, caret };
};
