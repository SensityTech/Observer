import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';
import { CalendarClock, ChevronRight, FolderInput, Lock, Package, Plus, Power, Shirt } from 'lucide-react';
import { useState } from 'react';

import {
    clothingCandidatesQuery,
    clothingOverviewQuery,
    createClothingProject,
    takeOverResource,
} from '../api/clothing';
import { featuresQuery, switchFeature } from '../api/features';
import type { ClothingProjectSummary } from '../api/generated/clothing/ClothingProjectSummary';
import type { ClothingTarget } from '../api/generated/clothing/ClothingTarget';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { AssetImage, AssetsProject } from '../clothing/AssetImage';
import { EverySearch } from '../clothing/EverySearch';
import { useClothingFeatures } from '../clothing/features';
import { useClothingLive } from '../clothing/live';
import { ToolsCard } from '../clothing/ToolsCard';
import { StateChip } from '../clothing/StateChip';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { offBy } from '../debug/DebugFrame';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useCurrentPlace } from '../servers/current';
import { cn } from '../lib/cn';

/** The clothing resources Observer keeps, each with its packs and where its resource stands. */
export function ClothingPage() {
    const { t } = useI18n();
    const words = t.clothing.list;
    const me = useMe();
    const manage = allows(me, Permission.ClothingManage);
    const overview = useQuery(clothingOverviewQuery);
    const features = useClothingFeatures();
    useClothingLive(overview.data?.projects.some((project) => project.state.state === 'building') === true);
    const [adding, setAdding] = useState<'new' | 'takeOver' | null>(null);
    const off = offBy(overview.error);
    const projects = overview.data?.projects ?? [];
    const waiting = projects.filter((project) => project.state.state === 'ready');

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <div className="flex min-w-0 flex-[1_1_320px] flex-col gap-1.5">
                    <h1 className="page-title">{words.title}</h1>
                    <p className="max-w-[66ch] text-body text-pretty text-ink-2">{words.lead}</p>
                </div>
                {manage && off === null && projects.length > 0 && (
                    <div className="flex flex-wrap gap-2 max-md:w-full max-md:[&>*]:flex-1">
                        <Button icon={FolderInput} onClick={() => setAdding('takeOver')}>
                            {words.takeOver}
                        </Button>
                        <Button tone="ink" icon={Plus} onClick={() => setAdding('new')}>
                            {words.create}
                        </Button>
                    </div>
                )}
            </div>
            {overview.isPending && (
                <div className="skeleton h-60 rounded-card" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                </div>
            )}
            {off !== null && <Off locked={off === 'host'} />}
            {overview.isError && off === null && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, overview.error)}
                </Notice>
            )}
            {waiting.length > 0 && (
                <Notice icon={CalendarClock}>
                    {words.nextRestart(waiting.map((project) => project.resource))}
                </Notice>
            )}
            {overview.isSuccess && projects.length === 0 && (
                <Empty manage={manage} onCreate={() => setAdding('new')} />
            )}
            {features.isOn('search') && projects.length > 0 && <EverySearch />}
            {projects.map((project) => (
                <ProjectCard key={project.id} project={project} />
            ))}
            {overview.isSuccess && projects.length > 0 && <ToolsCard />}
            {adding === 'new' && <NewProjectDialog onClose={() => setAdding(null)} />}
            {adding === 'takeOver' && <TakeOverDialog onClose={() => setAdding(null)} />}
        </div>
    );
}

function ProjectCard({ project }: { project: ClothingProjectSummary }) {
    const { t, format } = useI18n();
    const words = t.clothing.list;
    const path = ['resources', project.category, project.resource].filter((part) => part !== '').join('/');
    const features = useClothingFeatures();
    const counts = [
        project.findings.errors > 0 ? words.errors(project.findings.errors) : null,
        project.findings.warnings > 0 ? words.warnings(project.findings.warnings) : null,
        project.findings.messages > 0 ? words.notes(project.findings.messages) : null,
    ].filter((part) => part !== null);
    return (
        <AssetsProject value={project.id}>
            <section className="card overflow-hidden" aria-label={project.resource}>
                <div className="flex items-start gap-3.5 px-4.5 pt-4 pb-3.5">
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                        <h2 className="flex flex-wrap items-center gap-2.5 text-card">
                            <Link
                                to="/clothing/$id"
                                params={{ id: project.id }}
                                className="rounded-xs hover:underline"
                            >
                                {project.resource}
                            </Link>
                            <StateChip state={project.state} />
                        </h2>
                        <p className="truncate font-mono text-meta text-ink-3">{path}</p>
                        <p className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-meta text-ink-3">
                            <Chip>{t.clothing.targets[project.target]}</Chip>
                            {(project.target !== 'legacy' || features.isOn('gen9')) && (
                                <span title={words.gen9About} className="inline-flex">
                                    <Chip
                                        tone={
                                            project.gen9.covered === project.gen9.garments
                                                ? 'success'
                                                : project.target === 'enhanced'
                                                  ? 'danger'
                                                  : 'warning'
                                        }
                                    >
                                        {words.gen9(project.gen9.covered, project.gen9.garments)}
                                    </Chip>
                                </span>
                            )}
                            <span>{words.garments(project.garments)}</span>
                            <span className="max-md:hidden">· {words.textures(project.textures)}</span>
                            <span className="max-md:hidden">· {format.bytes(project.bytes)}</span>
                            {project.frozen && (
                                <span className="inline-flex items-center gap-1">
                                    · <Lock size={12} aria-hidden="true" /> {words.frozen}
                                </span>
                            )}
                        </p>
                    </div>
                    <Link
                        to="/clothing/$id"
                        params={{ id: project.id }}
                        className="inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2 max-md:hidden"
                    >
                        {words.open}
                        <ChevronRight size={14} aria-hidden="true" />
                    </Link>
                </div>
                {project.thumbnails.length > 0 && (
                    <div className="flex gap-1.5 px-4.5 pb-3.5" aria-hidden="true">
                        {[...new Set(project.thumbnails)].slice(0, 8).map((digest) => (
                            <span
                                key={digest}
                                className="relative size-13 flex-none overflow-hidden rounded-sm border border-line bg-surface-2 max-md:[&:nth-child(n+6)]:hidden"
                            >
                                <AssetImage
                                    digest={digest}
                                    size={96}
                                    className="absolute inset-[6%] size-[88%] object-contain"
                                />
                            </span>
                        ))}
                    </div>
                )}
                <ul className="border-t border-line">
                    {project.packs.map((pack) => {
                        const fullest = pack.fullest;
                        const used =
                            fullest === null ? 0 : fullest.garments + fullest.dummies + fullest.locked;
                        const left = fullest === null ? null : fullest.cap - used;
                        return (
                            <li
                                key={pack.id}
                                className="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_156px_168px] items-center gap-4 border-t border-line px-4.5 py-2.5 text-ui first:border-t-0 max-md:grid-cols-[minmax(0,1fr)_auto] max-md:gap-x-2.5 max-md:gap-y-1.5"
                            >
                                <span className="flex min-w-0 items-center gap-2 font-mono font-medium">
                                    <Package size={14} className="flex-none text-ink-3" aria-hidden="true" />
                                    <span className="truncate">{pack.name}</span>
                                </span>
                                <span className="max-md:justify-self-end">
                                    <Chip tone={pack.mode === 'replace' ? 'accent' : 'neutral'}>
                                        {pack.mode === 'replace'
                                            ? words.replaces(pack.replaceTarget ?? '')
                                            : words.addon}
                                    </Chip>
                                </span>
                                <span className="flex flex-wrap gap-x-2.5 text-small text-ink-2 max-md:col-span-2">
                                    <span className="whitespace-nowrap">
                                        <span className="text-ink-3">{t.clothing.genders.male}</span>{' '}
                                        {format.number(pack.male)}
                                    </span>
                                    <span className="whitespace-nowrap">
                                        <span className="text-ink-3">{t.clothing.genders.female}</span>{' '}
                                        {format.number(pack.female)}
                                    </span>
                                </span>
                                {fullest !== null && left !== null ? (
                                    <span className="flex min-w-0 flex-col gap-1 text-meta text-ink-3 max-md:col-span-2">
                                        <span className="flex justify-between gap-1.5">
                                            <span className="truncate">
                                                {words.slotOf(
                                                    t.clothing.slots[fullest.slot],
                                                    t.clothing.genders[fullest.gender],
                                                )}
                                            </span>
                                            <span
                                                className={cn(
                                                    'font-mono',
                                                    left <= 10 && 'text-warning',
                                                    left < 0 && 'text-danger-ink',
                                                )}
                                            >
                                                {format.number(used)}/{format.number(fullest.cap)}
                                            </span>
                                        </span>
                                        <span
                                            aria-hidden="true"
                                            className="h-1 overflow-hidden rounded-pill bg-surface-3"
                                        >
                                            <span
                                                className={cn(
                                                    'block h-full bg-chart-muted',
                                                    left <= 10 && 'bg-warning-fill',
                                                    left < 0 && 'bg-danger',
                                                )}
                                                style={{
                                                    width: `${Math.min(100, (used / fullest.cap) * 100)}%`,
                                                }}
                                            />
                                        </span>
                                    </span>
                                ) : (
                                    <span className="text-meta text-ink-3 max-md:col-span-2">
                                        {words.emptyPack}
                                    </span>
                                )}
                            </li>
                        );
                    })}
                </ul>
                <p className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-b-card border-t border-line bg-bg-subtle px-4.5 py-2.5 text-small text-ink-3 dark:bg-surface-2">
                    <span className="flex-1">{words.packs(project.packs.length)}</span>
                    <span>{counts.length === 0 ? words.noFindings : counts.join(' · ')}</span>
                </p>
            </section>
        </AssetsProject>
    );
}

function Empty({ manage, onCreate }: { manage: boolean; onCreate: () => void }) {
    const { t } = useI18n();
    const words = t.clothing.list;
    return (
        <div className="flex flex-col gap-3">
            <div className="card flex flex-col items-center gap-2.5 bg-[radial-gradient(var(--grid-dot)_1px,transparent_1px)] bg-size-[18px_18px] px-6 py-12 text-center">
                <span className="grid size-13 place-items-center rounded-[16px] border border-line bg-surface-2 text-ink-2">
                    <Shirt size={24} aria-hidden="true" />
                </span>
                <h2 className="text-state">{words.emptyTitle}</h2>
                <p className="max-w-[52ch] text-body text-ink-2">
                    {manage ? words.emptyLead : words.emptyReadOnly}
                </p>
            </div>
            {manage && (
                <div className="grid grid-cols-2 items-start gap-3 max-md:grid-cols-1">
                    <section className="card flex flex-col gap-2 p-4.5">
                        <span className="grid size-9 place-items-center rounded-control border border-line bg-surface-2 text-ink-2">
                            <Plus size={18} aria-hidden="true" />
                        </span>
                        <h3 className="text-card">{words.startTitle}</h3>
                        <p className="text-ui text-ink-2">{words.startLead}</p>
                        <div className="mt-2">
                            <Button tone="ink" icon={Plus} onClick={onCreate}>
                                {words.create}
                            </Button>
                        </div>
                    </section>
                    <section className="card flex flex-col gap-2 p-4.5 pb-1.5">
                        <span className="grid size-9 place-items-center rounded-control border border-line bg-surface-2 text-ink-2">
                            <FolderInput size={18} aria-hidden="true" />
                        </span>
                        <h3 className="text-card">{words.takeOverTitle}</h3>
                        <p className="text-ui text-ink-2">{words.takeOverLead}</p>
                        <Candidates />
                    </section>
                </div>
            )}
        </div>
    );
}

/** The clothing resources found in the server folder, each with a button to take it over. */
function Candidates({ onDone }: { onDone?: () => void }) {
    const { t, format } = useI18n();
    const words = t.clothing.list;
    const client = useQueryClient();
    const navigate = useNavigate();
    const candidates = useQuery(clothingCandidatesQuery);
    const [single, setSingle] = useState(false);
    const take = useMutation({
        mutationFn: (path: string) => takeOverResource(path, single),
        onSuccess: (taken) => {
            void client.invalidateQueries({ queryKey: ['clothing'] });
            onDone?.();
            void navigate({ to: '/clothing/$id', params: { id: taken.view.project.id } });
        },
    });
    if (candidates.isPending) {
        return <div className="skeleton h-24 rounded-box" aria-busy="true" />;
    }
    if (candidates.isError) {
        return <Notice tone="danger">{errorMessage(t, candidates.error)}</Notice>;
    }
    const free = candidates.data.filter((candidate) => !candidate.managed);
    return (
        <div className="-mx-4.5 mt-1.5 flex flex-col border-t border-line">
            {free.length > 0 && (
                <div className="flex items-start gap-2.5 border-b border-line px-4.5 py-3">
                    <Checkbox
                        id="clothing-single-pack"
                        checked={single}
                        onChange={(event) => setSingle(event.currentTarget.checked)}
                    />
                    <label htmlFor="clothing-single-pack" className="flex flex-col gap-0.5">
                        <span className="text-ui font-medium">{words.singlePack}</span>
                        <span className={single ? 'text-small text-warning' : 'text-small text-ink-3'}>
                            {words.singlePackAbout}
                        </span>
                    </label>
                </div>
            )}
            {free.length === 0 && <p className="px-4.5 py-3 text-small text-ink-3">{words.noCandidates}</p>}
            {free.map((candidate) => (
                <div
                    key={candidate.path}
                    className="flex items-center gap-3 border-t border-line px-4.5 py-2.5 first:border-t-0"
                >
                    <span className="flex min-w-0 flex-1 flex-col">
                        <span className="truncate font-mono text-small font-medium">{candidate.path}</span>
                        <span className="text-meta text-ink-3">
                            {words.candidate(
                                format.number(candidate.models),
                                format.number(candidate.textures),
                                format.number(candidate.ymts),
                            )}
                        </span>
                    </span>
                    <Button
                        size="sm"
                        pending={take.isPending && take.variables === candidate.path}
                        disabled={take.isPending}
                        onClick={() => take.mutate(candidate.path)}
                    >
                        {words.take}
                    </Button>
                </div>
            ))}
            {take.isError && (
                <div className="px-4.5 pb-3">
                    <Notice tone="danger">{errorMessage(t, take.error)}</Notice>
                </div>
            )}
        </div>
    );
}

function TakeOverDialog({ onClose }: { onClose: () => void }) {
    const { t } = useI18n();
    const words = t.clothing.list;
    return (
        <Dialog
            title={words.takeOverTitle}
            onClose={onClose}
            footer={
                <Button tone="ghost" onClick={onClose}>
                    {t.common.close}
                </Button>
            }
        >
            <p className="text-body text-ink-2">{words.takeOverLead}</p>
            <Candidates onDone={onClose} />
        </Dialog>
    );
}

function NewProjectDialog({ onClose }: { onClose: () => void }) {
    const { t } = useI18n();
    const words = t.clothing.list;
    const client = useQueryClient();
    const navigate = useNavigate();
    const [resource, setResource] = useState('');
    const [category, setCategory] = useState('[clothes]');
    const [target, setTarget] = useState<ClothingTarget>('legacy');
    const create = useMutation({
        mutationFn: createClothingProject,
        onSuccess: (view) => {
            void client.invalidateQueries({ queryKey: ['clothing'] });
            onClose();
            void navigate({ to: '/clothing/$id', params: { id: view.project.id } });
        },
    });
    return (
        <Dialog
            title={words.newTitle}
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button
                        tone="ink"
                        icon={Plus}
                        pending={create.isPending}
                        disabled={resource.trim() === ''}
                        onClick={() =>
                            create.mutate({ resource: resource.trim(), category: category.trim(), target })
                        }
                    >
                        {words.create}
                    </Button>
                </>
            }
        >
            <TextField
                label={words.resourceName}
                hint={words.resourceHint}
                value={resource}
                onChange={(event) => setResource(event.currentTarget.value)}
            />
            <TextField
                label={words.category}
                hint={words.categoryHint}
                value={category}
                onChange={(event) => setCategory(event.currentTarget.value)}
            />
            <div className="flex flex-col gap-1.5">
                <span className="text-ui font-medium">{words.target}</span>
                <Segmented
                    label={words.target}
                    choices={['legacy', 'enhanced', 'both'] as const}
                    value={target}
                    words={t.clothing.targets}
                    onChange={setTarget}
                />
            </div>
            {create.isError && <Notice tone="danger">{errorMessage(t, create.error)}</Notice>}
        </Dialog>
    );
}

/** Clothing is off: what it does, the owner's button, and what turning it on changes. */
function Off({ locked }: { locked: boolean }) {
    const { t } = useI18n();
    const words = t.clothing.off;
    const me = useMe();
    // A node's features are its own panel's: the switch here is this Observer's.
    const onNode = useCurrentPlace().node !== null;
    const client = useQueryClient();
    const turn = useMutation({
        mutationFn: () => switchFeature('clothing', true),
        onSuccess: (list) => {
            client.setQueryData(featuresQuery.queryKey, list);
            void client.invalidateQueries({ queryKey: ['clothing'] });
        },
    });
    return (
        <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,26rem)_minmax(0,1fr)]">
            <section className="card flex flex-col gap-3 p-5 max-md:p-4">
                <h2 className="flex items-center gap-2 text-body font-semibold">
                    <span className="led led-off" aria-hidden="true" />
                    {words.title}
                </h2>
                <p className="text-small text-pretty text-ink-2">{words.about}</p>
                {locked ? (
                    <Notice>{words.locked}</Notice>
                ) : onNode ? (
                    <Notice>{t.shell.node.featureThere}</Notice>
                ) : me.isOwner ? (
                    <Button
                        tone="ink"
                        icon={Power}
                        className="self-start"
                        pending={turn.isPending}
                        onClick={() => turn.mutate()}
                    >
                        {words.turnOn}
                    </Button>
                ) : (
                    <p className="text-small text-ink-3">{words.ownerOnly}</p>
                )}
                {turn.isError && <Notice tone="danger">{errorMessage(t, turn.error)}</Notice>}
            </section>
            <section className="card flex flex-col gap-4 p-5 max-md:p-4">
                <h2 className="card-title">{words.changes}</h2>
                <dl className="flex flex-col gap-3.5">
                    {words.points.map((point) => (
                        <div key={point.title} className="flex flex-col gap-0.5">
                            <dt className="text-small font-semibold text-ink">{point.title}</dt>
                            <dd className="text-small text-pretty text-ink-2">{point.text}</dd>
                        </div>
                    ))}
                </dl>
            </section>
        </div>
    );
}
