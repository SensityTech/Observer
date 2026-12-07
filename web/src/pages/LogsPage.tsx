import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import {
    ArrowUp,
    Bell,
    BellOff,
    Braces,
    Calendar,
    ChevronDown,
    Download,
    FileSpreadsheet,
    Pause,
    Play,
    Search,
    User,
    X,
} from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type CSSProperties, type FormEvent } from 'react';

import type { LogLine } from '../api/generated/LogLine';
import { Permission } from '../api/generated/Permission';
import type { LogExportFormat } from '../api/generated/LogExportFormat';
import { downloadLogs, logChannelsQuery, logsQuery, matchesLog, withLive, type LogFilter } from '../api/logs';
import { allows, useMe } from '../auth/me';
import { Button, buttonVariants } from '../components/Button';
import { Menu } from '../components/Menu';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { SelectField } from '../components/SelectField';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useNow } from '../lib/useNow';
import { useLinkState } from '../live/context';
import { alertSearch, canNotify, useLogAlerts } from '../logs/alerts';
import { ChannelList, ChannelSelect } from '../logs/ChannelList';
import { useLogLines } from '../logs/live';
import { LogRow, lineTime } from '../logs/LogRow';
import { PlayerFilter } from '../logs/PlayerFilter';
import { SavedSearches } from '../logs/SavedSearches';
import {
    filterOf,
    followsLive,
    LEVELS,
    MAX_SEARCH,
    parseLogsSearch,
    periodOf,
    PERIODS,
    type LogsSearch,
    type Period,
} from '../logs/search';
import { channelName, playerName } from '../logs/words';

/** Lines held while paused or off screen, at most: past it the page reads the log again. */
const MAX_LIVE = 1000;

type Live = { filter: LogFilter; lines: LogLine[] };

/** `<input type="datetime-local">`'s value for an instant, in local time. */
const localInput = (iso: string | undefined) => {
    if (iso === undefined) {
        return '';
    }
    const date = new Date(iso);
    date.setMinutes(date.getMinutes() - date.getTimezoneOffset());
    return date.toISOString().slice(0, 16);
};

/** The channels' lines as they are written, searched and narrowed to a channel, a player or a period. */
export function LogsPage() {
    const { t, format } = useI18n();
    const me = useMe();
    const client = useQueryClient();
    const navigate = useNavigate();
    const raw = useSearch({ strict: false });
    const search = useMemo(() => parseLogsSearch(raw as Record<string, unknown>), [raw]);
    // A period counts back from when the page opened or its filters last changed, which keeps the
    // query's key while it shows.
    const [anchor, setAnchor] = useState(Date.now);
    const filter = useMemo(() => filterOf(search, anchor), [search, anchor]);
    const now = useNow(60_000);
    const lines = useInfiniteQuery(logsQuery(filter));
    const channels = useQuery(logChannelsQuery);
    const link = useLinkState();
    const follows = followsLive(search);
    const [paused, setPaused] = useState(false);
    const [live, setLive] = useState<Live>({ filter, lines: [] });
    const [held, setHeld] = useState<Live>({ filter, lines: [] });
    const [unseen, setUnseen] = useState<Record<string, number>>({});
    const [fresh, setFresh] = useState<ReadonlySet<number>>(new Set());
    const [picking, setPicking] = useState(false);
    const [custom, setCustom] = useState(periodOf(search) === 'custom');
    const [draft, setDraft] = useState(search.search ?? '');
    const [typedFor, setTypedFor] = useState(search.search);
    const alerts = useLogAlerts();
    const [exportFailed, setExportFailed] = useState<string | null>(null);
    const exportAs = (kind: LogExportFormat) => {
        setExportFailed(null);
        downloadLogs(filter, kind).catch((error: unknown) => setExportFailed(errorMessage(t, error)));
    };
    const seenAlerts = alerts.seen;
    useEffect(() => {
        seenAlerts();
    }, [seenAlerts]);
    if (typedFor !== search.search) {
        setTypedFor(search.search);
        setDraft(search.search ?? '');
    }

    const loaded = lines.data?.pages.flatMap((page) => page.lines) ?? [];
    const liveLines = live.filter === filter ? live.lines : [];
    const heldLines = held.filter === filter ? held.lines : [];
    const shown = withLive(liveLines, loaded);
    const known = new Set(channels.data?.channels.map((channel) => channel.name));

    // The newest line when a topic last started: whatever was written between it and the pages
    // comes neither as an event nor in the pages, so the log is read again when they stop short.
    const unchecked = useRef<number | null>(null);
    const catchUp = () => {
        const latest = unchecked.current;
        if (latest === null || !lines.isSuccess || lines.isFetching) {
            return;
        }
        unchecked.current = null;
        if (follows && latest > (shown[0]?.id ?? 0)) {
            void lines.refetch();
        }
    };
    useEffect(() => {
        catchUp();
    });

    useLogLines(
        {
            latest: ({ latestId }) => {
                unchecked.current = Math.max(unchecked.current ?? 0, latestId ?? 0);
                catchUp();
            },
            lines: ({ lines: batch }) => {
                const newestFirst = batch.toReversed();
                const kept = follows ? newestFirst.filter((line) => matchesLog(line, filter)) : [];
                const away = newestFirst.filter((line) => !kept.includes(line));
                if (away.length > 0) {
                    setUnseen((current) => {
                        const next = { ...current };
                        for (const line of away) {
                            next[line.channel] = (next[line.channel] ?? 0) + 1;
                        }
                        return next;
                    });
                }
                if (batch.some((line) => !known.has(line.channel))) {
                    void client.invalidateQueries({ queryKey: logChannelsQuery.queryKey });
                }
                if (kept.length === 0) {
                    return;
                }
                const into = (current: Live) => ({
                    filter,
                    lines: [...kept, ...(current.filter === filter ? current.lines : [])].slice(0, MAX_LIVE),
                });
                if (paused) {
                    setHeld(into);
                } else {
                    setLive(into);
                    setFresh(new Set(kept.map((line) => line.id)));
                }
            },
        },
        allows(me, Permission.LogsPrivate),
    );

    const go = (next: LogsSearch) => {
        setAnchor(Date.now());
        void navigate({ to: '/logs', search: next });
    };
    const pickChannel = (channel: string | null) => {
        setUnseen((current) => {
            const next = { ...current };
            if (channel === null) {
                return {};
            }
            delete next[channel];
            return next;
        });
        go({ ...search, channel: channel ?? undefined });
    };
    const pickPlayer = (license: string | undefined) => {
        setPicking(false);
        go({ ...search, player: license });
    };
    const pickPeriod = (period: Period) => {
        if (period === 'custom') {
            setCustom(true);
            return;
        }
        setCustom(false);
        go({ ...search, period: period === 'day' ? undefined : period, since: undefined, until: undefined });
    };
    const showHeld = () => {
        setLive((current) => ({
            filter,
            lines: [...heldLines, ...(current.filter === filter ? current.lines : [])].slice(0, MAX_LIVE),
        }));
        setFresh(new Set(heldLines.map((line) => line.id)));
        setHeld({ filter, lines: [] });
        setPaused(false);
    };
    const applySearch = (event: FormEvent) => {
        event.preventDefault();
        const text = draft.trim();
        go({ ...search, search: text === '' ? undefined : text });
    };

    const playerLine =
        search.player === undefined
            ? undefined
            : shown
                  .flatMap((line) => [line.player, line.target])
                  .find((player) => player?.license === search.player);
    const playerShown =
        search.player === undefined ? null : playerLine ? playerName(t, playerLine) : search.player;
    const current = search.channel ?? null;
    const channelInfo = channels.data?.channels.find((channel) => channel.name === current);
    const today = new Date(now);
    const time = (at: string) => lineTime(at, format.timestamp, today);
    const wide = shown.some((line) => time(line.at).length > 8);
    const narrowed =
        search.channel !== undefined ||
        search.player !== undefined ||
        search.search !== undefined ||
        search.level !== undefined;
    const state =
        link !== 'live'
            ? { tone: 'neutral' as const, words: t.logs.linkDown }
            : !follows
              ? { tone: 'neutral' as const, words: t.logs.notLive }
              : paused
                ? { tone: 'warning' as const, words: t.logs.paused }
                : { tone: 'success' as const, words: t.logs.live };

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">
                    {t.logs.title} <span className="gloss max-md:hidden">{t.logs.gloss}</span>
                </h1>
                <div className="flex flex-wrap items-center gap-2">
                    {canNotify() && (
                        <Button
                            tone="ghost"
                            size="sm"
                            icon={alerts.notifies ? Bell : BellOff}
                            aria-pressed={alerts.notifies}
                            title={t.logs.alerts.notifyHint}
                            onClick={() => alerts.setNotifies(!alerts.notifies)}
                        >
                            {alerts.notifies ? t.logs.alerts.notifying : t.logs.alerts.notify}
                        </Button>
                    )}
                    {allows(me, Permission.LogsExport) && (
                        <Menu
                            label={t.logs.export.label}
                            buttonClassName={buttonVariants({ tone: 'secondary', size: 'sm' })}
                            placement="below-end"
                            items={[
                                {
                                    label: t.logs.export.csv,
                                    icon: FileSpreadsheet,
                                    onSelect: () => exportAs('csv'),
                                },
                                {
                                    label: t.logs.export.jsonl,
                                    icon: Braces,
                                    onSelect: () => exportAs('jsonl'),
                                },
                            ]}
                        >
                            <Download size={14} strokeWidth={1.75} aria-hidden="true" />
                            {t.logs.export.label}
                        </Menu>
                    )}
                    {follows && (
                        <Button
                            tone="secondary"
                            size="sm"
                            icon={paused ? Play : Pause}
                            aria-pressed={paused}
                            onClick={() => (paused ? showHeld() : setPaused(true))}
                        >
                            {paused ? t.logs.resume : t.logs.pause}
                        </Button>
                    )}
                </div>
            </div>

            {exportFailed !== null && (
                <Notice tone="danger">
                    {t.logs.export.failed} {exportFailed}
                </Notice>
            )}

            <SavedSearches current={search} narrowed={narrowed} onApply={go} />

            {alerts.recent.length > 0 && (
                <section className="card min-w-0" aria-labelledby="log-alerts">
                    <div className="flex flex-wrap items-center gap-2 border-b border-line px-4 py-2.5">
                        <Bell size={15} strokeWidth={1.75} aria-hidden="true" className="text-warning" />
                        <h2 id="log-alerts" className="mr-auto text-body font-semibold text-ink">
                            {t.logs.alerts.title}
                        </h2>
                        <Button tone="ghost" size="sm" onClick={alerts.dismiss}>
                            {t.logs.alerts.clear}
                        </Button>
                    </div>
                    <ul className="flex flex-col">
                        {alerts.recent.slice(0, 5).map((alert, index) => (
                            <li key={`${String(alert.rule)}-${String(alert.line.id)}-${String(index)}`}>
                                <button
                                    type="button"
                                    className="grid w-full grid-cols-[var(--log-time)_minmax(0,1fr)] items-baseline gap-3 border-b border-line px-4 py-2 text-left last:border-b-0 hover:bg-surface-2 max-md:grid-cols-1 max-md:gap-0.5"
                                    style={{ '--log-time': '4.5rem' } as CSSProperties}
                                    aria-label={t.logs.alerts.show(alert.name)}
                                    onClick={() => go(alertSearch(alert))}
                                >
                                    <time
                                        dateTime={alert.line.at}
                                        className="font-mono text-small text-ink-3 tabular-nums"
                                    >
                                        {time(alert.line.at)}
                                    </time>
                                    <span className="flex min-w-0 flex-wrap items-baseline gap-x-2 text-ui">
                                        <span className="font-semibold text-ink">{alert.name}</span>
                                        <span className="text-meta text-ink-3">
                                            {channelName(t, alert.line.channel)}
                                            {alert.count > 1 && ` · ${t.logs.alerts.lines(alert.count)}`}
                                        </span>
                                        <span className="min-w-0 truncate text-ink-2">{alert.line.text}</span>
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            {channels.data !== undefined && (
                <ChannelSelect channels={channels.data.channels} current={current} onPick={pickChannel} />
            )}

            <div className="grid grid-cols-[13rem_minmax(0,1fr)] items-start gap-4 max-md:grid-cols-1">
                {channels.data !== undefined ? (
                    <ChannelList
                        channels={channels.data.channels}
                        current={current}
                        unseen={unseen}
                        onPick={pickChannel}
                    />
                ) : (
                    <div className="card flex flex-col gap-3 p-4 max-md:hidden">
                        <span className="skeleton w-3/4" />
                        <span className="skeleton w-1/2" />
                    </div>
                )}

                <section className="card min-w-0" aria-labelledby="log-lines">
                    <div className="flex flex-wrap items-center gap-2 border-b border-line p-3">
                        <search className="relative flex-[1_1_14rem]">
                            <form onSubmit={applySearch}>
                                <label className="sr-only" htmlFor="log-search">
                                    {t.logs.search}
                                </label>
                                <Search
                                    size={16}
                                    strokeWidth={1.75}
                                    aria-hidden="true"
                                    className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-ink-3"
                                />
                                <input
                                    id="log-search"
                                    type="search"
                                    className={cn(
                                        inputClass,
                                        'pl-9',
                                        search.search !== undefined && 'border-ink-3',
                                    )}
                                    placeholder={t.logs.searchPlaceholder}
                                    maxLength={MAX_SEARCH}
                                    value={draft}
                                    onChange={(event) => setDraft(event.target.value)}
                                    onBlur={() => {
                                        if (draft.trim() === '' && search.search !== undefined) {
                                            go({ ...search, search: undefined });
                                        }
                                    }}
                                />
                            </form>
                        </search>
                        {playerShown === null ? (
                            <Button
                                tone="secondary"
                                size="sm"
                                icon={User}
                                aria-expanded={picking}
                                className="h-9.5"
                                onClick={() => setPicking(!picking)}
                            >
                                {t.logs.player}
                            </Button>
                        ) : (
                            <button
                                type="button"
                                className="inline-flex h-9.5 max-w-full items-center gap-2 rounded-pill bg-accent-soft pr-3 pl-1.5 text-ui font-medium text-accent-ink"
                                aria-label={t.logs.clearPlayer(playerShown)}
                                onClick={() => pickPlayer(undefined)}
                            >
                                <span
                                    aria-hidden="true"
                                    className="inline-flex size-6 items-center justify-center rounded-full bg-accent text-micro font-bold text-on-accent"
                                >
                                    {[...playerShown][0]?.toUpperCase()}
                                </span>
                                <span className="truncate">{playerShown}</span>
                                <X size={13} strokeWidth={2} aria-hidden="true" />
                            </button>
                        )}
                        <SelectField
                            label={t.logs.level}
                            labelHidden
                            value={search.level ?? 'any'}
                            choices={(['any', ...LEVELS] as const).map((level) => ({
                                value: level,
                                label: t.logs.levelChoices[level],
                            }))}
                            narrowed={search.level !== undefined}
                            onChange={(level) =>
                                go({ ...search, level: level === 'any' ? undefined : level })
                            }
                            className="w-44 [&_select]:h-9.5 max-md:w-full"
                        />
                        <div className="flex items-center gap-1.5 max-md:w-full">
                            <Segmented
                                label={t.logs.period}
                                choices={PERIODS}
                                value={custom ? 'custom' : periodOf(search)}
                                words={t.logs.periods}
                                onChange={pickPeriod}
                                className="max-md:flex-1 max-md:[&>button]:flex-1"
                            />
                        </div>
                    </div>
                    {custom && <CustomPeriod search={search} onApply={go} />}
                    {picking && playerShown === null && <PlayerFilter onPick={pickPlayer} />}

                    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 border-b border-line px-4 py-2.5 text-ui text-ink-3">
                        <h2 id="log-lines" className="text-body font-semibold text-ink">
                            {current === null ? t.logs.allChannels : channelName(t, current)}
                        </h2>
                        {channelInfo !== undefined && !narrowed && (
                            <span>· {t.logs.kept(channelInfo.lines)}</span>
                        )}
                        <Chip tone={state.tone} className="ml-auto">
                            {state.tone === 'success' && (
                                <span
                                    aria-hidden="true"
                                    className="size-1.75 rounded-full bg-current shadow-[0_0_0_3px_color-mix(in_srgb,var(--success)_25%,transparent)]"
                                />
                            )}
                            {state.words}
                        </Chip>
                    </div>
                    {heldLines.length > 0 && (
                        <div className="flex justify-center border-b border-line bg-bg-subtle p-2">
                            <Button
                                tone="secondary"
                                size="sm"
                                icon={ArrowUp}
                                className="rounded-pill"
                                onClick={showHeld}
                            >
                                {t.logs.newLines(heldLines.length)}
                            </Button>
                        </div>
                    )}

                    {lines.isPending && (
                        <div className="flex flex-col gap-3 p-5">
                            <span className="sr-only">{t.common.loading}</span>
                            <span className="skeleton w-3/4" />
                            <span className="skeleton w-2/3" />
                            <span className="skeleton w-1/2" />
                        </div>
                    )}
                    {lines.isError && (
                        <div className="p-4">
                            <Notice tone="danger">
                                {t.logs.loadFailed} {errorMessage(t, lines.error)}
                            </Notice>
                        </div>
                    )}
                    {lines.isSuccess &&
                        shown.length === 0 &&
                        (narrowed ? (
                            <p className="px-4 py-8 text-center text-ui text-ink-3">{t.logs.noMatch}</p>
                        ) : (
                            <Empty />
                        ))}
                    {shown.length > 0 && (
                        <ol
                            className="flex flex-col [&>li:last-child]:border-b-0"
                            style={{ '--log-time': wide ? '8.5rem' : '4.5rem' } as CSSProperties}
                        >
                            {shown.map((line) => (
                                <LogRow
                                    key={line.id}
                                    line={line}
                                    showChannel={current === null}
                                    fresh={fresh.has(line.id)}
                                    time={time(line.at)}
                                    onPlayer={(license) => pickPlayer(license)}
                                />
                            ))}
                        </ol>
                    )}
                    {lines.isSuccess && shown.length > 0 && (
                        <div className="flex flex-wrap items-center gap-2 rounded-b-card border-t border-line bg-bg-subtle py-2 pr-3 pl-4 text-meta text-ink-3">
                            <output className="mr-auto">
                                {lines.hasNextPage
                                    ? t.logs.shown(shown.length)
                                    : t.logs.allShown(shown.length)}
                            </output>
                            {lines.hasNextPage && (
                                <Button
                                    tone="ghost"
                                    size="sm"
                                    icon={ChevronDown}
                                    pending={lines.isFetchingNextPage}
                                    onClick={() => void lines.fetchNextPage()}
                                >
                                    {t.logs.older}
                                </Button>
                            )}
                        </div>
                    )}
                </section>
            </div>
        </div>
    );
}

/** Two instants, in local time; either may stay open. */
function CustomPeriod({ search, onApply }: { search: LogsSearch; onApply: (next: LogsSearch) => void }) {
    const { t } = useI18n();
    const id = useId();
    const [from, setFrom] = useState(localInput(search.since));
    const [to, setTo] = useState(localInput(search.until));
    const apply = (event: FormEvent) => {
        event.preventDefault();
        onApply({
            ...search,
            period: 'custom',
            since: from === '' ? undefined : new Date(from).toISOString(),
            until: to === '' ? undefined : new Date(to).toISOString(),
        });
    };
    return (
        <form
            className="flex flex-wrap items-end gap-3 border-b border-line bg-bg-subtle p-3"
            onSubmit={apply}
        >
            <div className="flex min-w-0 flex-[1_1_12rem] flex-col gap-1.5">
                <label htmlFor={`${id}-from`} className="text-ui font-medium text-ink">
                    {t.logs.from}
                </label>
                <input
                    id={`${id}-from`}
                    type="datetime-local"
                    className={cn(inputClass, 'font-mono text-ui')}
                    value={from}
                    onChange={(event) => setFrom(event.target.value)}
                />
            </div>
            <div className="flex min-w-0 flex-[1_1_12rem] flex-col gap-1.5">
                <label htmlFor={`${id}-to`} className="text-ui font-medium text-ink">
                    {t.logs.to}
                </label>
                <input
                    id={`${id}-to`}
                    type="datetime-local"
                    className={cn(inputClass, 'font-mono text-ui')}
                    value={to}
                    onChange={(event) => setTo(event.target.value)}
                />
            </div>
            <Button type="submit" tone="secondary" icon={Calendar} className="max-md:w-full">
                {t.logs.apply}
            </Button>
        </form>
    );
}

/** Before the first line: where the lines come from, and how a resource writes its own. */
function Empty() {
    const { t } = useI18n();
    return (
        <div className="flex flex-col items-center gap-2 px-6 py-14 text-center">
            <h3 className="text-body font-semibold text-ink">{t.logs.emptyTitle}</h3>
            <p className="max-w-[46ch] text-ui text-ink-3">{t.logs.emptyBody}</p>
            <pre className="rounded-box border border-line bg-bg-subtle px-3.5 py-3 text-left font-mono text-meta text-ink-2 dark:bg-surface-2">
                {`local bridge = GetConvar('observer_bridge', '')
exports[bridge]:log('bank', 'Deposit', {
    player = source,
    fields = { { 'Amount', 500 } },
})`}
            </pre>
            <Link
                to="/docs"
                className="mt-1.5 text-ui font-medium text-accent-ink underline-offset-2 hover:underline"
            >
                {t.logs.openDocs}
            </Link>
        </div>
    );
}
