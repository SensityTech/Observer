import { Layers, Lock, Shirt, TriangleAlert } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { Selection } from './selection';
import { useCardGrid } from './useCardGrid';

/** A garment, or a reserved place, as a grid card shows it. */
export type GridGarment = {
    id: string;
    position: number;
    label: string;
    /** Its picture from the build; none until one is made. */
    thumb: string | null;
    reserved: boolean;
    textures: number;
    mark: 'new' | 'changed' | null;
    finding: 'error' | 'warning' | null;
};

/**
 * The garments of one slot as cards, the keyboard moving across them as in a file manager: the
 * arrows, Home and End move, Shift with them selects a range, Space adds or takes out, Ctrl A
 * selects the slot, Enter opens.
 */
export function GarmentGrid({
    label,
    garments,
    selection,
    onSelect,
    onOpen,
}: {
    /** The slot's name, said to assistive technology. */
    label: string;
    garments: readonly GridGarment[];
    selection: Selection;
    onSelect: (selection: Selection) => void;
    onOpen: (id: string) => void;
}) {
    const { t } = useI18n();
    const { grid, card } = useCardGrid<HTMLUListElement>({
        order: garments.map((garment) => garment.id),
        selection,
        onSelect,
        onOpen,
    });

    return (
        <ul
            ref={grid}
            aria-label={t.clothing.grid(label)}
            className="grid grid-cols-[repeat(auto-fill,minmax(7.5rem,1fr))] gap-x-2.5 gap-y-3.5 max-md:grid-cols-3 max-md:gap-x-2"
        >
            {garments.map((garment) => {
                const selected = selection.ids.has(garment.id);
                const said = [
                    t.clothing.position(garment.position),
                    garment.reserved ? t.clothing.reserved : garment.label,
                    garment.reserved ? null : t.clothing.textures(garment.textures),
                    garment.mark === null ? null : t.clothing.marks[garment.mark],
                    garment.finding === null ? null : t.clothing.findings[garment.finding],
                ]
                    .filter((part) => part !== null)
                    .join(', ');
                return (
                    <li key={garment.id} className="flex min-w-0">
                        <button
                            type="button"
                            {...card(garment.id)}
                            aria-pressed={selected}
                            aria-label={said}
                            className={cn(
                                '-m-1 flex min-w-0 flex-1 cursor-default flex-col gap-1.5 rounded-[13px] p-1 text-left outline-offset-0 select-none',
                                selected && 'bg-accent-soft',
                            )}
                        >
                            <Thumb garment={garment} selected={selected} />
                            <span className="flex min-w-0 items-baseline gap-1.5 px-0.5" aria-hidden="true">
                                <span
                                    className={cn(
                                        'flex-none font-mono text-caption text-ink-3',
                                        selected && 'text-accent-ink',
                                    )}
                                >
                                    {t.clothing.position(garment.position)}
                                </span>
                                <span
                                    className={cn(
                                        'min-w-0 truncate text-small',
                                        garment.reserved ? 'text-ink-3' : 'text-ink',
                                        selected && 'text-accent-ink',
                                    )}
                                >
                                    {garment.reserved ? t.clothing.reserved : garment.label}
                                </span>
                            </span>
                        </button>
                    </li>
                );
            })}
        </ul>
    );
}

function Thumb({ garment, selected }: { garment: GridGarment; selected: boolean }) {
    const { t } = useI18n();
    const [broken, setBroken] = useState(false);
    const frame = cn(
        'relative aspect-square overflow-hidden rounded-box border border-line',
        selected && 'border-transparent shadow-[0_0_0_2px_var(--accent)]',
    );
    if (garment.reserved) {
        return (
            <div
                aria-hidden="true"
                className={cn(
                    frame,
                    'grid place-items-center bg-bg-subtle bg-[repeating-linear-gradient(135deg,transparent_0_7px,var(--hover)_7px_8px)] text-caption text-ink-3',
                )}
            >
                <span className="flex flex-col items-center gap-1">
                    <Lock size={14} />
                    {t.clothing.reserved}
                </span>
            </div>
        );
    }
    return (
        <div aria-hidden="true" className={cn(frame, 'bg-surface-2')}>
            {garment.thumb === null || broken ? (
                <span
                    className="absolute inset-0 grid place-items-center text-ink-3"
                    title={t.clothing.noPreview}
                >
                    <Shirt size={28} strokeWidth={1.5} />
                </span>
            ) : (
                <img
                    src={garment.thumb}
                    alt=""
                    loading="lazy"
                    draggable={false}
                    onError={() => setBroken(true)}
                    className="absolute inset-[6%] size-[88%] object-contain"
                />
            )}
            <span className="absolute top-1.5 left-1.5 flex">
                <Pip>
                    <Layers size={11} />
                    {garment.textures}
                </Pip>
            </span>
            {(garment.mark !== null || garment.finding !== null) && (
                <span className="absolute top-1.5 right-1.5 flex gap-1">
                    {garment.mark !== null && <Pip tone="accent">{t.clothing.marks[garment.mark]}</Pip>}
                    {garment.finding !== null && (
                        <Pip tone={garment.finding === 'error' ? 'danger' : 'warning'}>
                            <TriangleAlert size={11} />
                        </Pip>
                    )}
                </span>
            )}
        </div>
    );
}

function Pip({ tone, children }: { tone?: 'accent' | 'warning' | 'danger'; children: ReactNode }) {
    return (
        <span
            className={cn(
                'inline-flex h-4.5 items-center gap-0.75 rounded-[6px] border border-line bg-[color-mix(in_srgb,var(--surface)_82%,transparent)] px-1.25 font-mono text-micro leading-none font-medium text-ink-2 backdrop-blur-sm',
                tone === 'accent' && 'text-accent-ink',
                tone === 'warning' && 'text-warning',
                tone === 'danger' && 'text-danger-ink',
            )}
        >
            {children}
        </span>
    );
}
