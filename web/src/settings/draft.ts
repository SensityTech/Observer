import { useState } from 'react';

type Change<T> = Partial<T> | ((draft: T) => Partial<T>);

type Held<T> = {
    /** What is stored, as last read. */
    read: T;
    /** What the edits go over: that, or what Observer has just stored, until it is read again. */
    from: T;
    edits: Partial<T>;
};

const same = (one: unknown, other: unknown) => one === other || JSON.stringify(one) === JSON.stringify(other);

/** The entries of `edits` that say something else than `values`. */
const unlike = <T extends object>(edits: Partial<T>, values: T) =>
    Object.fromEntries(
        Object.entries(edits).filter(([key, value]) => !same(value, values[key as keyof T])),
    ) as Partial<T>;

/** What a form shows once `sent` is stored as `saved`: that, under what was typed since. */
export const settled = <T extends object>(current: T, sent: T, saved: T): T => ({
    ...saved,
    ...unlike(current, sent),
});

/**
 * What a form shows: what is stored now, under the fields changed here. What a colleague saves
 * meanwhile shows through, and is not undone by a save that was never about it.
 */
export function useDraft<T extends object>(stored: T) {
    const [held, setHeld] = useState<Held<T>>({ read: stored, from: stored, edits: {} });
    if (!same(stored, held.read)) {
        // A field put back to what was stored is no change: it follows what is stored now.
        setHeld({ read: stored, from: stored, edits: unlike(held.edits, held.from) });
    }
    const draft: T = { ...held.from, ...held.edits };
    return {
        draft,
        setDraft: (change: Change<T>) =>
            setHeld((current) => {
                const next =
                    typeof change === 'function' ? change({ ...current.from, ...current.edits }) : change;
                return { ...current, edits: { ...current.edits, ...next } };
            }),
        discard: () => setHeld((current) => ({ ...current, edits: {} })),
        /** Once `sent` is stored as `saved`: what was typed since is what is left to save. */
        kept: (sent: T, saved: T) =>
            setHeld((current) => ({ ...current, from: saved, edits: unlike(current.edits, sent) })),
    };
}
