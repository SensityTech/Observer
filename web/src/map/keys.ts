import type { KeyboardEvent } from 'react';

/** How far an arrow moves the map, in pixels, and with Shift. */
export const NUDGE = 80;
export const LEAP = 320;

/** What a key does to the map: move it, zoom in or out at its centre, or show it whole. */
export type MapKey =
    { kind: 'move'; x: number; y: number } | { kind: 'zoom'; closer: boolean } | { kind: 'whole' };

/**
 * The key's action, or null for a key the map leaves alone. An arrow brings into view what lies
 * the way it points. `+` and `=` share a key on most layouts.
 */
export const mapKey = (key: string, shift: boolean): MapKey | null => {
    const step = shift ? LEAP : NUDGE;
    switch (key) {
        case 'ArrowLeft':
            return { kind: 'move', x: step, y: 0 };
        case 'ArrowRight':
            return { kind: 'move', x: -step, y: 0 };
        case 'ArrowUp':
            return { kind: 'move', x: 0, y: step };
        case 'ArrowDown':
            return { kind: 'move', x: 0, y: -step };
        case '+':
        case '=':
            return { kind: 'zoom', closer: true };
        case '-':
        case '_':
            return { kind: 'zoom', closer: false };
        case '0':
        case 'Home':
            return { kind: 'whole' };
        default:
            return null;
    }
};

/**
 * Whether a key pressed is the map's: on the map itself or on a player's mark, never in a field or
 * a control of its own, and never with Ctrl, Alt or ⌘, which zoom the page or name the browser's
 * shortcuts.
 */
export const isMapKey = (event: KeyboardEvent<HTMLElement>) =>
    !event.defaultPrevented &&
    !event.nativeEvent.isComposing &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.metaKey &&
    (event.target === event.currentTarget ||
        (event.target instanceof Element && event.target.closest('[data-mark]') !== null));
