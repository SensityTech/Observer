import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CalendarClock, ImageDown, ScanSearch } from 'lucide-react';
import { useId, useRef, useState } from 'react';

import type { ServerState } from '../api/generated/ServerState';
import type { TextureAsked } from '../api/generated/TextureAsked';
import type { TextureFile } from '../api/generated/TextureFile';
import type { ToolRun } from '../api/generated/ToolRun';
import type { ToolView } from '../api/generated/ToolView';
import { launchQuery } from '../api/launch';
import {
    planTextures,
    scopeKey,
    stageTextures,
    toolsQuery,
    undoTextures,
    unstageTextures,
    withRun,
} from '../api/tools';
import { Button } from '../components/Button';
import { Card } from '../components/Card';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useServerStatus } from '../server/context';
import { FilesCard, type Outcome } from './FilesCard';

/** The longest sides offered, as `TEXTURE_SIDES` lists them. */
const SIDES = ['4096', '2048', '1024', '512'] as const;
type Side = (typeof SIDES)[number];

/** The most files one plan takes, as `MAX_TEXTURE_FILES` of the domain: the API refuses more. */
const MAX_FILES = 500;

/** The states the tools write in, as Observer checks them: FXServer neither runs nor is about to. */
const STOPPED: ReadonlySet<ServerState> = new Set(['stopped', 'crashLoop']);

/** Whether FXServer's name for a heavy file is a texture dictionary's. */
export const isTextureDictionary = (file: string) => file.toLowerCase().endsWith('.ytd');

/**
 * The texture optimiser under the heavy files: the longest side, the plan of the files ticked, its
 * staging for the next start, and the dictionaries it made lighter, each undone with FXServer
 * stopped.
 */
export function TexturesCard({ view, ticked }: { view: ToolView; ticked: TextureAsked[] }) {
    const { t, format } = useI18n();
    const words = t.tools.textures;
    const id = useId();
    const queryClient = useQueryClient();
    const { status } = useServerStatus();
    const blocked =
        status === null ? t.tools.stateUnknown : STOPPED.has(status.state) ? null : t.tools.stopFirst;
    const launch = useQuery(launchQuery);
    // Refused by the API as well: the texture layout of Enhanced is not measured.
    const enhanced = launch.data?.settings.edition === 'fivemEnhanced';
    const [side, setSide] = useState<Side>('2048');
    const [notice, setNotice] = useState<Outcome | null>(null);
    const [undoNotice, setUndoNotice] = useState<Outcome | null>(null);
    const undoNoticeRef = useRef<HTMLDivElement>(null);
    const reportRun = view.lastRun?.textures != null ? view.lastRun : view.lastReport;
    const report = reportRun?.textures ?? null;
    const plan = reportRun?.plan ?? null;
    const halved = reportRun?.summary?.fixable ?? 0;
    const staged = view.staged;
    const stagedHere = staged !== null && staged.plan === plan;
    // A start wrote this plan: it says what was done, no longer what to do.
    const written = reportRun?.mode === 'fix' ? reportRun : null;
    // A later start dropped this plan unwritten, its files changed since: it is to plan again.
    const dropped =
        reportRun !== null &&
        reportRun.mode === 'report' &&
        view.lastRun !== null &&
        view.lastRun.id > reportRun.id &&
        view.lastRun.mode === 'fix' &&
        view.lastRun.plan === null;
    const tooMany = ticked.length > MAX_FILES;

    const refresh = () => void queryClient.invalidateQueries({ queryKey: toolsQuery.queryKey });
    const took = (run: ToolRun) => {
        queryClient.setQueryData(toolsQuery.queryKey, (current) =>
            current === undefined ? current : withRun(current, run),
        );
        refresh();
    };

    const planning = useMutation({
        mutationFn: () => planTextures({ files: ticked, maxSide: Number(side) }),
        onMutate: () => setNotice(null),
        onSuccess: (run) => {
            took(run);
            const files = run.textures?.files.filter((file) => file.left === null).length ?? 0;
            setNotice(
                run.outcome === 'done'
                    ? { tone: 'success', message: words.planned(run.summary?.fixable ?? 0, files) }
                    : { tone: 'warning', message: run.summary?.problem ?? words.planned(0, 0) },
            );
        },
        onError: (error) => setNotice({ tone: 'danger', message: errorMessage(t, error) }),
    });
    const stage = useMutation({
        mutationFn: stageTextures,
        onMutate: () => setNotice(null),
        onSuccess: (tools) => {
            queryClient.setQueryData(toolsQuery.queryKey, tools);
            setNotice({ tone: 'success', message: words.stagedNow(halved) });
        },
        onError: (error) => {
            refresh();
            setNotice({ tone: 'danger', message: errorMessage(t, error) });
        },
    });
    const unstage = useMutation({
        mutationFn: unstageTextures,
        onMutate: () => setNotice(null),
        onSuccess: (tools) => queryClient.setQueryData(toolsQuery.queryKey, tools),
        onError: (error) => setNotice({ tone: 'danger', message: errorMessage(t, error) }),
    });
    const undo = useMutation({
        mutationFn: undoTextures,
        onMutate: () => setUndoNotice(null),
        onSuccess: (run) => {
            took(run);
            setUndoNotice({
                tone: 'success',
                message: t.tools.changes.undone(run.summary?.filesRestored ?? 0),
            });
        },
        onError: (error) => {
            refresh();
            setUndoNotice({ tone: 'danger', message: errorMessage(t, error) });
        },
    });
    const busy = planning.isPending || stage.isPending || unstage.isPending || undo.isPending;
    const planned = report?.files ?? [];
    const kept = planned.filter((file) => file.left === null);
    const saved = kept.reduce((sum, file) => sum + (file.memory - file.plannedMemory), 0);

    return (
        <>
            <Card id={`${id}-plan`} icon={ImageDown} title={words.title} flush>
                <div className="flex flex-col gap-4 px-5 py-4 max-md:px-4">
                    <p className="max-w-3xl text-ui text-ink-2">{words.about}</p>
                    {enhanced && <Notice tone="warning">{words.enhanced}</Notice>}
                    <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
                        <span className="flex flex-wrap items-center gap-2">
                            <span className="text-small font-medium text-ink-2" aria-hidden="true">
                                {words.side}
                            </span>
                            <Segmented
                                label={words.side}
                                choices={SIDES}
                                value={side}
                                words={{
                                    4096: words.pixels(4096),
                                    2048: words.pixels(2048),
                                    1024: words.pixels(1024),
                                    512: words.pixels(512),
                                }}
                                onChange={setSide}
                            />
                        </span>
                        <span className="text-small text-ink-3 tabular-nums">
                            {ticked.length === 0
                                ? words.noneTicked
                                : tooMany
                                  ? words.tooMany(ticked.length, MAX_FILES)
                                  : words.ticked(ticked.length)}
                        </span>
                        <Button
                            size="sm"
                            icon={ScanSearch}
                            className="ml-auto max-md:ml-0"
                            pending={planning.isPending}
                            disabled={busy || enhanced || tooMany || ticked.length === 0}
                            onClick={() => planning.mutate()}
                        >
                            {words.plan}
                        </Button>
                    </div>
                    {notice !== null && <Notice tone={notice.tone}>{notice.message}</Notice>}
                </div>
                {report !== null && reportRun !== null && (
                    <section aria-labelledby={`${id}-report`} className="border-t border-line">
                        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 px-5 pt-4 pb-2 max-md:px-4">
                            <h3 id={`${id}-report`} className="text-ui font-semibold text-ink">
                                {words.report}
                            </h3>
                            <span className="text-small text-ink-3 tabular-nums">
                                {words.reportMeta(
                                    words.pixels(report.maxSide),
                                    format.timestamp(reportRun.finishedAt ?? reportRun.startedAt),
                                )}
                            </span>
                        </div>
                        <div className={cn(table.scroll, 'rounded-none')}>
                            <table className={table.table}>
                                <caption className="sr-only">{words.caption}</caption>
                                <thead>
                                    <tr>
                                        <th scope="col" className={table.th}>
                                            {words.file}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {words.textures}
                                        </th>
                                        <th scope="col" className={cn(table.th, 'text-right')}>
                                            {words.weight}
                                        </th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {planned.map((file) => (
                                        <PlannedRow key={`${file.resource}/${file.file}`} file={file} />
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-line px-5 py-3 max-md:px-4">
                            <span className="mr-auto text-small text-ink-2 tabular-nums">
                                {words.totals(halved, kept.length, format.bytes(saved))}
                            </span>
                            {dropped ? (
                                <span className="text-small text-ink-2">{words.dropped}</span>
                            ) : written !== null ? (
                                <span className="text-small text-ink-2">
                                    {words.written(
                                        written.summary?.filesChanged ?? 0,
                                        format.timestamp(written.finishedAt ?? written.startedAt),
                                    )}
                                </span>
                            ) : stagedHere ? (
                                <>
                                    <span className="text-small text-ink-2">
                                        {words.staged(staged.stagedBy, format.timestamp(staged.stagedAt))}
                                    </span>
                                    <Button
                                        size="sm"
                                        tone="ghost"
                                        pending={unstage.isPending}
                                        disabled={busy}
                                        onClick={() => unstage.mutate()}
                                    >
                                        {words.unstage}
                                    </Button>
                                </>
                            ) : (
                                halved > 0 &&
                                plan !== null && (
                                    <>
                                        {staged !== null && (
                                            <span className="text-small text-ink-3">{words.otherStaged}</span>
                                        )}
                                        <Button
                                            size="sm"
                                            tone="ink"
                                            icon={CalendarClock}
                                            pending={stage.isPending}
                                            disabled={busy}
                                            onClick={() => stage.mutate(plan)}
                                        >
                                            {words.stage}
                                        </Button>
                                    </>
                                )
                            )}
                        </div>
                    </section>
                )}
                {report === null && staged !== null && (
                    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-line px-5 py-3 max-md:px-4">
                        <span className="mr-auto text-small text-ink-2">
                            {words.staged(staged.stagedBy, format.timestamp(staged.stagedAt))}
                        </span>
                        <Button
                            size="sm"
                            tone="ghost"
                            pending={unstage.isPending}
                            disabled={busy}
                            onClick={() => unstage.mutate()}
                        >
                            {words.unstage}
                        </Button>
                    </div>
                )}
            </Card>
            <FilesCard
                view={view}
                blocked={blocked}
                busy={busy}
                pending={undo.isPending && undo.variables !== undefined ? scopeKey(undo.variables) : null}
                notice={undoNotice}
                noticeRef={undoNoticeRef}
                onUndo={(scope) => undo.mutate(scope)}
            />
        </>
    );
}

/** One file of a plan: where it is, its textures over the side, and its weight before and after. */
function PlannedRow({ file }: { file: TextureFile }) {
    const { t, format } = useI18n();
    const words = t.tools.textures;
    return (
        <tr className={table.row}>
            <td className={cn(table.td, 'min-w-56 align-top')}>
                <span className={cn(table.mono, 'whitespace-normal [overflow-wrap:anywhere]')}>
                    {file.path ?? file.file}
                </span>
                <div className={table.sub}>
                    <span className="font-mono">{file.resource}</span>
                </div>
            </td>
            <td className={cn(table.td, 'min-w-64 align-top')}>
                {file.left !== null ? (
                    <span className="flex flex-col gap-1 text-small whitespace-normal text-ink-2">
                        <Chip>{words.left[file.left.kind]}</Chip>
                        {file.left.kind === 'unreadable' && (
                            <span className="font-mono text-meta text-ink-3 [overflow-wrap:anywhere]">
                                {file.left.error}
                            </span>
                        )}
                    </span>
                ) : null}
                {file.textures.length > 0 && (
                    <ul className="flex flex-col gap-1">
                        {file.textures.map((texture) => (
                            <li key={texture.name} className="flex flex-col">
                                <span className="font-mono text-small text-ink">
                                    {texture.name}{' '}
                                    <span className="text-meta text-ink-3">{texture.format}</span>
                                </span>
                                <span className="font-mono text-meta text-ink-3 tabular-nums">
                                    {texture.levels > 0
                                        ? words.texture(
                                              texture.width,
                                              texture.height,
                                              texture.newWidth,
                                              texture.newHeight,
                                          )
                                        : words.kept(texture.width, texture.height)}
                                </span>
                            </li>
                        ))}
                    </ul>
                )}
            </td>
            <td className={cn(table.td, 'text-right align-top whitespace-nowrap tabular-nums')}>
                {file.memory === 0
                    ? '—'
                    : file.left === null
                      ? words.weighs(format.bytes(file.memory), format.bytes(file.plannedMemory))
                      : format.bytes(file.memory)}
            </td>
        </tr>
    );
}
