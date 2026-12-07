import { useVirtualizer } from '@tanstack/react-virtual';
import { ChevronDown, ChevronRight, Lock, Shirt } from 'lucide-react';
import { useEffect, useRef, type RefObject } from 'react';

import type { MenuPoint } from '../components/Menu';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage } from './AssetImage';
import type { GridGarment } from './GarmentGrid';
import type { Selection } from './selection';
import { useCardGrid } from './useCardGrid';
import { DRAWN_FROM, useListOffset } from './virtual';

const ROW = 34;
const HEADING = 28;

/** A garment as the editor's list shows it: the grid's card, with its weight and skin. */
export type RowGarment = GridGarment & {
    /** Model and textures, as the game streams them; none until measured. */
    weight: string | null;
    skin: 'u' | 'r' | null;
};

/** A slot's garments under its heading, `TOPS (JBIB) — 118/128`. */
export type RowGroup = {
    key: string;
    name: string;
    code: string;
    count: number;
    cap: number;
    folded: boolean;
    garments: readonly RowGarment[];
};

/**
 * The editor's list, as Vestium lays it out: each slot under a heading that folds, a garment a row
 * with its place, picture, name, weight and badges. One keyboard path runs through every row shown.
 * Given what scrolls it, a slot of many garments draws only the rows in view.
 */
export function GarmentRows({
    groups,
    selection,
    onSelect,
    onOpen,
    onFold,
    onMenu,
    scroller = null,
}: {
    groups: readonly RowGroup[];
    selection: Selection;
    onSelect: (selection: Selection) => void;
    onOpen: (id: string) => void;
    onFold: (key: string, folded: boolean) => void;
    onMenu?: (ids: string[], at: MenuPoint) => void;
    /** What scrolls the list; without it every row is drawn. */
    scroller?: RefObject<HTMLElement | null> | null;
}) {
    const { t } = useI18n();
    const words = t.clothing.rows;
    const open = groups.filter((group) => !group.folded);
    const shown = open.flatMap((group) => group.garments.map((garment) => garment.id));
    const reveals = useRef(new Map<string, (index: number) => void>());
    const { grid, card } = useCardGrid<HTMLDivElement>({
        order: shown,
        selection,
        onSelect,
        onOpen,
        onMenu,
        reveal: (index) => {
            let left = index;
            for (const group of open) {
                if (left < group.garments.length) {
                    reveals.current.get(group.key)?.(left);
                    return;
                }
                left -= group.garments.length;
            }
        },
    });

    return (
        <div ref={grid} className="flex flex-col">
            {groups.map((group) => {
                const left = group.cap - group.count;
                return (
                    <section key={group.key} aria-label={group.name}>
                        <h3 className="sticky top-0 z-(--z-dock)">
                            <button
                                type="button"
                                aria-expanded={!group.folded}
                                onClick={() => onFold(group.key, !group.folded)}
                                className="flex h-7 w-full items-center gap-1.5 border-b border-line bg-surface-2 px-2.5 text-left text-eyebrow font-semibold tracking-[0.03em] text-ink-3 uppercase hover:text-ink dark:bg-surface"
                            >
                                {group.folded ? (
                                    <ChevronRight size={12} aria-hidden="true" />
                                ) : (
                                    <ChevronDown size={12} aria-hidden="true" />
                                )}
                                {words.heading(group.name, group.code, group.count, group.cap)}
                                {left <= 10 && (
                                    <span
                                        className={cn(
                                            'ml-auto font-medium tracking-normal normal-case',
                                            left <= 3 ? 'text-danger-ink' : 'text-warning',
                                        )}
                                    >
                                        {words.left(left)}
                                    </span>
                                )}
                            </button>
                        </h3>
                        {!group.folded && (
                            <RowList
                                group={group}
                                label={t.clothing.grid(group.name)}
                                scroller={scroller}
                                selection={selection}
                                card={card}
                                onReveal={(reveal) => reveals.current.set(group.key, reveal)}
                            />
                        )}
                    </section>
                );
            })}
        </div>
    );
}

function RowList({
    group,
    label,
    scroller,
    selection,
    card,
    onReveal,
}: {
    group: RowGroup;
    label: string;
    scroller: RefObject<HTMLElement | null> | null;
    selection: Selection;
    card: ReturnType<typeof useCardGrid>['card'];
    onReveal: (reveal: (index: number) => void) => unknown;
}) {
    const list = useRef<HTMLUListElement>(null);
    const many = scroller !== null && group.garments.length > DRAWN_FROM;
    const offset = useListOffset(list, scroller, many);
    // The virtualizer draws again on its own as the list scrolls; nothing here is memoised around it.
    // oxlint-disable-next-line react/incompatible-library
    const virtualizer = useVirtualizer({
        count: group.garments.length,
        getScrollElement: () => scroller?.current ?? null,
        estimateSize: () => ROW,
        overscan: 12,
        scrollMargin: offset,
        scrollPaddingStart: HEADING,
        enabled: many,
    });
    const inView = virtualizer.getVirtualItems();
    const first = many ? (inView[0]?.index ?? 0) : 0;
    const last = many ? (inView.at(-1)?.index ?? -1) : group.garments.length - 1;
    const garments = group.garments.slice(first, last + 1);
    useEffect(() => {
        onReveal((index) => virtualizer.scrollToIndex(index));
    });
    return (
        <ul
            ref={list}
            aria-label={label}
            style={
                many
                    ? {
                          paddingTop: first * ROW,
                          paddingBottom: Math.max(0, group.garments.length - 1 - last) * ROW,
                      }
                    : undefined
            }
        >
            {garments.map((garment, index) => (
                <li
                    key={garment.id}
                    aria-setsize={many ? group.garments.length : undefined}
                    aria-posinset={many ? first + index + 1 : undefined}
                >
                    <Row garment={garment} selected={selection.ids.has(garment.id)} card={card(garment.id)} />
                </li>
            ))}
        </ul>
    );
}

function Row({
    garment,
    selected,
    card,
}: {
    garment: RowGarment;
    selected: boolean;
    card: ReturnType<ReturnType<typeof useCardGrid>['card']>;
}) {
    const { t } = useI18n();
    const words = t.clothing.rows;
    const name = garment.reserved ? t.clothing.reserved : garment.label;
    return (
        <button
            type="button"
            {...card}
            aria-pressed={selected}
            aria-label={[
                t.clothing.position(garment.position),
                name,
                garment.reserved ? null : t.clothing.textures(garment.textures),
                garment.mark === null ? null : t.clothing.marks[garment.mark],
                garment.finding === null ? null : t.clothing.findings[garment.finding],
            ]
                .filter((part) => part !== null)
                .join(', ')}
            className={cn(
                'flex h-8.5 w-full cursor-default items-center gap-2 border-b border-[color-mix(in_srgb,var(--line)_50%,transparent)] px-2.5 text-left text-small outline-offset-[-2px] hover:bg-hover',
                selected &&
                    'bg-[linear-gradient(90deg,color-mix(in_srgb,var(--accent)_20%,transparent),color-mix(in_srgb,var(--accent)_6%,transparent)_70%,transparent)] hover:bg-[linear-gradient(90deg,color-mix(in_srgb,var(--accent)_24%,transparent),color-mix(in_srgb,var(--accent)_8%,transparent)_70%,transparent)]',
            )}
        >
            <span
                className={cn(
                    'w-11.5 flex-none font-mono text-caption text-ink-3',
                    selected && 'text-accent-ink',
                )}
            >
                {words.place(t.clothing.position(garment.position))}
            </span>
            <span
                aria-hidden="true"
                className="relative grid size-6.5 flex-none place-items-center overflow-hidden rounded-[6px] border border-line bg-surface-2 text-ink-3"
            >
                {garment.reserved ? (
                    <Lock size={12} />
                ) : garment.thumb === null ? (
                    <Shirt size={14} strokeWidth={1.5} />
                ) : (
                    <AssetImage digest={garment.thumb} size={64} className="size-full object-contain" />
                )}
            </span>
            <span
                className={cn('min-w-0 flex-1 truncate', garment.reserved ? 'text-ink-3 italic' : 'text-ink')}
            >
                {name}
            </span>
            {garment.weight !== null && (
                <span className="flex-none font-mono text-micro text-ink-3 max-xl:hidden">
                    {garment.weight}
                </span>
            )}
            <span className="flex flex-none gap-1">
                {garment.reserved ? (
                    <Badge tone="warning">{words.reservedBadge}</Badge>
                ) : (
                    <>
                        {garment.mark !== null && (
                            <Badge tone="accent">{t.clothing.marks[garment.mark]}</Badge>
                        )}
                        {garment.skin !== null && <Badge mono>{garment.skin}</Badge>}
                        <Badge>{words.textures(garment.textures)}</Badge>
                        {garment.finding !== null && (
                            <Badge tone={garment.finding === 'error' ? 'danger' : 'warningLine'}>
                                {words.findingBadges[garment.finding]}
                            </Badge>
                        )}
                    </>
                )}
            </span>
        </button>
    );
}

function Badge({
    tone,
    mono = false,
    children,
}: {
    tone?: 'accent' | 'warning' | 'warningLine' | 'danger';
    mono?: boolean;
    children: string;
}) {
    return (
        <span
            className={cn(
                'inline-flex h-4.25 items-center rounded-sm border border-line bg-surface-2 px-1.5 text-micro leading-none whitespace-nowrap text-ink-2',
                mono && 'font-mono',
                tone === 'accent' && 'border-transparent bg-accent-soft text-accent-ink',
                tone === 'warning' && 'border-transparent bg-warning-soft text-warning',
                tone === 'warningLine' &&
                    'border-[color-mix(in_srgb,var(--warning)_55%,transparent)] bg-transparent text-warning',
                tone === 'danger' &&
                    'border-[color-mix(in_srgb,var(--danger)_55%,transparent)] bg-transparent text-danger-ink',
            )}
        >
            {children}
        </span>
    );
}
