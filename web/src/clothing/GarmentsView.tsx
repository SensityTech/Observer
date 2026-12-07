import { ChevronDown, Lock, Search } from 'lucide-react';
import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';

import type { AudioPreset } from '../api/generated/clothing/AudioPreset';
import type { DrawableFacts } from '../api/generated/clothing/DrawableFacts';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Gender } from '../api/generated/clothing/Gender';
import type { Item } from '../api/generated/clothing/Item';
import type { Project } from '../api/generated/clothing/Project';
import type { SlotUse } from '../api/generated/clothing/SlotUse';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { useContextMenu } from '../components/Menu';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { garmentActions } from './actions';
import { GarmentGrid, type GridGarment } from './GarmentGrid';
import { GarmentPanel, type FlagChoice } from './GarmentPanel';
import { Gauges, type Gauge } from './Gauges';
import { useShortcuts } from './keys';
import { fullness, groupBySlot, type Filter, type SlotGroup } from './model';
import { PlacesGrid, placeId, type Place } from './PlacesGrid';
import type { GarmentFilters } from './search';
import { keepListed, NOTHING, select, type Selection } from './selection';
import { SetAsideZone } from './SetAsideZone';
import type { ListedTexture } from './TextureList';

/** What the page knows of a garment beyond the project: its picture, textures and measures. */
export type GarmentLook = {
    thumb: string | null;
    textures: ListedTexture[];
    facts: string[];
    /** The model's drawables as the build read them; none until read. */
    details: DrawableFacts[] | null;
};

const SHOWN = 12;
const NO_FILTERS: GarmentFilters = {};

/**
 * A resource's garments: its packs and genders, the budgets, the search and the quick filters, then
 * each slot as cards or as the map of its places, and the garment opened beside them.
 */
export function GarmentsView({
    project,
    positions,
    uses,
    gauges,
    changed,
    findings,
    look,
    flags,
    sounds,
    readOnly,
    onEdit,
    focus = null,
    filters = NO_FILTERS,
    noGen9 = null,
    onFilters,
}: {
    project: Project;
    positions: Readonly<Record<string, number>>;
    uses: readonly SlotUse[];
    gauges: readonly Gauge[];
    changed: ReadonlySet<string>;
    /** Each garment's worst finding. */
    findings: ReadonlyMap<string, 'error' | 'warning'>;
    look: (item: Item) => GarmentLook;
    flags: readonly FlagChoice[];
    sounds: readonly AudioPreset[];
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
    /** A garment to open first, as a finding links to it. */
    focus?: string | null;
    /** The garments without a Gen9 model, while the resource shows its Gen9 coverage. */
    noGen9?: ReadonlySet<string> | null;
    /** The narrowing the address holds, read once. */
    filters?: GarmentFilters;
    /** Told each change of the narrowing, to keep it in the address. */
    onFilters?: (filters: GarmentFilters) => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.garments;
    const search = useRef<HTMLInputElement>(null);
    const focused = focus === null ? undefined : project.items.find((item) => item.id === focus);
    const firstPack = project.packs[0]?.id ?? '';
    const [packId, setPackId] = useState(
        focused?.packId ?? project.packs.find((pack) => pack.id === filters.pack)?.id ?? firstPack,
    );
    const [gender, setGender] = useState<Gender>(focused?.gender ?? filters.gender ?? 'male');
    const [filter, setFilter] = useState<Filter>({ query: filters.q ?? '', only: filters.only ?? 'all' });
    const [view, setView] = useState<'grid' | 'places'>(filters.view ?? 'grid');
    const told = useRef('');
    useEffect(() => {
        const next: GarmentFilters = {
            pack: packId === firstPack ? undefined : packId,
            gender: gender === 'female' ? 'female' : undefined,
            q: filter.query === '' ? undefined : filter.query,
            only: filter.only === 'all' ? undefined : filter.only,
            view: view === 'places' ? 'places' : undefined,
        };
        const key = JSON.stringify(next);
        if (told.current !== '' && told.current !== key) {
            onFilters?.(next);
        }
        told.current = key;
    }, [packId, gender, filter, view, firstPack, onFilters]);
    const [selection, setSelection] = useState<Selection>(NOTHING);
    const [open, setOpen] = useState<string | null>(focused?.id ?? null);
    const [unfolded, setUnfolded] = useState<ReadonlySet<string>>(new Set());
    const context = useContextMenu();
    const [places, setPlaces] = useState<{ slot: SlotGroup['slot'] | null; selection: Selection }>({
        slot: null,
        selection: NOTHING,
    });

    const pack = project.packs.find((candidate) => candidate.id === packId) ?? project.packs[0];
    const flagged = useMemo(() => new Set(findings.keys()), [findings]);
    const shownFilter = useDeferredValue(filter);
    const groups = useMemo(
        () =>
            groupBySlot(project, {
                packId,
                gender,
                filter: shownFilter,
                positions,
                uses,
                changed,
                flagged,
                noGen9: noGen9 ?? undefined,
            }),
        [project, packId, gender, shownFilter, positions, uses, changed, flagged, noGen9],
    );
    const order = groups.flatMap((group) => group.items.map((item) => item.id));
    const opened = open === null ? null : (project.items.find((item) => item.id === open) ?? null);
    const counts = (pick: (item: Item) => boolean) =>
        format.number(project.items.filter((item) => item.packId === packId && pick(item)).length);

    const showOpen = (id: string) => {
        setOpen(id);
        setSelection((was) => (was.ids.has(id) ? { ...was, active: id } : select(was, order, id, 'only')));
    };
    const step = (delta: -1 | 1) => {
        const at = open === null ? -1 : order.indexOf(open);
        const next = order[Math.min(order.length - 1, Math.max(0, at + delta))];
        if (next !== undefined) {
            showOpen(next);
        }
    };
    const selected = () => [...keepListed(selection, order).ids];

    useShortcuts({
        'mod+f': () => search.current?.focus(),
        j: () => step(1),
        k: () => step(-1),
        escape: () => setOpen(null),
        enter: () => selection.active !== null && showOpen(selection.active),
        delete: () =>
            !readOnly && selected().length > 0 && onEdit([{ kind: 'removeItems', ids: selected() }]),
        r: () =>
            !readOnly && selected().length > 0 && onEdit([{ kind: 'replaceWithDummies', ids: selected() }]),
    });

    const card = (item: Item): GridGarment => ({
        id: item.id,
        position: positions[item.id] ?? 0,
        label: item.label,
        thumb: look(item).thumb,
        reserved: item.kind === 'dummy',
        textures: item.textures.length,
        mark: changed.has(item.id) ? 'changed' : null,
        finding: findings.get(item.id) ?? null,
    });

    const slots = groups.map((group) =>
        view === 'places' && pack !== undefined ? (
            <PlacesSection
                key={group.slot}
                group={group}
                gender={gender}
                locks={pack.gen9Locks}
                positions={positions}
                look={look}
                selection={places.slot === group.slot ? places.selection : NOTHING}
                onSelect={(picked) => setPlaces({ slot: group.slot, selection: picked })}
                onOpen={(position) => {
                    const item = group.items.find((candidate) => positions[candidate.id] === position);
                    if (item !== undefined) {
                        showOpen(item.id);
                    }
                }}
                onReserve={(count) =>
                    onEdit([{ kind: 'addDummies', packId, gender, slot: group.slot, count }])
                }
                readOnly={readOnly}
            />
        ) : (
            <section key={group.slot} aria-label={t.clothing.slots[group.slot]} className="card">
                <SlotHead
                    group={group}
                    readOnly={readOnly}
                    onReserve={() =>
                        onEdit([{ kind: 'addDummies', packId, gender, slot: group.slot, count: 1 }])
                    }
                />
                <div className="px-4 pt-1 pb-4 max-md:px-3.5">
                    <GarmentGrid
                        label={t.clothing.slots[group.slot]}
                        garments={(unfolded.has(group.slot) ||
                        shownFilter.query !== '' ||
                        shownFilter.only !== 'all'
                            ? group.items
                            : group.items.slice(0, SHOWN)
                        ).map(card)}
                        selection={selection}
                        onSelect={setSelection}
                        onOpen={showOpen}
                        onMenu={
                            readOnly
                                ? undefined
                                : (ids, at) => context.open(at, garmentActions(t, project, ids, onEdit))
                        }
                    />
                </div>
                {group.items.length > SHOWN &&
                    !unfolded.has(group.slot) &&
                    shownFilter.query === '' &&
                    shownFilter.only === 'all' && (
                        <div className="flex justify-center px-4 pb-3.5">
                            <Button
                                size="sm"
                                tone="ghost"
                                onClick={() => setUnfolded((was) => new Set([...was, group.slot]))}
                            >
                                {words.showAll(group.items.length)}
                                <ChevronDown size={14} aria-hidden="true" />
                            </Button>
                        </div>
                    )}
            </section>
        ),
    );

    return (
        <div className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2">
                    <Segmented
                        label={words.packs}
                        choices={project.packs.map((candidate) => candidate.id)}
                        value={packId}
                        words={Object.fromEntries(
                            project.packs.map((candidate) => [candidate.id, candidate.name]),
                        )}
                        counts={Object.fromEntries(
                            project.packs.map((candidate) => [
                                candidate.id,
                                format.number(
                                    project.items.filter((item) => item.packId === candidate.id).length,
                                ),
                            ]),
                        )}
                        onChange={(id) => {
                            setPackId(id);
                            setOpen(null);
                            setSelection(NOTHING);
                        }}
                    />
                    {pack !== undefined && pack.mode === 'replace' && (
                        <span className="text-meta text-ink-3">
                            {words.replaces(pack.replaceTarget ?? '')}
                        </span>
                    )}
                </div>
                <Segmented
                    label={words.gender}
                    choices={['male', 'female'] as const}
                    value={gender}
                    words={t.clothing.genders}
                    counts={{
                        male: counts((item) => item.gender === 'male'),
                        female: counts((item) => item.gender === 'female'),
                    }}
                    onChange={(next) => {
                        setGender(next);
                        setOpen(null);
                        setSelection(NOTHING);
                    }}
                />
            </div>

            <SetAsideZone project={project} readOnly={readOnly} onEdit={onEdit} />

            {gauges.length > 0 && <Gauges gauges={gauges} />}

            <div className="flex flex-wrap items-center gap-2">
                <label className="relative min-w-0 flex-[1_1_190px] max-w-70 max-md:max-w-none max-md:flex-[1_1_100%]">
                    <Search
                        size={15}
                        className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-3"
                        aria-hidden="true"
                    />
                    <input
                        ref={search}
                        type="search"
                        value={filter.query}
                        placeholder={words.search}
                        aria-label={words.search}
                        aria-keyshortcuts="Control+F"
                        onChange={(event) => setFilter({ ...filter, query: event.currentTarget.value })}
                        onKeyDown={(event) => {
                            if (event.key === 'Escape') {
                                setFilter({ ...filter, query: '' });
                                event.currentTarget.blur();
                            }
                        }}
                        className={cn(inputClass, 'h-8 pl-8 text-ui')}
                    />
                </label>
                <Segmented
                    label={words.only}
                    choices={
                        noGen9 === null
                            ? (['all', 'changed', 'findings', 'reserved'] as const)
                            : (['all', 'changed', 'findings', 'reserved', 'noGen9'] as const)
                    }
                    value={filter.only}
                    words={words.filters}
                    onChange={(only) => setFilter({ ...filter, only })}
                />
                <span className="flex-1 max-md:hidden" />
                <Segmented
                    label={words.view}
                    choices={['grid', 'places'] as const}
                    value={view}
                    words={words.views}
                    onChange={setView}
                />
            </div>

            {groups.length === 0 ? (
                <p className="card px-5 py-10 text-center text-body text-ink-2">
                    {shownFilter.query === '' ? words.empty : words.noMatch(shownFilter.query)}
                </p>
            ) : opened === null ? (
                slots
            ) : (
                <div className="grid grid-cols-[minmax(0,1fr)_400px] items-start gap-4 max-xl:grid-cols-1">
                    <div className="flex min-w-0 flex-col gap-4 max-xl:hidden">{slots}</div>
                    <div className="sticky top-4 max-xl:static">
                        <GarmentPanel
                            key={opened.id}
                            item={opened}
                            position={positions[opened.id] ?? 0}
                            picture={look(opened).thumb}
                            facts={look(opened).facts}
                            details={look(opened).details}
                            textures={look(opened).textures}
                            flags={flags}
                            sounds={sounds}
                            packs={project.packs}
                            garments={project.items}
                            target={project.target}
                            positions={positions}
                            frozen={project.options.frozen}
                            readOnly={readOnly}
                            onEdit={onEdit}
                            onStep={step}
                            onClose={() => setOpen(null)}
                        />
                    </div>
                </div>
            )}
            {context.menu}
        </div>
    );
}

function SlotHead({
    group,
    readOnly,
    onReserve,
}: {
    group: SlotGroup;
    readOnly: boolean;
    onReserve: () => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.garments;
    const used = group.use === null ? group.total : fullness(group.use);
    const cap = group.use?.cap ?? 128;
    const left = cap - used;
    return (
        <div className="flex flex-wrap items-center gap-x-3.5 gap-y-2 px-4 py-3 max-md:px-3.5">
            <h3 className="flex items-baseline gap-2.5">
                <span className="text-card">{t.clothing.slots[group.slot]}</span>
                <span className="font-mono text-meta text-ink-3">{group.slot}</span>
            </h3>
            <span className="flex items-center gap-2 text-small text-ink-2">
                <span className="font-mono">
                    {format.number(used)}/{format.number(cap)}
                </span>
                <span
                    aria-hidden="true"
                    className="h-1.5 w-24 overflow-hidden rounded-pill bg-surface-3 max-md:hidden"
                >
                    <span
                        className={cn(
                            'block h-full rounded-pill bg-chart-muted',
                            left <= 10 && 'bg-warning-fill',
                            left < 0 && 'bg-danger',
                        )}
                        style={{ width: `${Math.min(100, (used / cap) * 100)}%` }}
                    />
                </span>
            </span>
            {left <= 10 && <Chip tone={left < 0 ? 'danger' : 'warning'}>{t.clothing.rows.left(left)}</Chip>}
            <span className="flex-1" />
            {!readOnly && (
                <Button size="sm" tone="ghost" icon={Lock} onClick={onReserve} className="max-md:hidden">
                    {words.reserveOne}
                </Button>
            )}
        </div>
    );
}

function PlacesSection({
    group,
    gender,
    locks,
    positions,
    look,
    selection,
    onSelect,
    onOpen,
    onReserve,
    readOnly,
}: {
    group: SlotGroup;
    gender: Gender;
    locks: Project['packs'][number]['gen9Locks'];
    positions: Readonly<Record<string, number>>;
    look: (item: Item) => GarmentLook;
    selection: Selection;
    onSelect: (selection: Selection) => void;
    onOpen: (position: number) => void;
    onReserve: (count: number) => void;
    readOnly: boolean;
}) {
    const { t } = useI18n();
    const words = t.clothing.garments;
    const cap = group.use?.cap ?? 128;
    const held = new Map(group.items.map((item) => [positions[item.id] ?? -1, item]));
    const locked = new Set(
        locks
            .filter((lock) => lock.gender === gender && lock.slot === group.slot)
            .map((lock) => lock.position),
    );
    const places: Place[] = Array.from({ length: cap }, (_, position) => {
        const item = held.get(position);
        if (item !== undefined) {
            return item.kind === 'dummy'
                ? { position, kind: 'reserved', label: null, thumb: null }
                : { position, kind: 'garment', label: item.label, thumb: look(item).thumb };
        }
        return { position, kind: locked.has(position) ? 'locked' : 'free', label: null, thumb: null };
    });
    const firstFree = places.findLast((place) => place.kind !== 'free')?.position ?? -1;
    const picked = places.filter(
        (place) => place.kind === 'free' && selection.ids.has(placeId(place.position)),
    );
    const upTo = picked.length === 0 ? null : Math.max(...picked.map((place) => place.position));
    return (
        <section aria-label={t.clothing.slots[group.slot]} className="card">
            <SlotHead group={group} readOnly onReserve={() => {}} />
            <div className="border-t border-line p-4 max-md:p-3">
                <PlacesGrid
                    label={t.clothing.slots[group.slot]}
                    places={places}
                    selection={selection}
                    onSelect={onSelect}
                    onOpen={onOpen}
                />
            </div>
            {!readOnly && upTo !== null && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-b-card border-t border-line bg-accent-soft px-4 py-2.5">
                    <span className="text-small font-medium text-accent-ink">
                        {words.reserveUpTo(t.clothing.position(upTo))}
                    </span>
                    <span className="flex-1" />
                    <Button size="sm" tone="ghost" onClick={() => onSelect(NOTHING)}>
                        {words.clear}
                    </Button>
                    <Button size="sm" tone="ink" icon={Lock} onClick={() => onReserve(upTo - firstFree)}>
                        {words.reserveCount(upTo - firstFree)}
                    </Button>
                </div>
            )}
        </section>
    );
}
