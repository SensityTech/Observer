import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Archive, Download, FileArchive, Pin, PinOff, RefreshCw, Trash2 } from 'lucide-react';
import { useId, useState } from 'react';

import {
    buildArchiveQuery,
    importIntoArchive,
    lookAtCatalog,
    pinArchived,
    removeArchived,
} from '../api/buildArchive';
import { installBuild } from '../api/artifacts';
import type { ArchivedBuild } from '../api/generated/ArchivedBuild';
import type { ArchiveStatus } from '../api/generated/ArchiveStatus';
import type { ArtifactsStatus } from '../api/generated/ArtifactsStatus';
import type { InstallFailure } from '../api/generated/InstallFailure';
import { Permission } from '../api/generated/Permission';
import type { PolicyDay } from '../api/generated/PolicyDay';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Card } from '../components/Card';
import { Checkbox } from '../components/Checkbox';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { downloadFigures, ProgressBar } from '../components/Progress';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import '../i18n/en/buildArchive';

type Done = (message: string) => void;

const day = (instant: string) => instant.slice(0, 10);
const policyDay = (date: PolicyDay | null) => (date?.kind === 'at' ? day(date.at) : null);

/**
 * Observer's build archive, for the program of the server shown: the builds it keeps, whether
 * Cfx.re still offers each, and the download under way. A kept build installs from here.
 */
export function ArchiveCard({ status, onDone }: { status: ArtifactsStatus; onDone: Done }) {
    const { t, format } = useI18n();
    const me = useMe();
    const id = useId();
    const queryClient = useQueryClient();
    const words = t.buildArchive;
    const archive = useQuery(buildArchiveQuery);
    const canManage = allows(me, Permission.ArtifactsManage);
    const [open, setOpen] = useState<{ kind: 'import' } | { kind: 'remove'; build: ArchivedBuild } | null>(
        null,
    );
    const answer = (saved: ArchiveStatus) => queryClient.setQueryData(buildArchiveQuery.queryKey, saved);
    const look = useMutation({ mutationFn: lookAtCatalog, onSuccess: answer });
    const pin = useMutation({
        mutationFn: (build: ArchivedBuild) => pinArchived(build.program, build.build, !build.pinned),
        onSuccess: answer,
    });
    const install = useMutation({
        mutationFn: (build: number) => installBuild(build, false),
        onSuccess: (_, build) => onDone(t.artifacts.available.started(String(build))),
    });
    const data = archive.data;
    const builds = data?.builds.filter((build) => build.program === status.program) ?? [];
    const jobRunning = status.job?.state === 'running';
    const budget =
        data !== undefined && data.settings.budgetGib > 0 ? data.settings.budgetGib * 1024 ** 3 : null;

    return (
        <Card
            id={id}
            icon={Archive}
            title={words.title}
            flush
            meta={
                data === undefined
                    ? undefined
                    : budget === null
                      ? words.used(format.bytes(data.bytes))
                      : words.usedOf(format.bytes(data.bytes), format.bytes(budget))
            }
            aside={
                <>
                    {me.isOwner && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={FileArchive}
                            onClick={() => setOpen({ kind: 'import' })}
                        >
                            {words.import}
                        </Button>
                    )}
                    {canManage && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={RefreshCw}
                            pending={look.isPending}
                            onClick={() => look.mutate()}
                        >
                            {words.look}
                        </Button>
                    )}
                </>
            }
        >
            <div className="flex flex-col gap-3 border-b border-line px-5 py-3.5 max-md:px-4">
                <p className="text-small text-pretty text-ink-3">{words.intro}</p>
                {data?.settings.mode === 'off' && <Notice>{words.off}</Notice>}
                {data?.check?.failed && <Notice tone="warning">{words.checkFailed}</Notice>}
                {data !== undefined && data.check !== null && data.check.overBudget > 0 && (
                    <Notice tone="warning">{words.overBudget(format.number(data.check.overBudget))}</Notice>
                )}
                {data?.job != null && (
                    <div className="flex flex-col gap-1.5" aria-live="polite">
                        <p className="text-ui text-ink-2">
                            {words.jobs[data.job.kind](String(data.job.build))}
                            {data.job.queued > 0 && ` · ${words.queued(format.number(data.job.queued))}`}
                        </p>
                        {data.job.download !== null && data.job.step === 'download' ? (
                            <ProgressBar
                                label={words.jobs[data.job.kind](String(data.job.build))}
                                valueText={downloadFigures(t, format, data.job.download).join(' · ')}
                                share={
                                    data.job.download.total > 0
                                        ? data.job.download.received / data.job.download.total
                                        : null
                                }
                            />
                        ) : (
                            <p className="text-meta text-ink-3">{t.artifacts.job.steps[data.job.step]}</p>
                        )}
                    </div>
                )}
                {data?.last != null && data.job === null && data.last.failure !== null && (
                    <Notice tone="warning">
                        {words.lastFailed(String(data.last.build), failureWords(t, data.last.failure))}
                    </Notice>
                )}
                {look.isError && <Notice tone="danger">{errorMessage(t, look.error)}</Notice>}
                {pin.isError && <Notice tone="danger">{errorMessage(t, pin.error)}</Notice>}
                {install.isError && <Notice tone="danger">{errorMessage(t, install.error)}</Notice>}
            </div>
            {archive.isPending ? (
                <div className="flex flex-col gap-3 p-5" aria-busy="true">
                    <span className="sr-only">{words.loading}</span>
                    <span className="skeleton w-1/2" />
                </div>
            ) : archive.isError ? (
                <p className="p-5 text-body text-ink-3 max-md:p-4">{errorMessage(t, archive.error)}</p>
            ) : builds.length === 0 ? (
                <p className="p-5 text-body text-ink-3 max-md:p-4">{words.empty}</p>
            ) : (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <thead>
                            <tr>
                                <th className={table.th}>{t.artifacts.available.build}</th>
                                <th className={table.th}>{words.kept}</th>
                                <th className={table.th}>{words.cfx}</th>
                                <th className={table.th}>{t.artifacts.available.size}</th>
                                <th className={cn(table.th, 'text-right')}>{t.artifacts.available.action}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {builds.map((build) => {
                                const installed = status.installed.some((each) => each.build === build.build);
                                const supportEnds = policyDay(build.endOfSupport);
                                return (
                                    <tr key={build.build} className={table.row}>
                                        <td className={table.td}>
                                            <div className={table.mono}>{build.build}</div>
                                            {build.pinned && (
                                                <div className={table.sub}>
                                                    <Pin size={12} strokeWidth={1.5} aria-hidden="true" />
                                                    {words.pinned}
                                                </div>
                                            )}
                                        </td>
                                        <td className={table.td}>
                                            <div className="whitespace-nowrap">{words.kinds[build.kind]}</div>
                                            <div className={table.sub}>
                                                <span className="whitespace-nowrap">
                                                    {words.sources[build.source]} · {day(build.keptAt)}
                                                </span>
                                            </div>
                                        </td>
                                        <td className={table.td}>
                                            {build.offered ? (
                                                <Chip tone="success">{words.offered}</Chip>
                                            ) : (
                                                <Chip tone="warning">{words.noLongerOffered}</Chip>
                                            )}
                                            {supportEnds !== null && (
                                                <div className={table.sub}>
                                                    <span className="whitespace-nowrap">
                                                        {words.supportEnds(supportEnds)}
                                                    </span>
                                                </div>
                                            )}
                                        </td>
                                        <td className={cn(table.td, 'whitespace-nowrap tabular-nums')}>
                                            {format.bytes(build.bytes)}
                                        </td>
                                        <td className={cn(table.td, 'text-right')}>
                                            <div className="flex justify-end gap-1.5 whitespace-nowrap">
                                                {installed ? (
                                                    <span className="self-center text-small text-ink-3">
                                                        {t.artifacts.available.isInstalled}
                                                    </span>
                                                ) : (
                                                    canManage && (
                                                        <Button
                                                            size="sm"
                                                            icon={Download}
                                                            disabled={jobRunning}
                                                            title={
                                                                jobRunning ? t.errors.job_running : undefined
                                                            }
                                                            pending={
                                                                install.isPending &&
                                                                install.variables === build.build
                                                            }
                                                            onClick={() => install.mutate(build.build)}
                                                        >
                                                            {words.install}
                                                        </Button>
                                                    )
                                                )}
                                                {canManage && (
                                                    <Button
                                                        size="sm"
                                                        tone="ghost"
                                                        icon={build.pinned ? PinOff : Pin}
                                                        pending={pin.isPending && pin.variables === build}
                                                        aria-label={
                                                            build.pinned
                                                                ? words.unpinBuild(String(build.build))
                                                                : words.pinBuild(String(build.build))
                                                        }
                                                        onClick={() => pin.mutate(build)}
                                                    >
                                                        {build.pinned ? words.unpin : words.pin}
                                                    </Button>
                                                )}
                                                {canManage && (
                                                    <Button
                                                        size="sm"
                                                        tone="ghost"
                                                        icon={Trash2}
                                                        aria-label={words.removeBuild(String(build.build))}
                                                        onClick={() => setOpen({ kind: 'remove', build })}
                                                    >
                                                        {words.remove}
                                                    </Button>
                                                )}
                                            </div>
                                        </td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            )}
            {open?.kind === 'import' && (
                <ArchiveImportDialog
                    program={status.program}
                    onClose={() => setOpen(null)}
                    onDone={(saved, message) => {
                        answer(saved);
                        setOpen(null);
                        onDone(message);
                    }}
                />
            )}
            {open?.kind === 'remove' && (
                <ArchiveRemoveDialog
                    build={open.build}
                    onClose={() => setOpen(null)}
                    onDone={(saved, message) => {
                        answer(saved);
                        setOpen(null);
                        onDone(message);
                    }}
                />
            )}
        </Card>
    );
}

const failureWords = (t: ReturnType<typeof useI18n>['t'], failure: InstallFailure) =>
    failure.code === 'httpStatus'
        ? t.artifacts.job.httpStatus(failure.status)
        : t.artifacts.job.failures[failure.code];

function ArchiveImportDialog({
    program,
    onClose,
    onDone,
}: {
    program: ArtifactsStatus['program'];
    onClose: () => void;
    onDone: (saved: ArchiveStatus, message: string) => void;
}) {
    const { t } = useI18n();
    const words = t.buildArchive.importDialog;
    const [path, setPath] = useState('');
    const [build, setBuild] = useState('');
    const [touched, setTouched] = useState(false);
    const cfxServer = program === 'cfxServer';
    const valid = (cfxServer ? /^\d{1,7}$/ : /^\d{4,7}$/).test(build.trim());
    const start = useMutation({
        mutationFn: () => importIntoArchive({ program, build: Number(build.trim()), path: path.trim() }),
        onSuccess: (saved) => onDone(saved, words.started(build.trim())),
    });
    return (
        <Dialog
            title={words.title}
            onClose={onClose}
            closeOnBackdrop={path === '' && build === ''}
            onSubmit={() => {
                setTouched(true);
                if (valid && path.trim() !== '' && !start.isPending) {
                    start.mutate();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.artifacts.cancel}
                    </Button>
                    <Button type="submit" tone="ink" icon={FileArchive} pending={start.isPending}>
                        {words.confirm}
                    </Button>
                </>
            }
        >
            <p>{words.about}</p>
            <TextField
                label={words.path}
                hint={words.pathHint}
                value={path}
                spellCheck={false}
                autoCapitalize="none"
                autoComplete="off"
                inputClassName="font-mono text-ui"
                error={touched && path.trim() === '' ? t.validation.required : undefined}
                onChange={(event) => {
                    setPath(event.target.value);
                    start.reset();
                }}
            />
            <TextField
                label={t.artifacts.import.build}
                hint={cfxServer ? t.artifacts.import.cfxServerBuildHint : t.artifacts.import.buildHint}
                value={build}
                inputMode="numeric"
                autoComplete="off"
                inputClassName="font-mono"
                error={
                    touched && !valid
                        ? cfxServer
                            ? t.artifacts.import.cfxServerInvalidBuild
                            : t.artifacts.import.invalidBuild
                        : undefined
                }
                onChange={(event) => setBuild(event.target.value)}
            />
            {start.isError && <Notice tone="danger">{errorMessage(t, start.error)}</Notice>}
        </Dialog>
    );
}

function ArchiveRemoveDialog({
    build,
    onClose,
    onDone,
}: {
    build: ArchivedBuild;
    onClose: () => void;
    onDone: (saved: ArchiveStatus, message: string) => void;
}) {
    const { t, format } = useI18n();
    const words = t.buildArchive.removeDialog;
    const id = useId();
    const lastCopy = build.protected.includes('noLongerOffered');
    const [understood, setUnderstood] = useState(false);
    const remove = useMutation({
        mutationFn: () => removeArchived(build.program, build.build, lastCopy && understood),
        onSuccess: (saved) => onDone(saved, words.removed(String(build.build))),
    });
    return (
        <Dialog
            title={words.title(String(build.build))}
            role="alertdialog"
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.artifacts.cancel}
                    </Button>
                    <Button
                        tone="danger"
                        icon={Trash2}
                        pending={remove.isPending}
                        disabled={lastCopy && !understood}
                        onClick={() => remove.mutate()}
                    >
                        {words.confirm}
                    </Button>
                </>
            }
        >
            <p>{words.frees(format.bytes(build.bytes))}</p>
            {lastCopy ? (
                <label htmlFor={id} className="flex cursor-pointer items-start gap-2.5 text-ui text-ink-2">
                    <Checkbox
                        id={id}
                        checked={understood}
                        onChange={(event) => setUnderstood(event.target.checked)}
                    />
                    <span>{words.lastCopy}</span>
                </label>
            ) : (
                <p className="text-ink-3">{words.downloadedAgain}</p>
            )}
            {remove.isError && <Notice tone="danger">{errorMessage(t, remove.error)}</Notice>}
        </Dialog>
    );
}
