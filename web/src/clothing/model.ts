import type { Gender } from '../api/generated/clothing/Gender';
import type { Item } from '../api/generated/clothing/Item';
import type { Project } from '../api/generated/clothing/Project';
import type { Slot } from '../api/generated/clothing/Slot';
import type { SlotUse } from '../api/generated/clothing/SlotUse';

/** Each slot's place among the 25: its component id, or 12 plus its anchor. */
const RANK = {
    head: 0,
    berd: 1,
    hair: 2,
    uppr: 3,
    lowr: 4,
    hand: 5,
    feet: 6,
    teef: 7,
    accs: 8,
    task: 9,
    decl: 10,
    jbib: 11,
    p_head: 12,
    p_eyes: 13,
    p_ears: 14,
    p_mouth: 15,
    p_lhand: 16,
    p_rhand: 17,
    p_lwrist: 18,
    p_rwrist: 19,
    p_hip: 20,
    p_lfoot: 21,
    p_rfoot: 22,
    p_unk1: 23,
    p_unk2: 24,
} satisfies Record<Slot, number>;

/** The slots in the game's order: the twelve components by id, then the thirteen props by anchor. */
export const SLOTS = (Object.keys(RANK) as Slot[]).toSorted((a, b) => RANK[a] - RANK[b]);

/** Whether a slot holds a prop, attached at an anchor, rather than a component. */
export const isProp = (slot: Slot) => RANK[slot] >= 12;

/** How the editor's list orders a slot's garments: shown so, their places unchanged. */
export const GARMENT_SORTS = ['place', 'name', 'weight', 'polygons', 'textures'] as const;
export type GarmentSort = (typeof GARMENT_SORTS)[number];

/** A slot's garments in the order asked, reserved places last unless by place; ties keep their places. */
export function sortGarments(
    items: readonly Item[],
    by: GarmentSort,
    measures: { weight: (item: Item) => number; polygons: (item: Item) => number },
) {
    if (by === 'place') {
        return [...items];
    }
    const compare = {
        name: (a: Item, b: Item) => a.label.localeCompare(b.label, 'en', { numeric: true }),
        weight: (a: Item, b: Item) => measures.weight(b) - measures.weight(a),
        polygons: (a: Item, b: Item) => measures.polygons(b) - measures.polygons(a),
        textures: (a: Item, b: Item) => b.textures.length - a.textures.length,
    }[by];
    return items.toSorted((a, b) => Number(a.kind === 'dummy') - Number(b.kind === 'dummy') || compare(a, b));
}

/** What narrows the garments shown: words typed, and one of the quick filters. */
export type Filter = { query: string; only: 'all' | 'changed' | 'findings' | 'reserved' | 'noGen9' };

/** One slot of a pack and gender, with its garments in the project's order. */
export type SlotGroup = { slot: Slot; items: Item[]; use: SlotUse | null; total: number };

const folded = (text: string) =>
    text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();

/** Whether an item answers the words typed: its name, its place, its slot, the file it came as. */
export function matches(item: Item, position: string, query: string) {
    const words = folded(query).split(/\s+/).filter(Boolean);
    if (words.length === 0) {
        return true;
    }
    return words.every((word) => haystackOf(item, position).includes(word));
}

const haystacks = new WeakMap<Item, { position: string; text: string }>();

function haystackOf(item: Item, position: string) {
    const known = haystacks.get(item);
    if (known !== undefined && known.position === position) {
        return known.text;
    }
    const text = folded([item.label, position, item.slot, item.sourceFileName ?? '', ...item.tags].join(' '));
    haystacks.set(item, { position, text });
    return text;
}

/**
 * A pack's garments for one gender, slot by slot in the game's order, filtered; a slot shows when it
 * holds anything, or when the filter leaves nothing out.
 */
export function groupBySlot(
    project: Project,
    {
        packId,
        gender,
        filter,
        positions,
        uses,
        changed,
        flagged,
        noGen9,
    }: {
        packId: string;
        gender: Gender;
        filter: Filter;
        positions: Readonly<Record<string, number>>;
        uses: readonly SlotUse[];
        changed: ReadonlySet<string>;
        flagged: ReadonlySet<string>;
        /** The garments without a Gen9 model, for the filter that shows them. */
        noGen9?: ReadonlySet<string>;
    },
): SlotGroup[] {
    const keep = (item: Item) => {
        const position = String(positions[item.id] ?? '').padStart(3, '0');
        if (!matches(item, position, filter.query)) {
            return false;
        }
        switch (filter.only) {
            case 'changed':
                return changed.has(item.id);
            case 'findings':
                return flagged.has(item.id);
            case 'reserved':
                return item.kind === 'dummy';
            case 'noGen9':
                return noGen9?.has(item.id) === true;
            default:
                return true;
        }
    };
    const mine = project.items.filter((item) => item.packId === packId && item.gender === gender);
    return SLOTS.flatMap((slot) => {
        const all = mine.filter((item) => item.slot === slot);
        if (all.length === 0) {
            return [];
        }
        const items = all.filter(keep).toSorted((a, b) => (positions[a.id] ?? 0) - (positions[b.id] ?? 0));
        const use =
            uses.find(
                (candidate) =>
                    candidate.packId === packId && candidate.gender === gender && candidate.slot === slot,
            ) ?? null;
        return [{ slot, items, use, total: all.length }];
    }).filter((group) => group.items.length > 0 || (filter.query === '' && filter.only === 'all'));
}

/** How full a slot is: places held (garments, reserved and locked) against the game's limit. */
export const fullness = (use: SlotUse) => use.garments + use.dummies + use.locked;
