import type { Item } from '../api/generated/clothing/Item';
import type { VersionView } from '../api/generated/clothing/VersionView';

/** What a comparison reads of a garment, each a field a person would name. */
export const COMPARED = [
    'label',
    'slot',
    'gender',
    'place',
    'pack',
    'model',
    'textures',
    'skin',
    'sound',
    'flags',
    'shops',
    'tags',
    'creator',
    'gen9',
] as const;
export type ComparedField = (typeof COMPARED)[number];

export type FieldChange = { field: ComparedField; before: string; after: string };
export type GarmentChange = {
    id: string;
    label: string;
    kind: 'added' | 'removed' | 'changed';
    changes: FieldChange[];
};

const placeOf = (version: VersionView) => {
    const places = new Map<string, number | null>();
    version.project.items.forEach((item, index) => places.set(item.id, version.positions[index] ?? null));
    return places;
};

/** A garment's fields as text, so that two versions compare by what a person reads. */
function read(
    item: Item,
    version: VersionView,
    places: Map<string, number | null>,
): Record<ComparedField, string> {
    const place = places.get(item.id);
    return {
        label: item.label,
        slot: item.slot,
        gender: item.gender,
        place: place === null || place === undefined ? '—' : String(place).padStart(3, '0'),
        pack: version.project.packs.find((pack) => pack.id === item.packId)?.name ?? '—',
        model: item.asset === null ? '—' : item.asset.slice(0, 12),
        textures: item.textures
            .map((texture) => (texture.asset === null ? '·' : texture.asset.slice(0, 6)))
            .join(' '),
        skin: item.skin ?? '—',
        sound: item.audioPreset ?? '—',
        flags: String(item.behaviourFlags),
        shops: item.shopHidden ? 'hidden' : 'offered',
        tags: item.tags.join(', '),
        creator: [item.creator, item.creatorUrl].filter(Boolean).join(' · '),
        gen9: item.enhanced?.asset == null ? '—' : item.enhanced.asset.slice(0, 12),
    };
}

/**
 * What changed from one version of a resource to another, garment by garment: the ones added, the
 * ones taken out, and for the others each field that moved, in the newer version's order.
 */
export function compareVersions(from: VersionView, to: VersionView): GarmentChange[] {
    const before = new Map(from.project.items.map((item) => [item.id, item]));
    const after = new Map(to.project.items.map((item) => [item.id, item]));
    const fromPlaces = placeOf(from);
    const toPlaces = placeOf(to);
    const out: GarmentChange[] = [];
    for (const item of to.project.items) {
        const was = before.get(item.id);
        if (was === undefined) {
            out.push({ id: item.id, label: item.label, kind: 'added', changes: [] });
            continue;
        }
        const old = read(was, from, fromPlaces);
        const now = read(item, to, toPlaces);
        const changes = COMPARED.filter((field) => old[field] !== now[field]).map((field) => ({
            field,
            before: old[field],
            after: now[field],
        }));
        if (changes.length > 0) {
            out.push({ id: item.id, label: item.label, kind: 'changed', changes });
        }
    }
    for (const item of from.project.items) {
        if (!after.has(item.id)) {
            out.push({ id: item.id, label: item.label, kind: 'removed', changes: [] });
        }
    }
    return out;
}
