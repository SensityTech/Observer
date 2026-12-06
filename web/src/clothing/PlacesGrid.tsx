import { Lock } from 'lucide-react';

import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { Selection } from './selection';
import { useCardGrid } from './useCardGrid';

export type PlaceKind = 'garment' | 'reserved' | 'free' | 'locked';

/** One of a slot's places: a garment, a place held for later, an empty one, or one the game keeps. */
export type Place = {
    position: number;
    kind: PlaceKind;
    /** The garment's name. */
    label: string | null;
    thumb: string | null;
};

/** The id a place goes by in a selection. */
export const placeId = (position: number) => String(position);

/**
 * A slot's places, sixteen a row (eight on a phone), as a map of its numbers: which hold a garment,
 * which are reserved, which are free. The keyboard moves and selects as in the garment grid.
 */
export function PlacesGrid({
    label,
    places,
    selection,
    onSelect,
    onOpen,
}: {
    label: string;
    places: readonly Place[];
    selection: Selection;
    onSelect: (selection: Selection) => void;
    /** A garment's place opened, by its position. */
    onOpen: (position: number) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.places;
    const { grid, card } = useCardGrid<HTMLUListElement>({
        order: places.map((place) => placeId(place.position)),
        selection,
        onSelect,
        onOpen: (id) => {
            const place = places.find((candidate) => placeId(candidate.position) === id);
            if (place?.kind === 'garment') {
                onOpen(place.position);
            }
        },
    });

    return (
        <ul ref={grid} aria-label={words.label(label)} className="grid grid-cols-16 gap-1 max-md:grid-cols-8">
            {places.map((place) => {
                const id = placeId(place.position);
                const picked = selection.ids.has(id);
                const number = t.clothing.position(place.position);
                const what =
                    place.kind === 'garment' && place.label !== null ? place.label : words.kinds[place.kind];
                return (
                    <li key={id} className="flex min-w-0">
                        <button
                            type="button"
                            {...card(id)}
                            aria-pressed={picked}
                            aria-label={words.place(number, what)}
                            title={words.place(number, what)}
                            className={cn(
                                'relative aspect-square flex-1 cursor-default overflow-hidden rounded-[7px] border border-line bg-surface-2 outline-offset-1',
                                place.kind === 'reserved' &&
                                    'bg-bg-subtle bg-[repeating-linear-gradient(135deg,transparent_0_5px,var(--hover)_5px_6px)]',
                                place.kind === 'free' && 'border-dashed border-line-strong bg-transparent',
                                place.kind === 'locked' && 'bg-surface-3',
                                picked && 'border-2 border-solid border-accent bg-accent-soft',
                            )}
                        >
                            {place.kind === 'garment' && place.thumb !== null && (
                                <img
                                    src={place.thumb}
                                    alt=""
                                    loading="lazy"
                                    draggable={false}
                                    className="absolute inset-[10%] size-[80%] object-contain"
                                />
                            )}
                            {(place.kind === 'reserved' || place.kind === 'locked') && (
                                <span
                                    className="absolute inset-0 grid place-items-center text-ink-3"
                                    aria-hidden="true"
                                >
                                    <Lock size={12} />
                                </span>
                            )}
                            <span
                                aria-hidden="true"
                                className={cn(
                                    'absolute bottom-0.5 left-0.75 rounded-[3px] bg-[color-mix(in_srgb,var(--surface)_70%,transparent)] px-0.5 py-px font-mono text-[9px] leading-none text-ink-3',
                                    picked && 'text-accent-ink',
                                )}
                            >
                                {number}
                            </span>
                        </button>
                    </li>
                );
            })}
        </ul>
    );
}
