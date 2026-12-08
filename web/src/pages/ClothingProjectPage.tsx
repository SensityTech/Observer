import { useMutation, useQuery } from '@tanstack/react-query';
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router';
import {
    CircleAlert,
    CircleHelp,
    Copy,
    Download,
    FileCode2,
    GitCompare,
    History,
    Maximize2,
    Redo2,
    Shirt,
    SlidersHorizontal,
    Undo2,
    Upload,
} from 'lucide-react';
import { useCallback, useState } from 'react';

import { clothingSettingsQuery, saveExport } from '../api/clothing';
import type { VersionCause } from '../api/generated/clothing/VersionCause';
import { AssetsProject } from '../clothing/AssetImage';
import { ChangesView, HistoryView } from '../clothing/DeployViews';
import { duplicateGroups, DuplicatesView } from '../clothing/DuplicatesView';
import { FindingsView } from '../clothing/FindingsView';
import { FormatsView } from '../clothing/FormatsView';
import { SettingsView } from '../clothing/SettingsView';
import { GarmentsView } from '../clothing/GarmentsView';
import { useClothingFeatures } from '../clothing/features';
import { gaugesOf, gen9Gauge, gen9Of, lookOf, positionsOf, worstFindings } from '../clothing/project';
import { TABS, type ClothingSearch, type ClothingTab, type GarmentFilters } from '../clothing/search';
import { HelpDialog, type HelpPart } from '../clothing/HelpDialog';
import { StateChip } from '../clothing/StateChip';
import { useShortcuts } from '../clothing/keys';
import { useProject } from '../clothing/useProject';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { offBy } from '../debug/DebugFrame';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

const TAB_ICONS = {
    garments: Shirt,
    findings: CircleAlert,
    duplicates: Copy,
    changes: GitCompare,
    history: History,
    formats: FileCode2,
    settings: SlidersHorizontal,
};

/** A clothing resource: its garments, what the checks found, its versions and its output formats. */
export function ClothingProjectPage() {
    const { t, locale } = useI18n();
    const words = t.clothing.project;
    const id = useParams({ strict: false }).id ?? '';
    const search: ClothingSearch = useSearch({ strict: false });
    const navigate = useNavigate();
    const keepFilters = useCallback(
        (filters: GarmentFilters) =>
            void navigate({
                to: '/clothing/$id',
                params: { id },
                search: { tab: search.tab, ...filters },
                replace: true,
            }),
        [navigate, id, search.tab],
    );
    const { query, catalog, manage, deploy, edit, undo, redo, canUndo, canRedo, failure, said } =
        useProject(id);
    const settings = useQuery(clothingSettingsQuery);
    const features = useClothingFeatures();
    const download = useMutation({ mutationFn: () => saveExport(id) });
    const tab: ClothingTab = search.tab ?? 'garments';
    const history = query.data?.history;
    const [help, setHelp] = useState<HelpPart | null>(null);
    useShortcuts({ '?': () => setHelp('keys') });

    const off = offBy(query.error);
    if (query.isPending) {
        return (
            <div className="skeleton h-80 rounded-card" aria-busy="true">
                <span className="sr-only">{t.common.loading}</span>
            </div>
        );
    }
    if (query.isError) {
        return (
            <div className="flex flex-col gap-4">
                <Crumb />
                <Notice tone="danger">
                    {off === null
                        ? `${words.loadFailed} ${errorMessage(t, query.error)}`
                        : t.clothing.off.title}
                </Notice>
            </div>
        );
    }

    const view = query.data;
    const { project } = view;
    const path = ['resources', project.category, project.resource].filter((part) => part !== '').join('/');
    const duplicates = duplicateGroups(project).filter((group) => !group.kept).length;
    const exports = settings.data?.exports === true;
    const gen9 = project.target !== 'legacy' || features.isOn('gen9') ? gen9Of(view) : null;
    const open = (itemId: string) =>
        void navigate({ to: '/clothing/$id', params: { id }, search: { tab: 'garments', item: itemId } });

    return (
        <AssetsProject value={id}>
            <div className="flex flex-col gap-5 max-md:gap-4">
                <div className="flex flex-col gap-1.5">
                    <Crumb resource={project.resource} />
                    <div className="page-head">
                        <div className="flex min-w-0 flex-[1_1_320px] flex-col gap-1">
                            <h1 className="page-title flex flex-wrap items-center gap-3">
                                {project.resource}
                                <StateChip state={view.state} />
                            </h1>
                            <p className="flex flex-wrap gap-x-2 text-meta text-ink-3">
                                <span className="font-mono">{path}</span>
                                <span>· {t.clothing.targets[project.target]}</span>
                                <span className="max-md:hidden">
                                    · {t.clothing.list.packs(project.packs.length)}
                                </span>
                            </p>
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                size="sm"
                                tone="ghost"
                                icon={CircleHelp}
                                title={t.clothing.help.openAbout}
                                onClick={() => setHelp('guide')}
                            >
                                <span className="max-md:sr-only">{t.clothing.help.open}</span>
                            </Button>
                            {exports && (
                                <Button
                                    size="sm"
                                    icon={Download}
                                    title={words.exportAbout}
                                    pending={download.isPending}
                                    onClick={() => download.mutate()}
                                >
                                    <span className="max-md:sr-only">{words.export}</span>
                                </Button>
                            )}
                            {manage && (
                                <>
                                    <span className="flex">
                                        <Button
                                            size="icon-sm"
                                            icon={Undo2}
                                            disabled={!canUndo}
                                            aria-label={words.undo(causeOf(t, history?.undo ?? null))}
                                            title={words.undo(causeOf(t, history?.undo ?? null))}
                                            aria-keyshortcuts="Control+Z"
                                            pending={undo.isPending}
                                            onClick={() => undo.mutate()}
                                            className="rounded-r-none"
                                        />
                                        <Button
                                            size="icon-sm"
                                            icon={Redo2}
                                            disabled={!canRedo}
                                            aria-label={words.redo(causeOf(t, history?.redo ?? null))}
                                            title={words.redo(causeOf(t, history?.redo ?? null))}
                                            aria-keyshortcuts="Control+Y"
                                            pending={redo.isPending}
                                            onClick={() => redo.mutate()}
                                            className="-ml-px rounded-l-none"
                                        />
                                    </span>
                                    <Link
                                        to="/clothing/$id/editor"
                                        params={{ id }}
                                        title={words.editorAbout}
                                        className="inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2"
                                    >
                                        <Maximize2 size={16} aria-hidden="true" />
                                        <span className="max-md:sr-only">{words.editor}</span>
                                    </Link>
                                    <Link
                                        to="/clothing/$id/import"
                                        params={{ id }}
                                        className="inline-flex h-8 whitespace-nowrap items-center gap-1.5 rounded-sm border border-transparent bg-btn px-2.5 text-ui font-medium text-btn-ink shadow-btn"
                                    >
                                        <Upload size={16} aria-hidden="true" />
                                        {words.import}
                                    </Link>
                                </>
                            )}
                        </div>
                    </div>
                </div>
                {download.isError && <Notice tone="danger">{errorMessage(t, download.error)}</Notice>}
                <output className="sr-only">{said}</output>

                <nav aria-label={words.parts} className="flex flex-wrap gap-0.5 border-b border-line">
                    {TABS.map((part) => {
                        const Icon = TAB_ICONS[part];
                        const count =
                            part === 'garments'
                                ? project.items.length
                                : part === 'findings'
                                  ? view.findings.length
                                  : part === 'duplicates'
                                    ? duplicates
                                    : part === 'changes'
                                      ? view.changed.length
                                      : null;
                        return (
                            <Link
                                key={part}
                                to="/clothing/$id"
                                params={{ id }}
                                search={{ tab: part }}
                                aria-current={tab === part ? 'page' : undefined}
                                className={cn(
                                    '-mb-px inline-flex h-9.5 items-center gap-1.5 rounded-t-sm border border-b-0 border-transparent px-3 text-nav font-medium text-ink-3 hover:text-ink',
                                    tab === part && 'border-line bg-surface text-ink',
                                )}
                            >
                                <Icon size={15} aria-hidden="true" />
                                {words.tabs[part]}
                                {count !== null && count > 0 && (
                                    <span
                                        className={cn(
                                            'font-mono text-meta',
                                            part === 'findings' || part === 'duplicates'
                                                ? 'text-warning'
                                                : part === 'changes'
                                                  ? 'text-accent-ink'
                                                  : 'text-ink-3',
                                        )}
                                    >
                                        {t.clothing.count(count)}
                                    </span>
                                )}
                            </Link>
                        );
                    })}
                </nav>
                <h2 className="sr-only">{words.tabs[tab]}</h2>

                {failure !== null && <Notice tone="danger">{errorMessage(t, failure)}</Notice>}

                {tab === 'settings' ? (
                    <SettingsView
                        view={view}
                        catalog={catalog.data}
                        manage={manage}
                        onEdit={(edits) => edit.mutate(edits)}
                    />
                ) : tab === 'formats' ? (
                    <FormatsView view={view} manage={manage} />
                ) : tab === 'changes' ? (
                    <ChangesView view={view} manage={manage} deploy={deploy} />
                ) : tab === 'history' ? (
                    <HistoryView view={view} manage={manage} />
                ) : tab === 'duplicates' ? (
                    <DuplicatesView
                        view={view}
                        readOnly={!manage}
                        onEdit={(edits) => edit.mutate(edits)}
                        onOpen={open}
                    />
                ) : tab === 'findings' ? (
                    <FindingsView
                        view={view}
                        readOnly={!manage}
                        onEdit={(edits) => edit.mutate(edits)}
                        onOpen={open}
                    />
                ) : (
                    <GarmentsView
                        key={search.item ?? 'garments'}
                        project={project}
                        positions={positionsOf(view)}
                        uses={view.budgets.slots}
                        gauges={
                            gen9 === null
                                ? gaugesOf(view, t, locale)
                                : [...gaugesOf(view, t, locale), gen9Gauge(gen9, view, t, locale)]
                        }
                        noGen9={gen9?.missing ?? null}
                        changed={new Set(view.changed)}
                        findings={worstFindings(view)}
                        look={lookOf(view, t, locale)}
                        flags={catalog.data?.behaviourFlags ?? []}
                        sounds={catalog.data?.audioPresets ?? []}
                        readOnly={!manage}
                        onEdit={(edits) => edit.mutate(edits)}
                        focus={search.item ?? null}
                        filters={search}
                        onFilters={keepFilters}
                    />
                )}
            </div>
            {help !== null && <HelpDialog id={id} start={help} onClose={() => setHelp(null)} />}
        </AssetsProject>
    );
}

function Crumb({ resource }: { resource?: string }) {
    const { t } = useI18n();
    return (
        <p className="flex items-center gap-1.5 text-ui font-medium text-ink-3">
            <Link to="/clothing" className="rounded-xs text-ink-2 hover:text-ink">
                {t.clothing.list.title}
            </Link>
            {resource !== undefined && (
                <>
                    <span aria-hidden="true">/</span>
                    <span>{resource}</span>
                </>
            )}
        </p>
    );
}

/** What an Undo or a Redo would take back or make again, in words. */
const causeOf = (t: ReturnType<typeof useI18n>['t'], cause: VersionCause | null) =>
    cause === null ? null : t.clothing.causes(cause);
