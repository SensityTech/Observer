import { Plus, X } from 'lucide-react';
import { useContext, useState, useSyncExternalStore } from 'react';

import { modelBytes, type PedClipChoice } from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import type { Item } from '../api/generated/clothing/Item';
import type { Slot } from '../api/generated/clothing/Slot';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { AssetsProject } from './AssetImage';
import { GarmentPicker } from './GarmentPicker';
import type { PreviewLayer } from './Preview3D';

const NONE: readonly string[] = [];
const worn = new Map<string, readonly string[]>();
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
};

/** The garments a resource's preview draws with the one shown, kept while the page stays open. */
export function useOutfit(project: string | null) {
    const ids = useSyncExternalStore(subscribe, () =>
        project === null ? NONE : (worn.get(project) ?? NONE),
    );
    const set = (next: readonly string[]) => {
        if (project !== null) {
            worn.set(project, next);
            for (const listener of listeners) {
                listener();
            }
        }
    };
    return { ids, set };
}

/**
 * The garments of the outfit drawn with `item`: of its gender, with a model, one a slot, its own
 * slot left to it.
 */
export function outfitOf(ids: readonly string[], garments: readonly Item[], item: Item): Item[] {
    const bySlot = new Map<Slot, Item>();
    for (const id of ids) {
        const other = garments.find((garment) => garment.id === id);
        if (
            other !== undefined &&
            other.id !== item.id &&
            other.kind !== 'dummy' &&
            other.asset !== null &&
            other.gender === item.gender &&
            other.slot !== item.slot
        ) {
            bySlot.set(other.slot, other);
        }
    }
    return [...bySlot.values()];
}

/** Each garment of an outfit as a layer of the preview, on the ped with its clip when the garment is. */
export function outfitLayers(
    project: string | null,
    outfit: readonly Item[],
    ped: Gender | null,
    clip: PedClipChoice | null,
): PreviewLayer[] {
    if (project === null) {
        return [];
    }
    const clipKey = clip === null ? '' : `${clip.file}#${clip.name}`;
    return outfit.flatMap((garment) => {
        const asset = garment.asset;
        if (asset === null) {
            return [];
        }
        return [
            {
                key: `outfit-${garment.id}-${asset}-${ped ?? ''}-${clipKey}`,
                load: () => modelBytes(project, asset, ped, clip),
                texture: garment.textures.find((texture) => texture.asset !== null)?.asset ?? null,
            },
        ];
    });
}

/**
 * The garments worn with the one shown, each taken off in a click, and a garment of another slot
 * added from a search: only the preview changes, the resource does not.
 */
export function OutfitRow({
    item,
    garments,
    positions,
}: {
    item: Item;
    garments: readonly Item[];
    positions: Readonly<Record<string, number>>;
}) {
    const { t } = useI18n();
    const words = t.clothing.outfit;
    const project = useContext(AssetsProject);
    const { ids, set } = useOutfit(project);
    const [picking, setPicking] = useState(false);
    const outfit = outfitOf(ids, garments, item);
    const name = (garment: Item) =>
        `${t.clothing.slots[garment.slot]} ${t.clothing.position(positions[garment.id] ?? 0)}`;
    return (
        <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-small text-ink-3">{words.title}</span>
            {outfit.map((garment) => (
                <span
                    key={garment.id}
                    title={garment.label}
                    className="inline-flex h-7 max-w-full items-center gap-1 rounded-sm border border-line bg-surface-2 pl-2 text-meta text-ink-2"
                >
                    <span className="truncate">{name(garment)}</span>
                    <Button
                        size="icon-sm"
                        tone="ghost"
                        icon={X}
                        aria-label={words.remove(name(garment))}
                        title={words.remove(name(garment))}
                        onClick={() => set(ids.filter((id) => id !== garment.id))}
                        className="size-6.5"
                    />
                </span>
            ))}
            <Button size="sm" tone="ghost" icon={Plus} onClick={() => setPicking(true)}>
                {words.add}
            </Button>
            {outfit.length > 0 && (
                <Button size="sm" tone="ghost" onClick={() => set([])}>
                    {words.clear}
                </Button>
            )}
            {picking && (
                <GarmentPicker
                    title={words.pickTitle}
                    about={words.pickAbout}
                    garments={garments.filter(
                        (other) =>
                            other.kind !== 'dummy' &&
                            other.asset !== null &&
                            other.gender === item.gender &&
                            other.slot !== item.slot,
                    )}
                    positions={positions}
                    onPick={(id) => {
                        const slot = garments.find((garment) => garment.id === id)?.slot;
                        set([
                            ...ids.filter(
                                (other) => garments.find((garment) => garment.id === other)?.slot !== slot,
                            ),
                            id,
                        ]);
                        setPicking(false);
                    }}
                    onClose={() => setPicking(false)}
                />
            )}
        </div>
    );
}
