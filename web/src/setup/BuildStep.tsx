import { useMutation, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
    Check,
    CircleCheck,
    CircleX,
    Download,
    FolderInput,
    Info,
    Package,
    type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode, type Ref } from 'react';

import { catalogQuery, neverRan, selectBuild } from '../api/artifacts';
import { ApiError } from '../api/client';
import { prerequisitesQuery } from '../api/serverSetup';
import type { BuildPlatform } from '../api/generated/BuildPlatform';
import type { CatalogEntry } from '../api/generated/CatalogEntry';
import type { ServerProgram } from '../api/generated/ServerProgram';
import { useArtifacts } from '../artifacts/context';
import { supportTone } from '../artifacts/support';
import { Button, buttonVariants } from '../components/Button';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useLinkState } from '../live/context';
import { ImportDialog, InstallDialog, JobCard, UseDialog, type Outcome } from '../pages/ArtifactsPage';
import { StepActions } from './StepActions';
import { StepPage } from './StepPage';
import '../i18n/en/serverSetup';

type Open =
    | { kind: 'install'; entry: CatalogEntry }
    | { kind: 'import'; initial?: { folder: string; build: string } }
    | { kind: 'use'; build: number };

/**
 * The build FXServer starts: the one selected, or the one Cfx.re recommends to install, with the
 * other ways to get one. Installs and imports run with the FXServer builds page's own dialogs and
 * job card. The step may be skipped: the settings save without a build, only FXServer cannot start.
 */
export function BuildStep({
    titleRef,
    banner,
    program,
    inFolder,
    onBack,
    onContinue,
}: {
    titleRef: Ref<HTMLHeadingElement>;
    banner?: ReactNode;
    /** The program of the edition the setup saves: the builds of another one are not offered. */
    program: ServerProgram;
    /** The server folder, when a build of `program` lies in it. */
    inFolder: string | null;
    onBack: () => void;
    onContinue: () => void;
}) {
    const { t } = useI18n();
    const words = t.serverSetup.build;
    const link = useLinkState();
    const { status: live } = useArtifacts();
    const moving = live !== null && live.program !== program;
    const status = moving ? null : live;
    const catalog = useQuery(catalogQuery);
    const [open, setOpen] = useState<Open | null>(null);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const notice = useRef<HTMLDivElement>(null);
    // A job that ended before the step opened is the FXServer builds page's to show, not this setup's.
    const [earlierJob] = useState(() =>
        status?.job?.state === 'running' ? null : (status?.job?.id ?? null),
    );
    if (outcome?.until !== undefined && status !== null && outcome.until(status)) {
        setOutcome(null);
    }
    // A dialog closed by its own button leaves the keyboard nowhere, its trigger gone with the
    // choice it offered: the keyboard goes to the notice saying what came of it.
    useEffect(() => {
        if (outcome !== null && document.activeElement === document.body) {
            notice.current?.focus();
        }
    }, [outcome]);
    const close = () => setOpen(null);
    const done = (message: string, until?: Outcome['until']) => {
        setOpen(null);
        setOutcome({ tone: 'success', message, until });
    };

    // A catalog of the program before the move lists builds of no use to this one.
    const builds = catalog.data?.program === program ? catalog.data.builds : [];
    const direct = useMutation({
        mutationFn: (build: number) =>
            selectBuild({ build, apply: 'nextStart', confirmKvpRollback: false, allowEndOfLife: false }),
        onSuccess: (_, build) => done(t.artifacts.use.done.nextStart(String(build))),
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    // Before FXServer ever ran, there is no restart to time: the build is taken at once. One past its
    // end of life still asks, as the FXServer builds page does.
    const use = (build: number) => {
        const endOfLife = builds.find((entry) => entry.build === build)?.support === 'endOfLife';
        if (status !== null && neverRan(status) && !endOfLife) {
            direct.mutate(build);
        } else {
            setOpen({ kind: 'use', build });
        }
    };
    const recommended = builds.find((entry) => entry.recommended) ?? null;
    const latest = builds.find((entry) => entry.latest) ?? null;
    // Cfx.re recommends no cfx-server build: the one it lists is its latest.
    const cfxServer = program === 'cfxServer';
    const offered = cfxServer ? latest : recommended;
    const installReason =
        catalog.isPending || (catalog.data !== undefined && catalog.data.program !== program)
            ? words.catalogLoading
            : catalog.isError
              ? catalog.error instanceof ApiError && catalog.error.code === 'catalog_unreadable'
                  ? words.catalogUnreadable
                  : words.catalogFailed
              : offered === null || offered.availability.kind !== 'downloadable'
                ? cfxServer
                    ? words.noLatest
                    : words.noRecommended
                : status?.installed.some((build) => build.build === offered.build)
                  ? (cfxServer ? words.latestInstalled : words.recommendedInstalled)(String(offered.build))
                  : status?.job?.state === 'running'
                    ? t.errors.job_running
                    : null;
    const selected = status?.selected ?? null;
    const usable =
        status?.installed.filter((build) => build.health.kind === 'valid' && build.build !== selected) ?? [];
    const job = status?.job ?? null;
    const shownJob = job !== null && job.id !== earlierJob ? job : null;

    return (
        <>
            <StepPage
                step="build"
                titleRef={titleRef}
                title={t.serverSetup.headings.build}
                lead={cfxServer ? words.leadLatest : words.lead}
                banner={banner}
                actions={
                    <StepActions onBack={onBack}>
                        {selected === null && (
                            <Button tone="ghost" onClick={onContinue}>
                                {words.skip}
                            </Button>
                        )}
                        <Button tone="ink" disabled={selected === null} onClick={onContinue}>
                            {t.serverSetup.continue}
                        </Button>
                    </StepActions>
                }
            >
                <div className="flex max-w-250 flex-col gap-6">
                    {outcome !== null && (
                        <Notice ref={notice} tabIndex={-1} tone={outcome.tone}>
                            {outcome.message}
                        </Notice>
                    )}
                    {status === null ? (
                        <p
                            className="text-body text-ink-3"
                            aria-busy={link === 'live' || link === 'connecting'}
                        >
                            {moving
                                ? words.moving
                                : link === 'live' || link === 'connecting'
                                  ? t.artifacts.loading
                                  : words.unknown}
                        </p>
                    ) : (
                        <>
                            {inFolder !== null && selected === null && (
                                <section
                                    aria-label={words.inFolder}
                                    className="card flex flex-col gap-3 p-5 max-md:p-4"
                                >
                                    <span className="flex flex-wrap items-center gap-2">
                                        <b className="text-card text-ink">{words.inFolder}</b>
                                        <Chip tone="accent">{words.inFolderBadge}</Chip>
                                    </span>
                                    <p className="text-small text-ink-2">{words.inFolderDetail(inFolder)}</p>
                                    <span>
                                        <Button
                                            tone="ink"
                                            icon={FolderInput}
                                            onClick={() =>
                                                setOpen({
                                                    kind: 'import',
                                                    initial: {
                                                        folder: inFolder,
                                                        // Its files say no number: the one Cfx.re lists now may not be it.
                                                        build: '',
                                                    },
                                                })
                                            }
                                        >
                                            {words.importThis}
                                        </Button>
                                    </span>
                                </section>
                            )}
                            {selected !== null ? (
                                <BuildCard
                                    label={words.selectedBuild}
                                    build={selected}
                                    entry={builds.find((entry) => entry.build === selected) ?? null}
                                    detail={words.startsFromIt}
                                    chosen
                                />
                            ) : offered !== null ? (
                                <BuildCard
                                    label={cfxServer ? words.latestBuild : words.recommendedBuild}
                                    build={offered.build}
                                    entry={offered}
                                    detail={(cfxServer ? words.latestFor : words.recommendedFor)(
                                        t.artifacts.available.platforms[status.platform],
                                    )}
                                    note={installReason}
                                    action={
                                        installReason === null && (
                                            <Button
                                                tone="ink"
                                                icon={Download}
                                                onClick={() => setOpen({ kind: 'install', entry: offered })}
                                            >
                                                {words.install}
                                            </Button>
                                        )
                                    }
                                />
                            ) : (
                                <section className="card flex items-center gap-3.5 p-5 max-md:p-4">
                                    <span className="grid size-11 flex-none place-items-center rounded-control bg-surface-2 text-ink-2">
                                        <Package size={22} strokeWidth={1.5} aria-hidden="true" />
                                    </span>
                                    <span className="flex min-w-0 flex-col gap-1">
                                        <b className="text-card text-ink">{words.none}</b>
                                        <span className="text-small text-ink-3">{installReason}</span>
                                    </span>
                                </section>
                            )}
                            {shownJob !== null && (
                                <JobCard
                                    job={shownJob}
                                    startsNext={selected === shownJob.build && status.pending === null}
                                    onOutcome={setOutcome}
                                    onUse={use}
                                    onRetry={(build) => {
                                        const entry = builds.find((each) => each.build === build);
                                        if (entry !== undefined) {
                                            setOpen({ kind: 'install', entry });
                                        }
                                    }}
                                />
                            )}
                            {shownJob?.state === 'running' && (
                                <p className="flex items-center gap-2 text-small text-ink-3">
                                    <Info
                                        size={14}
                                        strokeWidth={1.5}
                                        className="flex-none"
                                        aria-hidden="true"
                                    />
                                    {words.goesOn}
                                </p>
                            )}
                            {usable.length > 0 && (
                                <section className="flex flex-col gap-3">
                                    <h2 className="eyebrow">{words.installed}</h2>
                                    <ul className="flex flex-wrap gap-2 max-md:flex-col max-md:items-stretch">
                                        {usable.map((build) => (
                                            <li key={build.build} className="flex flex-col">
                                                <Button
                                                    size="sm"
                                                    pending={
                                                        direct.isPending && direct.variables === build.build
                                                    }
                                                    disabled={direct.isPending}
                                                    onClick={() => use(build.build)}
                                                >
                                                    {words.use(String(build.build))}
                                                </Button>
                                            </li>
                                        ))}
                                    </ul>
                                </section>
                            )}
                            <section className="flex flex-col gap-3">
                                <h2 className="eyebrow">
                                    {selected === null ? words.otherWays : words.change}
                                </h2>
                                <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,18rem),1fr))] gap-3">
                                    <Way
                                        icon={FolderInput}
                                        title={words.importTitle}
                                        detail={words.importDetail}
                                    >
                                        <Button size="sm" onClick={() => setOpen({ kind: 'import' })}>
                                            {words.choose}
                                        </Button>
                                    </Way>
                                    <Way
                                        icon={Package}
                                        title={words.anotherTitle}
                                        detail={
                                            latest !== null &&
                                            recommended !== null &&
                                            latest.build > recommended.build
                                                ? words.latestIs(String(latest.build))
                                                : words.anotherDetail
                                        }
                                    >
                                        <Link to="/artifacts" className={buttonVariants({ size: 'sm' })}>
                                            {words.seeAll}
                                        </Link>
                                    </Way>
                                </div>
                            </section>
                            {cfxServer && (
                                <BeforeFirstStart platform={status.platform} longPath={status.longPath} />
                            )}
                        </>
                    )}
                </div>
            </StepPage>
            {status !== null && open?.kind === 'install' && (
                <InstallDialog entry={open.entry} status={status} onClose={close} onDone={done} />
            )}
            {status !== null && open?.kind === 'use' && (
                <UseDialog
                    build={open.build}
                    status={status}
                    catalog={catalog.data ?? null}
                    onClose={close}
                    onDone={done}
                />
            )}
            {open?.kind === 'import' && <ImportDialog initial={open.initial} onClose={close} onDone={done} />}
        </>
    );
}

/** A build with what the catalog says of it: the one selected, or the one Cfx.re recommends. */
function BuildCard({
    label,
    build,
    entry,
    detail,
    chosen = false,
    note,
    action,
}: {
    label: string;
    build: number;
    entry: CatalogEntry | null;
    detail: string;
    chosen?: boolean;
    note?: string | null;
    action?: ReactNode;
}) {
    const { t } = useI18n();
    const words = t.serverSetup.build;
    const available = t.artifacts.available;
    return (
        <section aria-label={label} className="card flex flex-col gap-3 p-5 max-md:p-4">
            <div className="flex flex-wrap items-center gap-3.5">
                <span
                    className={cn(
                        'grid size-11 flex-none place-items-center rounded-control',
                        chosen ? 'bg-success-soft text-success' : 'bg-accent-soft text-accent-ink',
                    )}
                >
                    <Package size={22} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <span className="flex min-w-48 flex-1 flex-col gap-1">
                    <span className="flex flex-wrap items-center gap-2">
                        <span className="font-mono text-figure-sm text-ink">{build}</span>
                        {chosen && (
                            <Chip tone="success" icon={Check}>
                                {words.selected}
                            </Chip>
                        )}
                        {entry?.recommended === true && <Chip tone="accent">{available.recommended}</Chip>}
                        {entry !== null && entry.support !== 'unknown' && (
                            <Chip tone={supportTone(entry.support)}>{available.supports[entry.support]}</Chip>
                        )}
                    </span>
                    <span className="text-small text-ink-3">{detail}</span>
                </span>
                {action}
            </div>
            {note && <p className="text-small text-ink-3">{note}</p>}
        </section>
    );
}

/** Another way to get a build, with the button that takes it. */
/**
 * What cfx-server needs from the host before it first starts, as far as Observer can check it: the
 * Visual C++ runtime Cfx.re asks for on Windows, paths short enough, and a builds folder it can
 * write in.
 */
function BeforeFirstStart({ platform, longPath }: { platform: BuildPlatform; longPath: number | null }) {
    const { t, format } = useI18n();
    const words = t.serverSetup.build;
    const checks = useQuery(prerequisitesQuery);
    if (checks.data === undefined) {
        return null;
    }
    const runtime = checks.data.vcRuntime;
    const version = runtime === null ? '' : `${runtime.major}.${runtime.minor}`;
    const rows = [
        ...(platform === 'windows'
            ? [
                  {
                      ok: runtime?.enough === true,
                      title:
                          runtime === null
                              ? words.vcMissing
                              : runtime.enough
                                ? words.vcInstalled(version)
                                : words.vcTooOld(version),
                      detail: runtime?.enough === true ? words.vcEnough : words.vcNeeded,
                  },
                  {
                      ok: longPath === null,
                      title: longPath === null ? words.pathsShort : words.pathsLong,
                      detail:
                          longPath === null
                              ? words.pathsShortDetail
                              : words.pathsLongDetail(format.number(longPath)),
                  },
              ]
            : []),
        {
            ok: checks.data.buildsWritable,
            title: checks.data.buildsWritable ? words.writable : words.notWritable,
            detail: checks.data.buildsWritable ? words.writableDetail : words.notWritableDetail,
        },
    ];
    return (
        <section className="flex flex-col gap-3">
            <h2 className="eyebrow">{words.before}</h2>
            <ul className="card flex flex-col p-0">
                {rows.map((row) => (
                    <li
                        key={row.title}
                        className="flex items-start gap-3 border-t border-line px-5 py-3.5 first:border-t-0 max-md:px-4"
                    >
                        {row.ok ? (
                            <CircleCheck
                                size={16}
                                strokeWidth={2}
                                className="mt-0.5 flex-none text-success"
                                aria-hidden="true"
                            />
                        ) : (
                            <CircleX
                                size={16}
                                strokeWidth={2}
                                className="mt-0.5 flex-none text-danger-ink"
                                aria-hidden="true"
                            />
                        )}
                        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                            <span className="text-body font-medium text-ink">{row.title}</span>
                            <span className="text-small text-ink-3">{row.detail}</span>
                        </span>
                    </li>
                ))}
            </ul>
            {rows.some((row) => !row.ok) && (
                <span>
                    <Button size="sm" pending={checks.isFetching} onClick={() => void checks.refetch()}>
                        {words.checkAgain}
                    </Button>
                </span>
            )}
        </section>
    );
}

function Way({
    icon: Icon,
    title,
    detail,
    children,
}: {
    icon: LucideIcon;
    title: string;
    detail: string;
    children: ReactNode;
}) {
    return (
        <div className="card flex items-center gap-3.5 p-4">
            <span className="grid size-9 flex-none place-items-center rounded-control bg-surface-2 text-ink-2">
                <Icon size={18} strokeWidth={1.5} aria-hidden="true" />
            </span>
            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <b className="text-ui font-semibold text-ink">{title}</b>
                <span className="text-small text-ink-3">{detail}</span>
            </span>
            <span className="flex-none">{children}</span>
        </div>
    );
}
