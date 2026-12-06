/**
 * Which items of a list are selected, as a file manager has it: `active` is the one the keyboard
 * stands on and the details show, `anchor` the one a Shift range starts from.
 */
export type Selection = {
    ids: ReadonlySet<string>;
    active: string | null;
    anchor: string | null;
};

export const NOTHING: Selection = { ids: new Set(), active: null, anchor: null };

/** How a click or a key picks: alone, added or taken out (Ctrl), or up to the anchor (Shift). */
export type Pick = 'only' | 'toggle' | 'range';

export const pickOf = (event: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }): Pick =>
    event.shiftKey ? 'range' : event.ctrlKey || event.metaKey ? 'toggle' : 'only';

/** The selection once `id` is picked among `order`, the items as the page lists them. */
export function select(selection: Selection, order: readonly string[], id: string, pick: Pick): Selection {
    if (pick === 'toggle') {
        const ids = new Set(selection.ids);
        if (ids.has(id)) {
            ids.delete(id);
        } else {
            ids.add(id);
        }
        return { ids, active: id, anchor: id };
    }
    if (pick === 'range' && selection.anchor !== null) {
        const from = order.indexOf(selection.anchor);
        const to = order.indexOf(id);
        if (from !== -1 && to !== -1) {
            const [low, high] = from <= to ? [from, to] : [to, from];
            return { ids: new Set(order.slice(low, high + 1)), active: id, anchor: selection.anchor };
        }
    }
    return { ids: new Set([id]), active: id, anchor: id };
}

export const selectAll = (order: readonly string[], active: string | null): Selection => ({
    ids: new Set(order),
    active: active ?? order[0] ?? null,
    anchor: order[0] ?? null,
});

/** Leaves out what is no longer listed, after a filter or a deletion. */
export function keepListed(selection: Selection, order: readonly string[]): Selection {
    const listed = new Set(order);
    const ids = new Set([...selection.ids].filter((id) => listed.has(id)));
    const keep = (id: string | null) => (id !== null && listed.has(id) ? id : null);
    return { ids, active: keep(selection.active), anchor: keep(selection.anchor) };
}

/** A move of the keyboard in a grid of `columns`, or a list when it is 1. */
export type Step = 'left' | 'right' | 'up' | 'down' | 'first' | 'last';

export const stepOf = (key: string): Step | null =>
    (
        ({
            ArrowLeft: 'left',
            ArrowRight: 'right',
            ArrowUp: 'up',
            ArrowDown: 'down',
            Home: 'first',
            End: 'last',
        }) as const
    )[key as 'Home'] ?? null;

/** Where a step lands from `index` among `count` items laid out `columns` a row; it stays inside. */
export function stepTo(index: number, count: number, columns: number, step: Step): number {
    if (count === 0) {
        return -1;
    }
    const at = Math.min(Math.max(index, 0), count - 1);
    const moved = {
        left: at - 1,
        right: at + 1,
        up: at - columns,
        down: at + columns,
        first: 0,
        last: count - 1,
    }[step];
    if (moved < 0 || moved >= count) {
        return step === 'down' || step === 'up' ? at : Math.min(Math.max(moved, 0), count - 1);
    }
    return moved;
}
