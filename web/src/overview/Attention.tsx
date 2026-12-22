import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { Link, type LinkProps } from '@tanstack/react-router';
import {
    ArrowRight,
    DatabaseBackup,
    EyeOff,
    HardDrive,
    MemoryStick,
    ShieldAlert,
    SquareTerminal,
    TrendingUp,
    Users,
    Zap,
    type LucideIcon,
} from 'lucide-react';
import { useId, type ReactNode } from 'react';

import { copiesOf } from '../api/backups';
import { resourcesQuery, signaturesQuery, summaryQuery } from '../api/drops';
import type { Alert } from '../api/generated/Alert';
import { Permission } from '../api/generated/Permission';
import { growthQuery } from '../api/metrics';
import { consoleFindingsQuery } from '../api/server';
import { allows, useMe } from '../auth/me';
import { backupTrouble, latestBackupsQuery } from '../backups/trouble';
import { buttonVariants } from '../components/Button';
import { Chip } from '../components/Chip';
import { useAlerts } from '../diagnostics/alerts';
import { crashOf } from '../diagnostics/crash';
import { Code, crashWords } from '../diagnostics/words';
import { formatRate, signedPercent } from '../drops/words';
import type { Messages } from '../i18n/en';
import { formatClock, formatDay, zoneDate } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useNow } from '../lib/useNow';
import { DISK_DANGER, fullDisk } from '../metrics/disk';
import { useLiveMetrics } from '../metrics/live';
import { useSchedule } from '../schedule/context';
import { ListingHelp } from '../server/ListingHelp';
import { usePeriodEvents } from './data';
import type { Period } from './period';

type Tone = 'warning' | 'danger';

/**
 * Something that needs a look: an alert of the last 24 hours, a backup or a disk as they are now, or
 * what got worse over the period.
 */
export type AttentionItem = {
    key: string;
    /** When it happened, written in the time column; nothing for a trend. */
    time: string | null;
    tone: Tone;
    icon: LucideIcon;
    chip: string;
    sentence: ReactNode;
    facts: string[];
    /** Where it is told in full. */
    link: { label: string; to: LinkProps['to']; search?: LinkProps['search']; hash?: string } | null;
    /** For an alert: what its row tells, as the Diagnostics page has it. */
    alert?: Alert;
};

/**
 * What needs a look, alerts first, newest first: crashes and hangs, shells the tree started, a
 * server the server list cannot reach; then, for who may read them, a backup that failed, a disk
 * nearly full, unexpected drops that rise, new crash signatures and the change they followed,
 * players who crash again and again, a resource that kicks more, errors in the console since the
 * start, and memory or handles that keep growing.
 */
export const useAttention = (period: Period): AttentionItem[] => {
    const { t, locale, format } = useI18n();
    const words = t.overview.attention;
    const me = useMe();
    // Every time of the Overview reads the server's clock.
    const zone = useSchedule().zone ?? 'UTC';
    const drops = allows(me, Permission.DropsView);
    const alerts = useAlerts();
    const summary = useQuery({ ...summaryQuery(period), enabled: drops, placeholderData: keepPreviousData });
    const signatures = useQuery({
        ...signaturesQuery(period),
        enabled: drops,
        placeholderData: keepPreviousData,
    });
    const resources = useQuery({
        ...resourcesQuery(period),
        enabled: drops,
        placeholderData: keepPreviousData,
    });
    const events = usePeriodEvents(period);
    const findings = useQuery({ ...consoleFindingsQuery, enabled: allows(me, Permission.ConsoleView) });
    const growth = useQuery(growthQuery);
    const seesBackups = allows(me, Permission.BackupsView);
    const { data: runs } = useQuery({ ...latestBackupsQuery, enabled: seesBackups });
    const backups = seesBackups ? runs : undefined;
    const { recent } = useLiveMetrics();
    const now = useNow(60_000);
    const stability = (hash?: string) => ({
        to: '/statistics/stability' as const,
        search: period === '24h' ? { range: '24h' as const } : undefined,
        hash,
    });
    const when = (instant: string) =>
        zoneDate(instant, zone) === zoneDate(now, zone)
            ? formatClock(locale, instant, zone)
            : formatDay(locale, instant, zone, { weekday: false });

    const diagnostics = allows(me, Permission.DiagnosticsView);
    const items: AttentionItem[] = alerts.map((alert) => {
        const crash = crashOf(alert);
        return {
            ...describe(t, alert),
            time: formatClock(locale, alert.lastAt, zone),
            alert,
            link:
                crash === null || !diagnostics
                    ? null
                    : { label: words.links.diagnostics, to: '/diagnostics', search: { crash } },
        };
    });

    const toBackups = { label: t.nav.backups, to: '/backups' as const };
    const backup = backupTrouble(backups?.runs ?? [], now);
    if (backup !== null) {
        const { stored, total } = copiesOf(backup);
        const failed = backup.copies.filter((copy) => copy.state === 'failed');
        const why = failed.length > 0 || backup.error === null ? '' : ` ${t.backups.problems[backup.error]}`;
        items.push({
            key: `backup-${backup.id}`,
            time: when(backup.finishedAt ?? backup.startedAt),
            tone: backup.outcome === 'failed' ? 'danger' : 'warning',
            icon: DatabaseBackup,
            chip: words.chips.backup,
            sentence:
                backup.outcome === 'partial'
                    ? words.backupPartial(stored, total)
                    : `${words.backupFailed}${why}`,
            facts: failed.map(({ destination, error }) =>
                words.copyFailed(
                    destination,
                    error === null ? t.backups.destinations.failed : t.backups.short[error],
                ),
            ),
            link: toBackups,
        });
    }
    const copy = backups?.stateCopy;
    if (copy?.late === true) {
        items.push({
            key: 'state-copy',
            time: null,
            tone: 'warning',
            icon: DatabaseBackup,
            chip: words.chips.backup,
            sentence: words.stateCopyLate(copy.at === null ? null : when(copy.at)),
            facts: [],
            link: null,
        });
    }

    const measures = {
        label: words.links.measures,
        to: '/statistics' as const,
        search: { tab: 'measures' as const },
    };
    const disk = fullDisk(recent);
    if (disk !== null) {
        items.push({
            key: 'disk',
            time: null,
            tone: disk.free < DISK_DANGER ? 'danger' : 'warning',
            icon: HardDrive,
            chip: words.chips.disk,
            sentence: words.diskFull(format.bytes(disk.free), format.bytes(disk.total)),
            facts: [],
            link: measures,
        });
    }

    const unexpected = summary.data?.tiles.find((tile) => tile.kind === 'unexpected')?.trend ?? null;
    if (unexpected?.verdict === 'rising' && unexpected.now !== null && unexpected.before !== null) {
        items.push({
            key: 'drops-rising',
            time: null,
            tone: 'warning',
            icon: TrendingUp,
            chip: words.chips.rising,
            sentence: words.dropsRising(
                unexpected.change === null ? '' : signedPercent(locale, unexpected.change),
                formatRate(locale, unexpected.now),
                formatRate(locale, unexpected.before),
            ),
            facts: [],
            link: { label: words.links.stability, ...stability() },
        });
    }

    const waves = events.data?.events ?? [];
    const links = events.data?.links ?? [];
    for (const entry of (signatures.data?.signatures ?? [])
        .filter((each) => each.new)
        .toSorted((a, b) => b.drops - a.drops)
        .slice(0, 2)) {
        const wave = waves.find(
            (event) => event.detail.kind === 'crashWave' && event.detail.signatureId === entry.id,
        );
        const link =
            wave === undefined ? undefined : links.find((each) => each.wave === wave.key && !each.dismissed);
        const name = entry.label ?? entry.signature;
        items.push({
            key: `signature-${entry.id}`,
            time: when(entry.firstSeen),
            tone: 'warning',
            icon: Zap,
            chip: words.chips.newCrash,
            sentence: (
                <>
                    {name !== null && (
                        <>
                            <Code>{name}</Code> ·{' '}
                        </>
                    )}
                    {words.newCrash(entry.drops, entry.players)}
                    {link !== undefined && <> {words.afterChange(format.duration(link.after), link.names)}</>}
                </>
            ),
            facts: [],
            link: { label: words.links.signatures, ...stability('drops-signatures') },
        });
    }

    const repeat = summary.data?.repeatCrashers.length ?? 0;
    if (repeat > 0) {
        items.push({
            key: 'repeat-crashers',
            time: null,
            tone: 'warning',
            icon: Users,
            chip: words.chips.crashAgain,
            sentence: words.repeat(repeat),
            facts: [],
            link: { label: words.links.stability, ...stability() },
        });
    }

    const kicking = (resources.data?.resources ?? []).find(
        (entry) => entry.resource !== null && entry.trend.verdict === 'rising',
    );
    if (kicking !== undefined && kicking.resource !== null) {
        items.push({
            key: `kicking-${kicking.resource}`,
            time: null,
            tone: 'warning',
            icon: TrendingUp,
            chip: words.chips.kicks,
            sentence: (
                <>
                    <Code>{kicking.resource}</Code>{' '}
                    {words.kicking(
                        kicking.kicks,
                        kicking.trend.change === null ? '' : signedPercent(locale, kicking.trend.change),
                    )}
                </>
            ),
            facts: [],
            link: { label: words.links.kicking, ...stability('drops-resources') },
        });
    }

    const errors = (findings.data?.findings ?? [])
        .filter((finding) => finding.severity === 'error')
        .reduce((sum, finding) => sum + finding.count, 0);
    if (errors > 0) {
        const named = (findings.data?.resources ?? [])
            .filter((resource) => resource.errors > 0)
            .slice(0, 3)
            .map((resource) => resource.resource);
        items.push({
            key: 'console-errors',
            time: null,
            tone: 'warning',
            icon: SquareTerminal,
            chip: words.chips.errors,
            sentence: words.errors(errors, named),
            facts: [],
            link: { label: words.links.findings, to: '/findings' },
        });
    }

    const memory = growth.data?.private ?? null;
    if (memory?.leak === true) {
        items.push({
            key: 'memory',
            time: null,
            tone: 'warning',
            icon: MemoryStick,
            chip: words.chips.memory,
            sentence: words.memory(format.bytes(memory.perHour)),
            facts: [],
            link: measures,
        });
    }
    const handles = growth.data?.handles ?? null;
    if (handles?.leak === true) {
        items.push({
            key: 'handles',
            time: null,
            tone: 'warning',
            icon: HardDrive,
            chip: words.chips.handles,
            sentence: words.handles(format.number(Math.round(handles.perHour))),
            facts: [],
            link: measures,
        });
    }
    return items;
};

/** What needs a look over the period, or that nothing does: the alerts, then what got worse. */
export function Attention({ period }: { period: Period }) {
    const { t } = useI18n();
    const words = t.overview.attention;
    const items = useAttention(period);
    const titleId = useId();
    const over = t.overview.period.over[period];
    const alerts = items.some((item) => item.alert !== undefined);
    return (
        <section className="card" aria-labelledby={titleId}>
            <div className="card-head wrap-push">
                <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                    <ShieldAlert size={14} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <h2 id={titleId} className="text-card text-ink">
                    {words.title}
                </h2>
                {items.length > 0 && (
                    <span className="text-meta text-ink-3" data-push>
                        {words.meta(items.length, over)}
                    </span>
                )}
            </div>
            {items.length === 0 ? (
                <p className="px-5 py-4 text-ui text-ink-3 max-md:px-4">{words.nothing(over)}</p>
            ) : (
                <ol className="flex flex-col px-5 py-1.5 max-md:px-4" aria-label={words.title}>
                    {items.map((item) => (
                        <AttentionRow key={item.key} item={item} />
                    ))}
                </ol>
            )}
            <AttentionFooter alerts={alerts} />
        </section>
    );
}

function AttentionRow({ item }: { item: AttentionItem }) {
    const { alert, facts, time } = item;
    return (
        <li className="grid grid-cols-[46px_minmax(0,1fr)_auto] items-baseline gap-x-3.5 gap-y-1 border-b border-line py-2.75 last:border-b-0 max-md:grid-cols-[minmax(0,1fr)]">
            <span
                className={cn(
                    'font-mono text-meta text-ink-3 tabular-nums',
                    time === null && 'max-md:hidden',
                )}
            >
                {alert === undefined ? time : <time dateTime={alert.lastAt}>{time}</time>}
            </span>
            <div className="min-w-0">
                <p className="text-nav leading-[1.6] text-pretty text-ink-2 [overflow-wrap:anywhere]">
                    <Chip tone={item.tone} icon={item.icon} className="mr-1.5">
                        {item.chip}
                    </Chip>
                    {item.sentence}
                </p>
                {facts.length > 0 && <p className="mt-0.5 text-meta text-ink-3">{facts.join(' · ')}</p>}
                {alert?.kind === 'notListed' && <ListingHelp />}
            </div>
            {item.link !== null ? (
                <Link
                    to={item.link.to}
                    search={item.link.search}
                    hash={item.link.hash}
                    className="inline-flex items-center gap-1.25 text-ui font-medium whitespace-nowrap text-ink underline-offset-2 hover:underline max-md:min-h-11"
                >
                    {item.link.label}
                    <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                </Link>
            ) : null}
        </li>
    );
}

/**
 * What the card covers, and with alerts the way to the Diagnostics page, or why the account cannot
 * open it.
 */
function AttentionFooter({ alerts }: { alerts: boolean }) {
    const { t } = useI18n();
    const me = useMe();
    return (
        <div className="flex flex-wrap items-center gap-2 rounded-b-card border-t border-line bg-bg-subtle py-2 pr-3 pl-5 text-meta text-ink-3 max-md:pl-4">
            <span className="mr-auto min-h-8 content-center">{t.overview.attention.foot}</span>
            {!alerts ? null : allows(me, Permission.DiagnosticsView) ? (
                <Link
                    to="/diagnostics"
                    className={cn(buttonVariants({ tone: 'ghost', size: 'sm' }), 'ml-auto max-md:w-full')}
                >
                    {t.alerts.open}
                    <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                </Link>
            ) : (
                // Disabled but still reachable, so that the keyboard finds why.
                <button
                    type="button"
                    aria-disabled="true"
                    title={t.alerts.needsPermission}
                    className={cn(
                        buttonVariants({ tone: 'ghost', size: 'sm' }),
                        'ml-auto cursor-not-allowed opacity-45 max-md:w-full',
                    )}
                >
                    {t.alerts.open}
                    <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                    <span className="sr-only">{t.alerts.needsPermission}</span>
                </button>
            )}
        </div>
    );
}

/** An alert in words: its chip, its sentence and the facts after its time. */
const describe = (t: Messages, alert: Alert): AttentionItem => {
    const base = { key: alert.key, time: null, link: null };
    const crash = alert.crash;
    if (alert.kind === 'notListed') {
        return {
            ...base,
            tone: 'warning',
            icon: EyeOff,
            chip: t.alerts.notListed,
            sentence: t.alerts.unreachable,
            facts: alert.count > 1 ? [t.alerts.times(alert.count)] : [],
        };
    }
    if (alert.kind === 'shell' || crash === null) {
        return {
            ...base,
            tone: 'warning',
            icon: SquareTerminal,
            chip: t.alerts.securityAlert,
            sentence: (
                <>
                    {t.alerts.shellStarted} <Code>{alert.name ?? '?'}</Code>
                </>
            ),
            facts: [
                alert.count > 1 ? t.alerts.times(alert.count) : null,
                alert.parent === null ? null : t.alerts.parent(alert.parent),
                t.alerts.leftRunning,
            ].filter((fact) => fact !== null),
        };
    }
    const said = { ...base, ...crashWords(t, alert.kind, crash) };
    if (alert.kind === 'hang') {
        return { ...said, facts: crash.snapshot ? [t.alerts.snapshot] : [] };
    }
    return {
        ...said,
        facts: [
            crash.groupCount > 1 ? t.alerts.inDays(crash.groupCount) : null,
            crash.thread === null ? null : t.alerts.thread(crash.thread),
        ].filter((fact) => fact !== null),
    };
};
