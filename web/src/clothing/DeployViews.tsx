import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { RotateCcw, Server, Undo2 } from 'lucide-react';
import { useState } from 'react';

import {
    clothingDeploymentsQuery,
    clothingProjectQuery,
    clothingTrashQuery,
    clothingVersionsQuery,
    restoreClothingVersion,
    restoreFromTrash,
    rollBackClothing,
} from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { DeployOutcome } from '../api/generated/clothing/DeployOutcome';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage } from './AssetImage';
import { CompareVersions } from './CompareVersions';
import { Growth } from './Growth';
import { lookOf, positionsOf } from './project';

const OUTCOME_TONES = {
    placed: 'neutral',
    started: 'success',
    failed: 'danger',
    rolledBack: 'warning',
    rollBackAsked: 'neutral',
    notStarted: 'warning',
} as const satisfies Record<DeployOutcome, 'neutral' | 'success' | 'danger' | 'warning'>;

/** Keeps the page's project in step with what a change answered, and the lists that follow it. */
const useSettle = (id: string) => {
    const client = useQueryClient();
    return (view: ClothingProjectView) => {
        client.setQueryData(clothingProjectQuery(id).queryKey, view);
        void client.invalidateQueries({ queryKey: ['clothing', 'project', id] });
        void client.invalidateQueries({ queryKey: ['clothing'], exact: true });
    };
};

/**
 * Where the resource stands for the next start of FXServer, what changed since the version in place,
 * the deployments so far, and the way back to the previous version while one is in place.
 */
export function ChangesView({
    view,
    manage,
    deploy,
}: {
    view: ClothingProjectView;
    manage: boolean;
    deploy: boolean;
}) {
    const { t, format, locale } = useI18n();
    const words = t.clothing.changes;
    const id = view.project.id;
    const settle = useSettle(id);
    const versions = useQuery(clothingVersionsQuery(id));
    const deployments = useQuery(clothingDeploymentsQuery(id));
    const [discarding, setDiscarding] = useState(false);
    const rollback = useMutation({ mutationFn: () => rollBackClothing(id), onSuccess: settle });
    const discard = useMutation({
        mutationFn: (version: number) => restoreClothingVersion(id, version),
        onSuccess: (next) => {
            settle(next);
            setDiscarding(false);
        },
    });
    const deployed = versions.data?.find((version) => version.deployed) ?? null;
    const latest = deployments.data?.[0];
    const canRollBack =
        deploy &&
        latest !== undefined &&
        (latest.outcome === 'placed' || latest.outcome === 'started' || latest.outcome === 'notStarted');
    const positions = positionsOf(view);
    const look = lookOf(view, t, locale);
    const changed = view.project.items.filter((item) => view.changed.includes(item.id));
    const { state } = view;

    return (
        <div className="flex flex-col gap-4">
            <section className="card">
                <div className="flex flex-wrap items-start justify-between gap-x-5 gap-y-3 p-4.5 max-md:p-4">
                    <div className="flex min-w-0 flex-[1_1_320px] flex-col gap-1.5">
                        <h2 className="flex items-center gap-2.5 text-state">
                            <span
                                aria-hidden="true"
                                className={cn(
                                    'size-2.5 rounded-pill bg-ink-3',
                                    state.state === 'ready' && 'bg-accent',
                                    state.state === 'deployed' && 'bg-success',
                                    (state.state === 'failed' || state.state === 'inError') && 'bg-danger',
                                    state.state === 'heldByErrors' && 'bg-warning-fill',
                                )}
                            />
                            {words.title[state.state]}
                        </h2>
                        <p className="text-ui text-pretty text-ink-2">
                            {state.state === 'building'
                                ? words.building(state.version, state.done, state.total)
                                : state.state === 'ready'
                                  ? words.ready(
                                        state.version,
                                        format.timestamp(state.builtAt, { seconds: false }),
                                    )
                                  : state.state === 'heldByErrors'
                                    ? words.held(state.errors, state.ready)
                                    : state.state === 'failed'
                                      ? words.failed(
                                            state.version,
                                            format.timestamp(state.at, { seconds: false }),
                                        )
                                      : state.state === 'deployed'
                                        ? words.deployed(
                                              state.version,
                                              format.timestamp(state.at, { seconds: false }),
                                          )
                                        : state.state === 'inError'
                                          ? words.inError(
                                                state.version,
                                                format.timestamp(state.since, { seconds: false }),
                                            )
                                          : state.state === 'rollingBack'
                                            ? words.rollingBack(
                                                  state.version,
                                                  format.timestamp(state.since, { seconds: false }),
                                              )
                                            : words.new}
                        </p>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        {canRollBack && (
                            <Button
                                tone="ghost"
                                icon={RotateCcw}
                                title={words.rollbackAbout}
                                pending={rollback.isPending}
                                onClick={() => rollback.mutate()}
                            >
                                {words.rollback}
                            </Button>
                        )}
                        {manage && deployed !== null && changed.length > 0 && (
                            <Button tone="ghost" icon={Undo2} onClick={() => setDiscarding(true)}>
                                {words.discard}
                            </Button>
                        )}
                    </div>
                </div>
                <ul className="border-t border-line">
                    {words.steps.map((step) => (
                        <li
                            key={step}
                            className="flex items-start gap-2.5 border-t border-line px-4.5 py-2.5 text-ui text-ink-2 first:border-t-0"
                        >
                            <Server size={15} className="mt-0.5 flex-none text-ink-3" aria-hidden="true" />
                            {step}
                        </li>
                    ))}
                </ul>
            </section>
            {rollback.isError && <Notice tone="danger">{errorMessage(t, rollback.error)}</Notice>}

            <section className="card">
                <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 border-b border-line px-4.5 py-3.5">
                    <h2 className="card-title">{words.changedTitle}</h2>
                    <span className="text-small text-ink-3">
                        {deployed === null ? words.neverDeployed : words.since(deployed.number)}
                    </span>
                </div>
                {changed.length === 0 ? (
                    <p className="px-4.5 py-6 text-center text-ui text-ink-3">{words.nothingChanged}</p>
                ) : (
                    <ul>
                        {changed.slice(0, 60).map((item) => {
                            const position = positions[item.id];
                            return (
                                <li
                                    key={item.id}
                                    className="flex items-center gap-3 border-t border-line px-4.5 py-2 first:border-t-0"
                                >
                                    <span className="relative size-9 flex-none overflow-hidden rounded-sm border border-line bg-surface-2">
                                        <AssetImage
                                            digest={look(item).thumb}
                                            className="absolute inset-0 size-full object-cover"
                                        />
                                    </span>
                                    <span className="flex min-w-0 flex-1 flex-col">
                                        <span className="truncate text-ui font-medium">
                                            {item.kind === 'dummy' ? t.clothing.reserved : item.label}
                                        </span>
                                        <span className="text-meta text-ink-3">
                                            {words.where(
                                                t.clothing.slots[item.slot],
                                                position === undefined ? '—' : t.clothing.position(position),
                                                t.clothing.genders[item.gender],
                                            )}
                                        </span>
                                    </span>
                                </li>
                            );
                        })}
                        {changed.length > 60 && (
                            <li className="border-t border-line px-4.5 py-2.5 text-small text-ink-3">
                                {t.clothing.findingsView.more(changed.length - 60)}
                            </li>
                        )}
                    </ul>
                )}
            </section>

            <section className="card">
                <h2 className="border-b border-line px-4.5 py-3.5 card-title">{words.deploymentsTitle}</h2>
                {deployments.isPending ? (
                    <div className="skeleton m-4 h-16 rounded-box" aria-busy="true" />
                ) : deployments.isError ? (
                    <div className="p-4">
                        <Notice tone="danger">{errorMessage(t, deployments.error)}</Notice>
                    </div>
                ) : deployments.data.length === 0 ? (
                    <p className="px-4.5 py-6 text-center text-ui text-ink-3">{words.noDeployments}</p>
                ) : (
                    <ul>
                        {deployments.data.map((deployment) => (
                            <li
                                key={`${deployment.version}-${deployment.at}`}
                                className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line px-4.5 py-2.5 first:border-t-0"
                            >
                                <span className="w-10 flex-none font-mono text-ui font-semibold">
                                    v{deployment.version}
                                </span>
                                <span className="flex-1 text-ui text-ink-2">
                                    {format.timestamp(deployment.at, { seconds: false })}
                                </span>
                                <Chip tone={OUTCOME_TONES[deployment.outcome]}>
                                    {words.outcomes[deployment.outcome]}
                                </Chip>
                            </li>
                        ))}
                    </ul>
                )}
            </section>

            {discarding && deployed !== null && (
                <Dialog
                    title={words.discardTitle}
                    onClose={() => setDiscarding(false)}
                    footer={
                        <>
                            <Button tone="ghost" onClick={() => setDiscarding(false)}>
                                {t.common.cancel}
                            </Button>
                            <Button
                                tone="danger"
                                icon={Undo2}
                                pending={discard.isPending}
                                onClick={() => discard.mutate(deployed.number)}
                            >
                                {words.discardConfirm(deployed.number)}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-ink-2">
                        {words.discardAbout(changed.length, deployed.number)}
                    </p>
                    {discard.isError && <Notice tone="danger">{errorMessage(t, discard.error)}</Notice>}
                </Dialog>
            )}
        </div>
    );
}

/** Every version of the resource, each one to go back to, and the garments deleted, each one to put back. */
export function HistoryView({ view, manage }: { view: ClothingProjectView; manage: boolean }) {
    const { t, format } = useI18n();
    const words = t.clothing.history;
    const id = view.project.id;
    const settle = useSettle(id);
    const versions = useQuery(clothingVersionsQuery(id));
    const trash = useQuery(clothingTrashQuery(id));
    const restore = useMutation({
        mutationFn: (version: number) => restoreClothingVersion(id, version),
        onSuccess: settle,
    });
    const putBack = useMutation({
        mutationFn: (entry: string) => restoreFromTrash(id, entry),
        onSuccess: settle,
    });
    const failure = restore.error ?? putBack.error;

    return (
        <div className="flex flex-col gap-4">
            {failure !== null && <Notice tone="danger">{errorMessage(t, failure)}</Notice>}
            {versions.data !== undefined && <Growth versions={versions.data} />}
            {versions.data !== undefined && <CompareVersions project={id} versions={versions.data} />}
            <section className="card">
                <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 border-b border-line px-4.5 py-3.5">
                    <h2 className="card-title">{words.versions}</h2>
                    <span className="text-small text-ink-3">{words.versionsAbout}</span>
                </div>
                {versions.isPending ? (
                    <div className="skeleton m-4 h-24 rounded-box" aria-busy="true" />
                ) : versions.isError ? (
                    <div className="p-4">
                        <Notice tone="danger">{errorMessage(t, versions.error)}</Notice>
                    </div>
                ) : (
                    <ul>
                        {versions.data.map((version) => (
                            <li
                                key={version.number}
                                className="flex flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-line px-4.5 py-2.5 first:border-t-0"
                            >
                                <span className="w-10 flex-none font-mono text-ui font-semibold">
                                    v{version.number}
                                </span>
                                <span className="flex min-w-0 flex-[1_1_240px] flex-col">
                                    <span className="flex flex-wrap items-center gap-2 text-ui font-medium">
                                        {format.timestamp(version.at, { seconds: false })}
                                        {version.head && <Chip tone="accent">{words.head}</Chip>}
                                        {version.deployed && <Chip tone="success">{words.inPlace}</Chip>}
                                    </span>
                                    <span className="text-meta text-pretty text-ink-3">
                                        {words.by(
                                            version.by,
                                            t.clothing.causes(version.cause),
                                            version.items,
                                        )}
                                    </span>
                                </span>
                                {manage && !version.head && (
                                    <Button
                                        size="sm"
                                        icon={RotateCcw}
                                        pending={restore.isPending && restore.variables === version.number}
                                        disabled={restore.isPending}
                                        onClick={() => restore.mutate(version.number)}
                                    >
                                        {words.restore}
                                    </Button>
                                )}
                            </li>
                        ))}
                    </ul>
                )}
                <p className="rounded-b-card border-t border-line bg-bg-subtle px-4.5 py-2.5 text-small text-ink-3 dark:bg-surface-2">
                    {words.restoreAbout}
                </p>
            </section>

            <section className="card">
                <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 border-b border-line px-4.5 py-3.5">
                    <h2 className="card-title">{words.trash}</h2>
                    <span className="text-small text-ink-3">{words.trashAbout}</span>
                </div>
                {trash.isPending ? (
                    <div className="skeleton m-4 h-16 rounded-box" aria-busy="true" />
                ) : trash.isError ? (
                    <div className="p-4">
                        <Notice tone="danger">{errorMessage(t, trash.error)}</Notice>
                    </div>
                ) : trash.data.length === 0 ? (
                    <p className="px-4.5 py-6 text-center text-ui text-ink-3">{words.emptyTrash}</p>
                ) : (
                    <ul>
                        {trash.data.map((entry) => (
                            <li
                                key={entry.id}
                                className="flex items-center gap-3 border-t border-line px-4.5 py-2 first:border-t-0"
                            >
                                <span className="relative size-9 flex-none overflow-hidden rounded-sm border border-line bg-surface-2">
                                    <AssetImage
                                        digest={
                                            entry.item.textures.find((texture) => texture.asset !== null)
                                                ?.asset ?? null
                                        }
                                        className="absolute inset-0 size-full object-cover"
                                    />
                                </span>
                                <span className="flex min-w-0 flex-1 flex-col">
                                    <span className="truncate text-ui font-medium">{entry.item.label}</span>
                                    <span className="text-meta text-pretty text-ink-3">
                                        {words.deleted(
                                            t.clothing.slots[entry.item.slot],
                                            format.timestamp(entry.at, { seconds: false }),
                                            entry.by,
                                        )}
                                    </span>
                                </span>
                                {manage && (
                                    <Button
                                        size="sm"
                                        icon={RotateCcw}
                                        pending={putBack.isPending && putBack.variables === entry.id}
                                        disabled={putBack.isPending}
                                        onClick={() => putBack.mutate(entry.id)}
                                    >
                                        {words.putBack}
                                    </Button>
                                )}
                            </li>
                        ))}
                    </ul>
                )}
            </section>
        </div>
    );
}
