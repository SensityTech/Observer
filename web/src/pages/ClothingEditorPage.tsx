import { Link, useParams } from '@tanstack/react-router';
import {
    ChevronLeft,
    CircleAlert,
    Copy,
    FileCode2,
    GitCompare,
    CircleHelp,
    LayoutGrid,
    Lock,
    MoveRight,
    Redo2,
    Search,
    Shirt,
    Layers,
    Sparkles,
    Trash2,
    Undo2,
    Upload,
    type LucideIcon,
} from 'lucide-react';
import { lazy, Suspense, useContext, useRef, useState, type ReactNode } from 'react';

import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { AudioPreset } from '../api/generated/clothing/AudioPreset';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Gender } from '../api/generated/clothing/Gender';
import type { Item } from '../api/generated/clothing/Item';
import { AssetImage, AssetsProject } from '../clothing/AssetImage';
import { garmentActions } from '../clothing/actions';
import { BatchMore } from '../clothing/BatchMore';
import { useClothingFeatures } from '../clothing/features';
import { GarmentPanel } from '../clothing/GarmentPanel';
import { LevelsDialog } from '../clothing/LevelsDialog';
import { OptimiseDialog } from '../clothing/OptimiseDialog';
import { outfitLayers, outfitOf, useOutfit } from '../clothing/outfit';
import { PedControls, usePedLayers } from '../clothing/ped';
import { GarmentRows, type RowGarment, type RowGroup } from '../clothing/GarmentRows';
import { useShortcuts } from '../clothing/keys';
import { GARMENT_SORTS, groupBySlot, sortGarments, type GarmentSort } from '../clothing/model';
import {
    countBySeverity,
    levelsOf,
    lookOf,
    positionsOf,
    trianglesOf,
    worstFindings,
} from '../clothing/project';
import { keepListed, NOTHING, select, type Selection } from '../clothing/selection';
import { SetAsideZone } from '../clothing/SetAsideZone';
import { HelpDialog, type HelpPart } from '../clothing/HelpDialog';
import { StateChip } from '../clothing/StateChip';
import { useProject } from '../clothing/useProject';
import { Button } from '../components/Button';
import { inputClass } from '../components/Field';
import { Mark } from '../components/Mark';
import { Menu, useContextMenu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

const Preview3D = lazy(() =>
    import('../clothing/Preview3D').then((module) => ({ default: module.Preview3D })),
);

/**
 * The editor, laid out as Vestium is: a toolbar, the list of garments by slot, the garment's details
 * and its preview side by side, and a status bar, on the whole window. The same project, edits and
 * history as the panel's pages.
 */
export function ClothingEditorPage() {
    const { t } = useI18n();
    const words = t.clothing.editor;
    const id = useParams({ strict: false }).id ?? '';
    const { query, catalog, manage, edit, undo, redo, canUndo, canRedo, failure, said } = useProject(id);

    if (query.isPending) {
        return (
            <div className="grid min-h-dvh place-items-center bg-bg" aria-busy="true">
                <span className="sr-only">{t.common.loading}</span>
            </div>
        );
    }
    if (query.isError) {
        return (
            <div className="flex min-h-dvh flex-col items-center justify-center gap-3 bg-bg p-6">
                <Notice tone="danger">
                    {t.clothing.project.loadFailed} {errorMessage(t, query.error)}
                </Notice>
                <Link to="/clothing" className="text-ui text-accent-ink underline">
                    {t.clothing.list.title}
                </Link>
            </div>
        );
    }
    return (
        <AssetsProject value={id}>
            <Editor
                view={query.data}
                flags={catalog.data?.behaviourFlags ?? []}
                sounds={catalog.data?.audioPresets ?? []}
                manage={manage}
                onEdit={(edits) => edit.mutate(edits)}
                undo={{ can: canUndo, run: () => undo.mutate(), label: query.data.history.undo }}
                redo={{ can: canRedo, run: () => redo.mutate(), label: query.data.history.redo }}
                failure={failure}
                words={words}
            />
            <output className="sr-only">{said}</output>
        </AssetsProject>
    );
}

type Step = { can: boolean; run: () => void; label: ClothingProjectView['history']['undo'] };

function Editor({
    view,
    flags,
    sounds,
    manage,
    onEdit,
    undo,
    redo,
    failure,
    words,
}: {
    view: ClothingProjectView;
    flags: { key: string; bit: number }[];
    sounds: readonly AudioPreset[];
    manage: boolean;
    onEdit: (edits: Edit[]) => void;
    undo: Step;
    redo: Step;
    failure: Error | null;
    words: ReturnType<typeof useI18n>['t']['clothing']['editor'];
}) {
    const { t, format, locale } = useI18n();
    const { project } = view;
    const search = useRef<HTMLInputElement>(null);
    const listScroller = useRef<HTMLDivElement>(null);
    const [packId, setPackId] = useState(project.packs[0]?.id ?? '');
    const [gender, setGender] = useState<Gender>('male');
    const [query, setQuery] = useState('');
    const [selection, setSelection] = useState<Selection>(NOTHING);
    // The texture picked in a garment's list, which the preview column draws it in.
    const [worn, setWorn] = useState<{ item: string; texture: string } | null>(null);
    const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
    const [help, setHelp] = useState<HelpPart | null>(null);
    const [sortBy, setSortBy] = useState<GarmentSort>('place');
    const context = useContextMenu();

    const positions = positionsOf(view);
    const look = lookOf(view, t, locale);
    const findings = worstFindings(view);
    const changed = new Set(view.changed);
    const bytesOf = (item: Item) =>
        [item.asset, ...item.textures.map((texture) => texture.asset)]
            .map((digest) => (digest === null ? 0 : (view.facts[digest]?.size ?? 0)))
            .reduce((sum, size) => sum + size, 0);
    const groups = groupBySlot(project, {
        packId,
        gender,
        filter: { query, only: 'all' },
        positions,
        uses: view.budgets.slots,
        changed,
        flagged: new Set(findings.keys()),
    }).map((group) => ({
        ...group,
        items: sortGarments(group.items, sortBy, {
            weight: bytesOf,
            polygons: (item) => trianglesOf(view, item) ?? 0,
        }),
    }));
    const order = groups.flatMap((group) =>
        folded.has(group.slot) ? [] : group.items.map((item) => item.id),
    );
    const picked = [...keepListed(selection, order).ids];
    const active = project.items.find((item) => item.id === selection.active) ?? null;
    const counts = countBySeverity(view);
    const weight = (item: Item) => {
        const total = bytesOf(item);
        return total === 0 ? null : format.bytes(total);
    };
    const rows: RowGroup[] = groups.map((group) => ({
        key: group.slot,
        name: t.clothing.slots[group.slot],
        code: group.slot,
        count: group.use === null ? group.total : group.use.garments + group.use.dummies + group.use.locked,
        cap: group.use?.cap ?? 128,
        folded: folded.has(group.slot),
        garments: group.items.map((item): RowGarment => ({
            id: item.id,
            position: positions[item.id] ?? 0,
            label: item.label,
            thumb: look(item).thumb,
            reserved: item.kind === 'dummy',
            textures: item.textures.length,
            mark: changed.has(item.id) ? 'changed' : null,
            finding: findings.get(item.id) ?? null,
            weight: weight(item),
            skin: item.skin,
        })),
    }));
    const step = (delta: -1 | 1) => {
        const at = selection.active === null ? -1 : order.indexOf(selection.active);
        const next = order[Math.min(order.length - 1, Math.max(0, at + delta))];
        if (next !== undefined) {
            setSelection(select(selection, order, next, 'only'));
        }
    };

    useShortcuts({
        'mod+f': () => search.current?.focus(),
        j: () => step(1),
        k: () => step(-1),
        '?': () => setHelp('keys'),
        delete: () => manage && picked.length > 0 && onEdit([{ kind: 'removeItems', ids: picked }]),
        r: () => manage && picked.length > 0 && onEdit([{ kind: 'replaceWithDummies', ids: picked }]),
    });

    const last = undo.label === null ? null : t.clothing.causes(undo.label);
    const shown = picked.length > 1 ? null : active;
    const wornTexture = worn !== null && worn.item === shown?.id ? worn.texture : null;

    return (
        <div className="flex h-dvh flex-col overflow-hidden bg-bg text-ink">
            <header className="flex h-13 flex-none items-center gap-3 border-b border-line px-4 max-md:px-2">
                <span className="flex items-center gap-2.5 text-card max-md:hidden">
                    <Mark size={22} />
                    {t.app.name}
                </span>
                <span aria-hidden="true" className="h-5 w-px bg-line-strong max-md:hidden" />
                <nav
                    aria-label={words.where}
                    className="flex min-w-0 items-center gap-1.5 text-ui font-medium text-ink-3"
                >
                    <Link to="/clothing" className="rounded-xs hover:text-ink max-md:hidden">
                        {t.clothing.list.title}
                    </Link>
                    <span aria-hidden="true" className="max-md:hidden">
                        /
                    </span>
                    <h1 className="truncate text-body font-semibold text-ink">{project.resource}</h1>
                </nav>
                <StateChip state={view.state} />
                <span className="flex-1" />
                <Link
                    to="/clothing/$id"
                    params={{ id: project.id }}
                    className="inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2"
                >
                    <ChevronLeft size={16} aria-hidden="true" />
                    <span className="max-md:sr-only">{words.back}</span>
                </Link>
            </header>

            <div
                role="toolbar"
                aria-label={words.tools}
                className="flex flex-none items-stretch gap-0.5 overflow-x-auto border-b border-line bg-bg-subtle px-2.5 py-1.5 dark:bg-surface max-md:hidden"
            >
                <Tool
                    icon={Undo2}
                    label={t.clothing.undo}
                    title={t.clothing.project.undo(last)}
                    disabled={!undo.can}
                    onClick={undo.run}
                />
                <Tool
                    icon={Redo2}
                    label={t.clothing.redo}
                    title={t.clothing.project.redo(
                        redo.label === null ? null : t.clothing.causes(redo.label),
                    )}
                    disabled={!redo.can}
                    onClick={redo.run}
                />
                <span aria-hidden="true" className="mx-1.5 my-1.5 w-px bg-line" />
                {manage && (
                    <ToolLink icon={Upload} label={words.import} to="/clothing/$id/import" id={project.id} />
                )}
                <ToolLink
                    icon={CircleAlert}
                    label={words.findings}
                    to="/clothing/$id"
                    id={project.id}
                    tab="findings"
                    count={view.findings.length}
                    tone="warn"
                />
                <ToolLink
                    icon={GitCompare}
                    label={words.changes}
                    to="/clothing/$id"
                    id={project.id}
                    tab="changes"
                    count={view.changed.length}
                    tone="accent"
                />
                <ToolLink
                    icon={FileCode2}
                    label={words.formats}
                    to="/clothing/$id"
                    id={project.id}
                    tab="formats"
                />
                <span className="flex-1" />
                <label className="relative flex w-65 items-center self-center">
                    <Search
                        size={15}
                        className="pointer-events-none absolute left-2.5 text-ink-3"
                        aria-hidden="true"
                    />
                    <input
                        ref={search}
                        type="search"
                        value={query}
                        placeholder={t.clothing.garments.search}
                        aria-label={t.clothing.garments.search}
                        aria-keyshortcuts="Control+F"
                        onChange={(event) => setQuery(event.currentTarget.value)}
                        className={cn(inputClass, 'h-8 pl-8 text-ui')}
                    />
                </label>
                <span aria-hidden="true" className="mx-1.5 my-1.5 w-px bg-line" />
                <Tool icon={CircleHelp} label={words.keys} onClick={() => setHelp('guide')} />
                <ToolLink
                    icon={LayoutGrid}
                    label={words.pages}
                    to="/clothing/$id"
                    id={project.id}
                    tab="garments"
                />
            </div>

            {failure !== null && (
                <div className="flex-none px-3 pt-2">
                    <Notice tone="danger">{errorMessage(t, failure)}</Notice>
                </div>
            )}

            <div className="flex min-h-0 flex-1">
                <aside
                    aria-label={words.list}
                    className={cn(
                        'flex w-[26rem] flex-none flex-col border-r border-line bg-bg-subtle dark:bg-bg max-xl:w-[22rem] max-md:w-full',
                        active !== null && 'max-md:hidden',
                    )}
                >
                    <div className="flex items-center gap-1.5 border-b border-line p-2">
                        <select
                            aria-label={t.clothing.garments.packs}
                            value={packId}
                            onChange={(event) => {
                                setPackId(event.currentTarget.value);
                                setSelection(NOTHING);
                            }}
                            className={cn(inputClass, 'h-8 min-w-0 flex-1 font-mono text-small')}
                        >
                            {project.packs.map((pack) => (
                                <option key={pack.id} value={pack.id}>
                                    {pack.name} ·{' '}
                                    {pack.mode === 'replace'
                                        ? t.clothing.list.replaces(pack.replaceTarget ?? '')
                                        : t.clothing.list.addon}
                                </option>
                            ))}
                        </select>
                        <select
                            aria-label={t.clothing.rows.sort}
                            title={t.clothing.rows.sort}
                            value={sortBy}
                            onChange={(event) => {
                                const next = GARMENT_SORTS.find((sort) => sort === event.currentTarget.value);
                                if (next !== undefined) {
                                    setSortBy(next);
                                }
                            }}
                            className={cn(inputClass, 'h-8 w-auto flex-none text-small')}
                        >
                            {GARMENT_SORTS.map((sort) => (
                                <option key={sort} value={sort}>
                                    {t.clothing.rows.sorts[sort]}
                                </option>
                            ))}
                        </select>
                    </div>
                    <div className="border-b border-line px-2 py-1.5">
                        <Segmented
                            label={t.clothing.garments.gender}
                            choices={['male', 'female'] as const}
                            value={gender}
                            words={t.clothing.genders}
                            counts={{
                                male: format.number(
                                    project.items.filter(
                                        (item) => item.packId === packId && item.gender === 'male',
                                    ).length,
                                ),
                                female: format.number(
                                    project.items.filter(
                                        (item) => item.packId === packId && item.gender === 'female',
                                    ).length,
                                ),
                            }}
                            onChange={(next) => {
                                setGender(next);
                                setSelection(NOTHING);
                            }}
                            className="w-full [&>button]:flex-1"
                        />
                    </div>
                    <h2 className="sr-only">{t.clothing.project.tabs.garments}</h2>
                    <div ref={listScroller} className="min-h-0 flex-1 overflow-y-auto">
                        {rows.length === 0 ? (
                            <p className="px-4 py-10 text-center text-ui text-ink-3">
                                {query === ''
                                    ? t.clothing.garments.empty
                                    : t.clothing.garments.noMatch(query)}
                            </p>
                        ) : (
                            <GarmentRows
                                groups={rows}
                                scroller={listScroller}
                                selection={selection}
                                onSelect={setSelection}
                                onOpen={(itemId) => setSelection(select(selection, order, itemId, 'only'))}
                                onMenu={
                                    manage
                                        ? (ids, at) =>
                                              context.open(at, garmentActions(t, project, ids, onEdit))
                                        : undefined
                                }
                                onFold={(slot, fold) =>
                                    setFolded((was) => {
                                        const next = new Set(was);
                                        if (fold) {
                                            next.add(slot);
                                        } else {
                                            next.delete(slot);
                                        }
                                        return next;
                                    })
                                }
                            />
                        )}
                    </div>
                </aside>

                <main
                    className={cn(
                        'min-w-0 flex-1 overflow-y-auto bg-surface p-3',
                        active === null && picked.length < 2 && 'max-md:hidden',
                    )}
                >
                    {picked.length > 1 ? (
                        <Batch
                            view={view}
                            ids={picked}
                            manage={manage}
                            sounds={sounds}
                            flags={flags}
                            onEdit={onEdit}
                        />
                    ) : shown === null ? (
                        <div className="flex h-full flex-col gap-3">
                            <SetAsideZone project={project} readOnly={!manage} onEdit={onEdit} />
                            <p className="grid flex-1 place-items-center text-center text-ui text-ink-3">
                                {words.pick}
                            </p>
                        </div>
                    ) : (
                        <div className="flex flex-col gap-3">
                            <div className="hidden max-md:block">
                                <Button
                                    size="sm"
                                    tone="ghost"
                                    icon={ChevronLeft}
                                    onClick={() => setSelection(NOTHING)}
                                >
                                    {words.backToList}
                                </Button>
                            </div>
                            <div className="hidden h-72 overflow-hidden rounded-box border border-line max-md:relative max-md:block">
                                <PreviewOf item={shown} view={view} texture={wornTexture} />
                            </div>
                            <GarmentPanel
                                key={shown.id}
                                item={shown}
                                position={positions[shown.id] ?? 0}
                                picture={look(shown).thumb}
                                facts={look(shown).facts}
                                details={look(shown).details}
                                textures={look(shown).textures}
                                flags={flags}
                                sounds={sounds}
                                packs={project.packs}
                                garments={project.items}
                                target={project.target}
                                positions={positions}
                                frozen={project.options.frozen}
                                readOnly={!manage}
                                onEdit={onEdit}
                                onStep={step}
                                onClose={() => setSelection(NOTHING)}
                                stage={false}
                                shown={wornTexture ?? look(shown).textures[0]?.id ?? null}
                                onShow={(texture) => setWorn({ item: shown.id, texture })}
                            />
                        </div>
                    )}
                </main>

                <section
                    aria-label={words.preview}
                    className="relative flex w-[30rem] flex-none flex-col border-l border-line bg-[radial-gradient(90%_70%_at_50%_35%,var(--surface-3),var(--bg-subtle))] max-2xl:w-[24rem] max-xl:hidden"
                >
                    {shown !== null && <PreviewOf item={shown} view={view} texture={wornTexture} />}
                </section>
            </div>

            <footer className="flex h-7.5 flex-none items-center gap-2.5 overflow-hidden border-t border-line bg-bg-subtle px-3 text-meta text-ink-3 dark:bg-surface max-md:sr-only">
                <span className="truncate">
                    {picked.length > 1
                        ? words.selected(picked.length)
                        : last === null
                          ? words.ready
                          : words.last(last)}
                </span>
                <span className="flex-1" />
                <Pill>
                    {words.count(
                        project.items.filter((item) => item.packId === packId).length,
                        project.packs.find((pack) => pack.id === packId)?.name ?? '',
                    )}
                </Pill>
                <Pill tone={counts.error > 0 ? 'danger' : counts.warning > 0 ? 'warn' : undefined}>
                    {words.findingCount(view.findings.length)}
                </Pill>
            </footer>
            {context.menu}
            {help !== null && <HelpDialog id={project.id} start={help} onClose={() => setHelp(null)} />}
        </div>
    );
}

/** The garment turning in the texture picked in its list, or its picture when it has no model. */
function PreviewOf({
    item,
    view,
    texture,
}: {
    item: Item;
    view: ClothingProjectView;
    texture: string | null;
}) {
    const { t, locale } = useI18n();
    const look = lookOf(view, t, locale)(item);
    const worn = look.textures.find((one) => one.id === texture) ?? look.textures[0];
    const project = useContext(AssetsProject);
    const outfit = outfitOf(useOutfit(project).ids, view.project.items, item);
    const ped = usePedLayers(item.gender, [item.slot, ...outfit.map((garment) => garment.slot)]);
    const flat = (
        <span className="absolute inset-0 grid place-items-center">
            {look.thumb === null ? (
                <Shirt size={40} strokeWidth={1.25} className="text-ink-3" />
            ) : (
                <AssetImage
                    digest={look.thumb}
                    file="texture.png"
                    size={512}
                    className="size-[70%] object-contain"
                />
            )}
        </span>
    );
    if (item.asset === null) {
        return flat;
    }
    return (
        <>
            <Suspense fallback={flat}>
                <Preview3D
                    key={item.asset}
                    model={item.asset}
                    texture={worn?.thumb ?? null}
                    layers={[...ped.layers, ...outfitLayers(project, outfit, ped.gender, ped.clip)]}
                    ped={ped.gender}
                    clip={ped.clip}
                    levels={levelsOf(look.details)}
                    fallback={flat}
                    lead={<PedControls ped={ped} />}
                />
            </Suspense>
        </>
    );
}

/** Several garments at once: what can be set for all of them, and what can be done with them. */
function Batch({
    view,
    ids,
    manage,
    sounds,
    flags,
    onEdit,
}: {
    view: ClothingProjectView;
    ids: string[];
    manage: boolean;
    sounds: readonly AudioPreset[];
    flags: readonly { key: string; bit: number }[];
    onEdit: (edits: Edit[]) => void;
}) {
    const features = useClothingFeatures();
    const { t, locale } = useI18n();
    const words = t.clothing.editor;
    const [optimising, setOptimising] = useState(false);
    const [levelling, setLevelling] = useState(false);
    const items = view.project.items.filter((item) => ids.includes(item.id));
    const garments = items.filter((item) => item.kind !== 'dummy' && item.asset !== null);
    const look = lookOf(view, t, locale);
    const components = items.filter((item) => item.skin !== null);
    const skin = components.every((item) => item.skin === 'r')
        ? 'r'
        : components.every((item) => item.skin === 'u')
          ? 'u'
          : null;
    return (
        <section aria-label={words.selected(ids.length)} className="card flex flex-col gap-4 p-4.5">
            <h2 className="text-figure-sm">{words.selected(ids.length)}</h2>
            <div className="flex flex-wrap gap-1.5">
                {items.slice(0, 12).map((item) => (
                    <span
                        key={item.id}
                        className="relative size-14 overflow-hidden rounded-sm border border-line bg-surface-2"
                    >
                        {look(item).thumb === null ? (
                            <Shirt
                                size={18}
                                strokeWidth={1.5}
                                className="absolute inset-0 m-auto text-ink-3"
                                aria-hidden="true"
                            />
                        ) : (
                            <AssetImage
                                digest={look(item).thumb}
                                className="absolute inset-0 size-full object-cover"
                            />
                        )}
                    </span>
                ))}
            </div>
            {manage && (
                <>
                    {components.length > 0 && (
                        <div className="flex flex-wrap items-center gap-3">
                            <span className="w-28 text-small text-ink-3">{t.clothing.panel.skin}</span>
                            <Segmented
                                label={t.clothing.panel.skin}
                                choices={['u', 'r'] as const}
                                value={skin ?? 'u'}
                                words={t.clothing.panel.skins}
                                counts={{ u: '_u', r: '_r' }}
                                onChange={(next) =>
                                    onEdit([
                                        {
                                            kind: 'setSkin',
                                            ids: components.map((item) => item.id),
                                            skin: next,
                                        },
                                    ])
                                }
                            />
                            {skin === null && <span className="text-meta text-ink-3">{words.mixed}</span>}
                        </div>
                    )}
                    <div className="flex flex-wrap gap-1.5">
                        <Button
                            size="sm"
                            icon={Copy}
                            onClick={() => onEdit([{ kind: 'duplicateItems', ids, toOtherGender: true }])}
                        >
                            {words.copyToOther}
                        </Button>
                        {!view.project.options.frozen && view.project.packs.length > 1 && (
                            <Menu
                                label={t.clothing.panel.move}
                                buttonClassName="inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2"
                                placement="below-end"
                                items={view.project.packs.map((pack) => ({
                                    label: t.clothing.panel.moveTo(pack.name),
                                    icon: MoveRight,
                                    onSelect: () => onEdit([{ kind: 'moveToPack', ids, packId: pack.id }]),
                                }))}
                            >
                                <MoveRight size={16} aria-hidden="true" />
                                {t.clothing.panel.move}
                            </Menu>
                        )}
                        <Button size="sm" icon={Sparkles} onClick={() => setOptimising(true)}>
                            {t.clothing.optimise.open}
                        </Button>
                        {garments.length > 0 && (
                            <Button size="sm" icon={Layers} onClick={() => setLevelling(true)}>
                                {t.clothing.levels.open}
                            </Button>
                        )}
                        <Button
                            size="sm"
                            icon={Lock}
                            onClick={() => onEdit([{ kind: 'replaceWithDummies', ids }])}
                        >
                            {words.reserveAll}
                        </Button>
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={Trash2}
                            className="text-danger-ink"
                            onClick={() => onEdit([{ kind: 'removeItems', ids }])}
                        >
                            {words.deleteAll(ids.length)}
                        </Button>
                    </div>
                </>
            )}
            {manage && features.isOn('batch') && (
                <BatchMore items={items} sounds={sounds} flags={flags} onEdit={onEdit} />
            )}
            {optimising && (
                <OptimiseDialog
                    project={view.project.id}
                    itemIds={ids}
                    onClose={() => setOptimising(false)}
                />
            )}
            {levelling && (
                <LevelsDialog
                    project={view.project.id}
                    itemIds={garments.map((item) => item.id)}
                    onClose={() => setLevelling(false)}
                />
            )}
        </section>
    );
}

function Tool({
    icon: Icon,
    label,
    title,
    disabled = false,
    onClick,
}: {
    icon: LucideIcon;
    label: string;
    title?: string;
    disabled?: boolean;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            title={title ?? label}
            disabled={disabled}
            onClick={onClick}
            className="flex min-w-16 flex-col items-center justify-center gap-1 rounded-[9px] border border-transparent px-2.5 py-1.5 text-caption font-medium text-ink hover:border-line hover:bg-hover disabled:opacity-40"
        >
            <Icon size={18} className="text-ink-2" aria-hidden="true" />
            {label}
        </button>
    );
}

function ToolLink({
    icon: Icon,
    label,
    to,
    id,
    tab,
    count,
    tone,
}: {
    icon: LucideIcon;
    label: string;
    to: '/clothing/$id' | '/clothing/$id/import';
    id: string;
    tab?: 'garments' | 'findings' | 'changes' | 'formats';
    count?: number;
    tone?: 'warn' | 'accent';
}) {
    const { t } = useI18n();
    return (
        <Link
            to={to}
            params={{ id }}
            search={tab === undefined ? undefined : { tab }}
            className="relative flex min-w-16 flex-col items-center justify-center gap-1 rounded-[9px] border border-transparent px-2.5 py-1.5 text-caption font-medium text-ink hover:border-line hover:bg-hover"
        >
            <Icon size={18} className="text-ink-2" aria-hidden="true" />
            {label}
            {count !== undefined && count > 0 && (
                <>
                    <span
                        aria-hidden="true"
                        className={cn(
                            'absolute top-0.5 left-[calc(50%+5px)] min-w-4 rounded-pill px-1 text-center font-mono text-[10px] leading-4 font-semibold whitespace-nowrap',
                            tone === 'warn'
                                ? 'bg-warning-soft text-warning'
                                : 'bg-accent-soft text-accent-ink',
                        )}
                    >
                        {count > 999 ? '999+' : t.clothing.count(count)}
                    </span>
                    <span className="sr-only">{t.clothing.count(count)}</span>
                </>
            )}
        </Link>
    );
}

function Pill({ tone, children }: { tone?: 'warn' | 'danger'; children: ReactNode }) {
    return (
        <span
            className={cn(
                'inline-flex h-5.5 items-center gap-1.5 rounded-pill border border-line bg-surface-2 px-2 whitespace-nowrap text-ink-2',
                tone === 'warn' && 'text-warning',
                tone === 'danger' && 'text-danger-ink',
            )}
        >
            {children}
        </span>
    );
}
