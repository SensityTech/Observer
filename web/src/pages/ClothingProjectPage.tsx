import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router';
import { CircleAlert, FileCode2, GitCompare, History, Redo2, Shirt, Undo2, Upload } from 'lucide-react';

import { ApiError } from '../api/client';
import {
    clothingCatalogQuery,
    clothingProjectQuery,
    editClothing,
    redoClothing,
    undoClothing,
} from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Edit } from '../api/generated/clothing/Edit';
import type { VersionCause } from '../api/generated/clothing/VersionCause';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { AssetsProject } from '../clothing/AssetImage';
import { ChangesView, HistoryView } from '../clothing/DeployViews';
import { FindingsView } from '../clothing/FindingsView';
import { FormatsView } from '../clothing/FormatsView';
import { GarmentsView } from '../clothing/GarmentsView';
import { useShortcuts } from '../clothing/keys';
import { gaugesOf, lookOf, positionsOf, worstFindings } from '../clothing/project';
import type { ClothingSearch, ClothingTab } from '../clothing/search';
import { StateChip } from '../clothing/StateChip';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { offBy } from '../debug/DebugFrame';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

const TAB_ICONS = {
    garments: Shirt,
    findings: CircleAlert,
    changes: GitCompare,
    history: History,
    formats: FileCode2,
};

/** A clothing resource: its garments, what the checks found, its versions and its output formats. */
export function ClothingProjectPage() {
    const { t } = useI18n();
    const words = t.clothing.project;
    const id = useParams({ strict: false }).id ?? '';
    const search: ClothingSearch = useSearch({ strict: false });
    const navigate = useNavigate();
    const client = useQueryClient();
    const me = useMe();
    const manage = allows(me, Permission.ClothingManage);
    const query = useQuery(clothingProjectQuery(id));
    const catalog = useQuery(clothingCatalogQuery);
    const tab: ClothingTab = search.tab ?? 'garments';

    const settle = (view: ClothingProjectView) =>
        client.setQueryData(clothingProjectQuery(id).queryKey, view);
    const refresh = () => client.invalidateQueries({ queryKey: ['clothing'] });
    const edit = useMutation({
        mutationFn: (edits: Edit[]) => editClothing(id, query.data?.revision ?? 0, edits),
        onSuccess: settle,
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'conflict') {
                void refresh();
            }
        },
        onSettled: () => client.invalidateQueries({ queryKey: ['clothing'], exact: true }),
    });
    const undo = useMutation({ mutationFn: () => undoClothing(id), onSuccess: settle });
    const redo = useMutation({ mutationFn: () => redoClothing(id), onSuccess: settle });
    const history = query.data?.history;
    const canUndo = manage && history?.undo != null && !undo.isPending;
    const canRedo = manage && history?.redo != null && !redo.isPending;

    useShortcuts({
        'mod+z': () => canUndo && undo.mutate(),
        'mod+y': () => canRedo && redo.mutate(),
        'mod+shift+z': () => canRedo && redo.mutate(),
    });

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
    const failure = [edit, undo, redo].find((mutation) => mutation.isError)?.error;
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
                        {manage && (
                            <div className="flex items-center gap-2">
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
                                    to="/clothing/$id/import"
                                    params={{ id }}
                                    className="inline-flex h-8 items-center gap-1.5 rounded-sm border border-transparent bg-btn px-2.5 text-ui font-medium text-btn-ink shadow-btn"
                                >
                                    <Upload size={16} aria-hidden="true" />
                                    {words.import}
                                </Link>
                            </div>
                        )}
                    </div>
                </div>

                <nav aria-label={words.parts} className="flex flex-wrap gap-0.5 border-b border-line">
                    {(['garments', 'findings', 'changes', 'history', 'formats'] as const).map((part) => {
                        const Icon = TAB_ICONS[part];
                        const count =
                            part === 'garments'
                                ? project.items.length
                                : part === 'findings'
                                  ? view.findings.length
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
                                            part === 'findings'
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

                {failure !== undefined && failure !== null && (
                    <Notice tone="danger">{errorMessage(t, failure)}</Notice>
                )}

                {tab === 'formats' ? (
                    <FormatsView view={view} manage={manage} />
                ) : tab === 'changes' ? (
                    <ChangesView view={view} manage={manage} deploy={allows(me, Permission.ClothingDeploy)} />
                ) : tab === 'history' ? (
                    <HistoryView view={view} manage={manage} />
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
                        gauges={gaugesOf(view, t)}
                        changed={new Set(view.changed)}
                        findings={worstFindings(view)}
                        look={lookOf(view, t)}
                        flags={catalog.data?.behaviourFlags ?? []}
                        readOnly={!manage}
                        onEdit={(edits) => edit.mutate(edits)}
                        focus={search.item ?? null}
                    />
                )}
            </div>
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
