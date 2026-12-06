import { useEffect, useEffectEvent } from 'react';

/**
 * A key as the clothing shortcuts name it: `mod+z`, `mod+shift+z`, `j`, `delete`, `?`. `mod` is
 * Ctrl, or ⌘ on a Mac; Shift is named only with a letter or a named key, since it already makes
 * `?` out of `/`.
 */
export const comboOf = (
    event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>,
) => {
    const key = event.key === ' ' ? 'space' : event.key.toLowerCase();
    const named = key.length > 1 || /^[a-z]$/.test(key);
    return [
        event.ctrlKey || event.metaKey ? 'mod' : null,
        event.altKey ? 'alt' : null,
        event.shiftKey && named ? 'shift' : null,
        key,
    ]
        .filter((part) => part !== null)
        .join('+');
};

/** Whether keys pressed there are typing, which the page's shortcuts leave alone. */
export const typingInto = (target: EventTarget | null) =>
    target instanceof HTMLElement &&
    (target.isContentEditable ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement ||
        (target instanceof HTMLInputElement &&
            !['checkbox', 'radio', 'button', 'submit', 'reset', 'range', 'color'].includes(target.type)));

/** Whether a dialog over the page holds the key: the page under it is inert. */
const inDialog = (target: EventTarget | null) =>
    target instanceof Element &&
    target.closest('dialog[open], [role="dialog"], [role="alertdialog"]') !== null;

export type Shortcuts = Partial<Record<string, (event: KeyboardEvent) => void>>;

/**
 * The page's keyboard shortcuts, by combo (see `comboOf`). They stay out of fields and dialogs,
 * and out of keys something under them already took.
 */
export function useShortcuts(shortcuts: Shortcuts, enabled = true) {
    const run = useEffectEvent((event: KeyboardEvent) => {
        const shortcut = shortcuts[comboOf(event)];
        if (shortcut !== undefined) {
            event.preventDefault();
            shortcut(event);
        }
    });
    useEffect(() => {
        if (!enabled) {
            return;
        }
        const press = (event: KeyboardEvent) => {
            if (
                event.defaultPrevented ||
                event.isComposing ||
                typingInto(event.target) ||
                inDialog(event.target)
            ) {
                return;
            }
            run(event);
        };
        window.addEventListener('keydown', press);
        return () => window.removeEventListener('keydown', press);
    }, [enabled]);
}
