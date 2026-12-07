import type { ClothingProjectDelta } from '../api/generated/clothing/ClothingProjectDelta';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Item } from '../api/generated/clothing/Item';

/**
 * The view an edit, an Undo or a Redo left, from the view held and what the move changed of it. The
 * garments the move did not touch stay the same objects. None when the delta does not fit the view
 * held, which then has to be read again.
 */
export function applyDelta(
    view: ClothingProjectView,
    delta: ClothingProjectDelta,
): ClothingProjectView | null {
    const held = new Map(view.project.items.map((item) => [item.id, item]));
    const fresh = new Map(delta.items.map((item) => [item.id, item]));
    const removed = new Set(delta.removed);
    if (delta.removed.some((id) => !held.has(id))) {
        return null;
    }
    const ids =
        delta.order ??
        view.project.items
            .filter((item) => !removed.has(item.id))
            .map((item) => item.id)
            .concat(delta.items.filter((item) => !held.has(item.id)).map((item) => item.id));
    const items: Item[] = [];
    for (const id of ids) {
        const item = fresh.get(id) ?? held.get(id);
        if (item === undefined) {
            return null;
        }
        items.push(item);
    }
    if (delta.positions.length !== items.length) {
        return null;
    }
    const facts = { ...view.facts };
    for (const digest of delta.forgotten) {
        delete facts[digest];
    }
    return {
        project: { ...delta.project, items },
        revision: delta.revision,
        positions: delta.positions,
        facts: Object.assign(facts, delta.facts),
        budgets: delta.budgets,
        findings: delta.findings,
        state: delta.state,
        history: delta.history,
        changed: delta.changed,
    };
}
