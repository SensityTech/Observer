import { useEffect } from 'react';

import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { Spot, Suggestion } from './complete';

/** The suggestions listed at once: the rest come as more of the word is typed. */
export const SHOWN = 50;

/** The list open under the command line, with the one the keys stand on. */
export type Menu = { spot: Spot; active: number };

export const optionId = (list: string, index: number) => `${list}-${index}`;

/**
 * What may complete the word being typed, above the command line. The keyboard stays in the
 * field, which moves through the list: a press on an option only picks it.
 */
export function Suggestions({
    id,
    menu,
    onPoint,
    onChoose,
}: {
    id: string;
    menu: Menu;
    onPoint: (index: number) => void;
    onChoose: (suggestion: Suggestion) => void;
}) {
    const { t } = useI18n();
    const words = t.console.complete;
    const { suggestions, typed } = menu.spot;
    const shown = suggestions.slice(0, SHOWN);

    useEffect(() => {
        document.getElementById(optionId(id, menu.active))?.scrollIntoView?.({ block: 'nearest' });
    }, [id, menu.active]);

    return (
        <div className="absolute right-4 bottom-full left-4 z-30 mb-1.5 rounded-box border border-line-strong bg-surface p-1.5 shadow-pop max-md:right-3 max-md:left-3">
            <div
                // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- the combobox's own listbox, which the field drives
                role="listbox"
                id={id}
                aria-label={words.label}
                className="max-h-64 overflow-y-auto scrollbar-thin"
            >
                {shown.map((suggestion, index) => (
                    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- the field's keys choose it
                    <div
                        key={`${suggestion.kind}:${suggestion.word}`}
                        id={optionId(id, index)}
                        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- an option of the combobox's listbox
                        role="option"
                        tabIndex={-1}
                        aria-selected={index === menu.active}
                        className={cn(
                            'flex cursor-pointer items-center gap-3 rounded-sm px-2.5 py-1.5 max-md:min-h-11',
                            index === menu.active && 'bg-accent-soft',
                        )}
                        // The field keeps the keyboard: a press on an option must not blur it first.
                        onMouseDown={(event) => event.preventDefault()}
                        onMouseMove={() => onPoint(index)}
                        onClick={() => onChoose(suggestion)}
                    >
                        <span className="min-w-0 font-mono text-ui [overflow-wrap:anywhere] [font-variant-ligatures:none]">
                            <b className="font-semibold">{suggestion.word.slice(0, typed.length)}</b>
                            {suggestion.word.slice(typed.length)}
                        </span>
                        <span className="ml-auto flex-none text-small text-ink-3">
                            {words.kinds[suggestion.kind]}
                        </span>
                    </div>
                ))}
            </div>
            {suggestions.length > shown.length && (
                <p className="px-2.5 pt-1.5 pb-1 text-small text-ink-3">
                    {words.more(suggestions.length - shown.length)}
                </p>
            )}
            <div
                className="mt-1 hidden flex-wrap items-center gap-x-3.5 gap-y-1 border-t border-line px-2.5 pt-2 pb-1 text-small text-ink-3 md:flex"
                aria-hidden="true"
            >
                <span className="inline-flex items-center gap-1.25">
                    <kbd className="kbd">↑</kbd>
                    <kbd className="kbd">↓</kbd>
                    {words.move}
                </span>
                <span className="inline-flex items-center gap-1.25">
                    <kbd className="kbd">{words.tabKey}</kbd>
                    <kbd className="kbd">{t.console.enterKey}</kbd>
                    {words.choose}
                </span>
                <span className="inline-flex items-center gap-1.25">
                    <kbd className="kbd">{words.escapeKey}</kbd>
                    {words.close}
                </span>
            </div>
        </div>
    );
}
