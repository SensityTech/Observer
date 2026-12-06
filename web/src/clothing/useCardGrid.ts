import { useRef, type KeyboardEvent, type MouseEvent } from 'react';

import type { MenuPoint } from '../components/Menu';
import { pickOf, select, selectAll, stepOf, stepTo, type Selection } from './selection';

/** How many columns the grid lays out now, read from the browser's own layout. */
const columnsOf = (grid: HTMLElement | null) =>
    grid === null ? 1 : Math.max(1, getComputedStyle(grid).gridTemplateColumns.split(' ').length);

/**
 * A grid of cards the keyboard moves across as in a file manager: the arrows, Home and End move
 * and select, Shift with them selects a range, Space adds or takes out, Ctrl A selects all, Enter
 * opens, a right click or the menu key lists what can be done. One card at a time takes the Tab key:
 * the active one, or the first.
 */
export function useCardGrid<Grid extends HTMLElement>({
    order,
    selection,
    onSelect,
    onOpen,
    onMenu,
}: {
    order: readonly string[];
    selection: Selection;
    onSelect: (selection: Selection) => void;
    onOpen: (id: string) => void;
    /** The cards a right click acts on, in order: the selection when it holds the card, else the card. */
    onMenu?: (ids: string[], at: MenuPoint) => void;
}) {
    const grid = useRef<Grid>(null);
    const focusable =
        selection.active !== null && order.includes(selection.active) ? selection.active : order[0];

    const card = (id: string) => ({
        'data-id': id,
        tabIndex: id === focusable ? 0 : -1,
        onClick: (event: MouseEvent) => onSelect(select(selection, order, id, pickOf(event))),
        onDoubleClick: () => onOpen(id),
        onContextMenu: (event: MouseEvent<HTMLElement>) => {
            if (onMenu === undefined) {
                return;
            }
            event.preventDefault();
            const picked = selection.ids.has(id) ? selection : select(selection, order, id, 'only');
            if (picked !== selection) {
                onSelect(picked);
            }
            const box = event.currentTarget.getBoundingClientRect();
            const byKey = event.clientX === 0 && event.clientY === 0;
            onMenu(
                order.filter((other) => picked.ids.has(other)),
                byKey ? { x: box.left + 8, y: box.bottom } : { x: event.clientX, y: event.clientY },
            );
        },
        onKeyDown: (event: KeyboardEvent) => {
            const step = stepOf(event.key);
            if (step !== null) {
                event.preventDefault();
                const next = order[stepTo(order.indexOf(id), order.length, columnsOf(grid.current), step)];
                if (next !== undefined) {
                    onSelect(select(selection, order, next, event.shiftKey ? 'range' : 'only'));
                    grid.current?.querySelector<HTMLElement>(`[data-id="${CSS.escape(next)}"]`)?.focus();
                }
            } else if (event.key === ' ') {
                event.preventDefault();
                onSelect(select(selection, order, id, 'toggle'));
            } else if (event.key === 'Enter') {
                event.preventDefault();
                onOpen(id);
            } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') {
                event.preventDefault();
                onSelect(selectAll(order, selection.active));
            }
        },
    });

    return { grid, card };
}
