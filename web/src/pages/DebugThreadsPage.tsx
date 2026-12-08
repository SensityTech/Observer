import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useState } from 'react';

import { debugThreadsQuery } from '../api/debug';
import type { DebugThreads } from '../api/generated/DebugThreads';
import type { DebugWindow } from '../api/generated/DebugWindow';
import type { HitchRow } from '../api/generated/HitchRow';
import type { HitchVerdict } from '../api/generated/HitchVerdict';
import type { ThreadPoint } from '../api/generated/ThreadPoint';
import type { ThreadResourceRow } from '../api/generated/ThreadResourceRow';
import type { ThreadSiteRow } from '../api/generated/ThreadSiteRow';
import { Chip } from '../components/Chip';
import { Segmented } from '../components/Segmented';
import { table } from '../components/table';
import { Toggletip } from '../components/Toggletip';
import { DebugFrame, useDebug } from '../debug/DebugFrame';
import { Find, Share, Tile, Tiles, useNumbers } from '../debug/parts';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useWhen } from '../lib/useWhen';
import { PHONE, useMedia } from '../lib/useMedia';
import '../i18n/en/debug';

const VIEWS = ['resources', 'places'] as const;
type View = (typeof VIEWS)[number];

/** FXServer's main thread, the one whose tick runs the resources' Lua. */
const LUA_THREAD = 'svMain';
/** The hitches listed before the others are asked for. */
const HITCHES_SHOWN = 5;
/** FXServer's own threshold for a hitch: a run this long holds the tick up. */
const HITCH_MS = 150;

/** A run long enough to hold FXServer's tick up by itself. */
const holdsUp = (us: number) => us >= HITCH_MS * 1000;

const VERDICT_TONES = {
    explained: 'accent',
    concurrent: 'neutral',
    hostStall: 'warning',
    unexplained: 'neutral',
    notLua: 'neutral',
} as const satisfies Record<HitchVerdict, 'accent' | 'neutral' | 'warning'>;

/** Debug, Threads: how long each resource's Lua threads run, and FXServer's hitches beside them. */
export function DebugThreadsPage() {
    const { t } = useI18n();
    const words = t.debug.threads;
    const [window, setWindow] = useState<DebugWindow>('5m');
    const [paused, setPaused] = useState(false);
    const debug = useDebug();
    const threads = useQuery({
        ...debugThreadsQuery(window, !paused),
        placeholderData: keepPreviousData,
        enabled: debug.runs,
    });
    return (
        <DebugFrame
            title={words.title}
            lead={words.lead}
            debug={debug}
            query={threads}
            window={window}
            onWindow={setWindow}
            paused={paused}
            onPause={setPaused}
        >
            {threads.data !== undefined && <Threads data={threads.data} window={window} />}
        </DebugFrame>
    );
}

/** A time of the server as hours, minutes and seconds. */
const useClock = () => {
    const { format } = useI18n();
    return (at: string) => format.dateTime(new Date(at), { dateStyle: undefined, timeStyle: 'medium' });
};

function Threads({ data, window }: { data: DebugThreads; window: DebugWindow }) {
    const { t, format } = useI18n();
    const words = t.debug.threads;
    const numbers = useNumbers(data.seconds);
    const clock = useClock();
    const [view, setView] = useState<View>('resources');
    const [find, setFind] = useState('');
    const span = t.debug.windows[window];
    const { totals } = data;
    const main = data.hitchTotals.find((total) => total.thread === LUA_THREAD);
    const longest = data.resources.find((row) => row.longestUs === totals.longestUs && totals.longestUs > 0);
    const past = data.resources.reduce((sum, row) => sum + row.overFloor, 0);

    return (
        <>
            <Tiles label={words.title}>
                <Tile
                    label={words.totals.lua}
                    value={numbers.ms(totals.ownUs / data.seconds)}
                    unit={words.totals.luaUnit}
                    about={words.totals.luaAbout}
                />
                <Tile
                    label={words.totals.longest}
                    value={numbers.ms(totals.longestUs)}
                    unit={words.totals.longestUnit}
                    about={
                        longest?.longestAt != null
                            ? words.totals.longestAbout(longest.resource, clock(longest.longestAt))
                            : words.totals.longestNone
                    }
                    warning={holdsUp(totals.longestUs)}
                />
                <Tile
                    label={words.totals.runs}
                    value={numbers.rate(totals.runs)}
                    unit={t.debug.aSecond}
                    about={words.totals.runsAbout(numbers.aMinute(past), data.floorMs)}
                />
                <Tile
                    label={words.totals.hitches}
                    value={format.number(main?.count ?? 0)}
                    unit={words.totals.hitchesIn(span)}
                    about={
                        main === undefined
                            ? words.totals.hitchesNone
                            : words.totals.hitchesLongest(format.number(main.longestMs))
                    }
                    warning={main !== undefined}
                />
            </Tiles>
            <Chart series={data.series} title={words.chart(span)} />
            <Hitches data={data} span={span} />
            <div className="flex flex-wrap items-center gap-2.5">
                <Segmented
                    label={words.view}
                    choices={VIEWS}
                    value={view}
                    words={words.views}
                    counts={{
                        resources: format.number(data.resources.length),
                        places: format.number(data.sites.length),
                    }}
                    onChange={setView}
                />
                <Find label={words.find} value={find} onChange={setFind} />
            </div>
            <section className="card min-w-0" aria-label={words.views[view]}>
                {view === 'resources' ? (
                    <ByResource data={data} find={find} />
                ) : (
                    <ByPlace data={data} find={find} />
                )}
            </section>
            <p className="-mt-2 text-meta text-ink-3">
                {data.floorMs > 0 ? words.floor(data.floorMs) : words.notTimed}
            </p>
        </>
    );
}

/** A top for the chart's scale that reads as a round figure. */
const roundTop = (value: number) =>
    [10, 20, 50, 100, 200, 500, 1000].find((top) => top >= value) ?? Math.ceil(value / 1000) * 1000;

/** The own time a second in each slice of the window, with the slices a main thread hitch fell in. */
function Chart({ series, title }: { series: ThreadPoint[]; title: string }) {
    const { t, format } = useI18n();
    const when = useWhen();
    const words = t.debug.threads;
    const titleId = useId();
    const values = series.map((point) => point.ownUs / 1000 / point.seconds);
    const top = roundTop(Math.max(1, ...values));
    const bar = 600 / Math.max(1, series.length);
    const hitches = series.reduce((sum, point) => sum + point.hitches, 0);
    const [first, last] = [series[0], series.at(-1)];
    const label = words.chartLabel(format.number(values.at(-1) ?? 0, { maximumFractionDigits: 1 }), hitches);

    return (
        <section className="card flex flex-col gap-2.5 px-5 py-4 max-md:px-4" aria-labelledby={titleId}>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                <h2 id={titleId} className="text-small font-semibold text-ink">
                    {title}
                </h2>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="size-2.5 rounded-[2px] bg-accent" aria-hidden="true" />
                    {words.chartOwn}
                </span>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="h-3 w-0 border-l-2 border-dashed border-warning" aria-hidden="true" />
                    {words.chartHitch}
                </span>
                <span className="ml-auto font-mono text-micro text-ink-3">
                    {words.chartTop(format.number(top))}
                </span>
            </div>
            {series.length === 0 ? (
                <p className="py-6 text-small text-ink-3">{words.chartEmpty}</p>
            ) : (
                <svg
                    className="block h-24 w-full"
                    viewBox="0 0 600 96"
                    preserveAspectRatio="none"
                    {...{ role: 'img', 'aria-label': label }}
                >
                    <path
                        d="M0 95.5H600"
                        className="stroke-line"
                        strokeWidth={1}
                        vectorEffect="non-scaling-stroke"
                    />
                    <path
                        d="M0 48.5H600"
                        className="stroke-line"
                        strokeWidth={1}
                        strokeDasharray="2 4"
                        vectorEffect="non-scaling-stroke"
                    />
                    {series.map((point, index) =>
                        point.hitches > 0 ? (
                            <path
                                key={`h${point.at}`}
                                d={`M${((index + 0.5) * bar).toFixed(1)} 0V96`}
                                className="stroke-warning"
                                strokeWidth={1.5}
                                strokeDasharray="3 3"
                                vectorEffect="non-scaling-stroke"
                            />
                        ) : null,
                    )}
                    {values.map((value, index) => {
                        const height = Math.max(value > 0 ? 1 : 0, (Math.min(value, top) / top) * 92);
                        return (
                            <rect
                                key={series[index]?.at ?? index}
                                x={index * bar + Math.min(1, bar * 0.15)}
                                y={95 - height}
                                width={Math.max(0.5, bar - 2 * Math.min(1, bar * 0.15))}
                                height={height}
                                rx={1}
                                className="fill-accent"
                                opacity={0.85}
                            />
                        );
                    })}
                </svg>
            )}
            {first !== undefined && last !== undefined && (
                <div className="flex justify-between font-mono text-micro text-ink-3">
                    <span>{when(first.at).time}</span>
                    <span>{when(last.at).time}</span>
                </div>
            )}
        </section>
    );
}

/** Where a thread waited, in words for the places no file and line can name. */
function Place({ site }: { site: string }) {
    const { t } = useI18n();
    const special = t.debug.threads.sites[site];
    if (special !== undefined) {
        return <span className="text-small text-ink [overflow-wrap:anywhere]">{special}</span>;
    }
    return (
        <span className="font-mono text-small whitespace-normal text-ink [overflow-wrap:anywhere] [font-variant-ligatures:none]">
            {site}
        </span>
    );
}

function Lines({ range }: { range: string }) {
    const { t } = useI18n();
    const [first, last] = range.split('-');
    if (first === undefined || last === undefined || first === '') {
        return null;
    }
    return <>{t.debug.threads.lines(first, last)}</>;
}

/** FXServer's hitches of the window, newest first, each with what was measured around it. */
function Hitches({ data, span }: { data: DebugThreads; span: string }) {
    const { t } = useI18n();
    const words = t.debug.threads;
    const titleId = useId();
    const [all, setAll] = useState(false);
    const counted = data.hitchTotals.reduce((sum, total) => sum + total.count, 0);
    const shown = all ? data.hitches : data.hitches.slice(0, HITCHES_SHOWN);
    return (
        <section className="card min-w-0" aria-labelledby={titleId}>
            <div className="flex flex-col gap-1 border-b border-line px-5 py-4 max-md:px-4">
                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                    <h2 id={titleId} className="card-title">
                        {words.hitches}
                    </h2>
                    {data.hitchTotals.length > 0 && (
                        <span className="font-mono text-meta text-ink-3">
                            {data.hitchTotals
                                .map((total) => words.hitchTotal(total.thread, total.count, total.truncated))
                                .join(' · ')}
                        </span>
                    )}
                </div>
                <p className="max-w-3xl text-small text-pretty text-ink-2">{words.hitchesLead}</p>
            </div>
            {data.hitches.length === 0 ? (
                <p className="px-5 py-4 text-small text-ink-3 max-md:px-4">{words.hitchesNone(span)}</p>
            ) : (
                <ol className="flex flex-col">
                    {shown.map((hitch) => (
                        <Hitch key={`${hitch.at} ${hitch.thread}`} hitch={hitch} />
                    ))}
                </ol>
            )}
            {shown.length < data.hitches.length && (
                <div className="border-t border-line px-5 py-3 max-md:px-4">
                    <button
                        type="button"
                        className="rounded-xs text-small font-medium text-ink-2 underline underline-offset-2 hover:text-ink"
                        onClick={() => setAll(true)}
                    >
                        {words.hitchesMore(data.hitches.length - shown.length)}
                    </button>
                </div>
            )}
            {all && counted > data.hitches.length && (
                <p className="border-t border-line px-5 py-3 text-meta text-ink-3 max-md:px-4">
                    {words.hitchesListed(data.hitches.length)}
                </p>
            )}
        </section>
    );
}

function Hitch({ hitch }: { hitch: HitchRow }) {
    const { t, format } = useI18n();
    const words = t.debug.threads;
    const clock = useClock();
    return (
        <li className="grid grid-cols-[4.5rem_minmax(0,1fr)] gap-x-4 gap-y-1.5 border-b border-line px-5 py-3.5 last:border-b-0 max-md:grid-cols-1 max-md:px-4">
            <div className="flex flex-col font-mono text-small max-md:flex-row max-md:items-baseline max-md:gap-2">
                <span className="text-ink">{clock(hitch.at)}</span>
                <span className="text-meta text-ink-3">{hitch.thread}</span>
            </div>
            <div className="flex min-w-0 flex-col gap-1.5">
                <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
                    <span className="font-mono text-small font-semibold text-ink tabular-nums">
                        {words.ms(format.number(hitch.ms))}
                    </span>
                    <Chip tone={VERDICT_TONES[hitch.verdict]}>{words.verdicts[hitch.verdict]}</Chip>
                </div>
                <Why hitch={hitch} />
            </div>
        </li>
    );
}

/** What the runs measured around a hitch say of it, in the words their verdict allows. */
function Why({ hitch }: { hitch: HitchRow }) {
    const { t } = useI18n();
    const words = t.debug.threads;
    const numbers = useNumbers(1);
    if (hitch.verdict === 'notLua') {
        return (
            <p className="text-small text-pretty text-ink-2">
                {words.why.notLua(hitch.thread)}{' '}
                <Link to="/debug/events" className="rounded-xs underline underline-offset-2 hover:text-ink">
                    {words.why.events}
                </Link>
                .
            </p>
        );
    }
    if (hitch.verdict === 'unexplained') {
        return <p className="text-small text-pretty text-ink-2">{words.why.unexplained}</p>;
    }
    const lead =
        hitch.verdict === 'explained'
            ? words.why.explained
            : hitch.verdict === 'hostStall'
              ? words.why.hostStall(hitch.stalled)
              : words.why.concurrent;
    return (
        <div className="flex flex-col gap-1">
            <p className="text-small text-pretty text-ink-2">{lead}</p>
            <ul className="flex flex-col gap-1">
                {hitch.runs.map((run) => (
                    <li
                        key={`${run.resource} ${run.site}`}
                        className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 text-small text-ink-2"
                    >
                        <span className="font-medium text-ink">{run.resource}</span>
                        <span className="font-mono text-ink tabular-nums">
                            {words.ms(numbers.ms(run.ownUs))}
                        </span>
                        <span className="text-ink-3">{words.ranAt}</span>
                        <Place site={run.site} />
                        {run.lines !== '' && (
                            <span className="text-meta text-ink-3">
                                <Lines range={run.lines} />
                            </span>
                        )}
                    </li>
                ))}
            </ul>
        </div>
    );
}

/** A word on a resource whose times say less than they seem. */
function Flags({ row }: { row: ThreadResourceRow }) {
    const { t } = useI18n();
    const words = t.debug.threads;
    return (
        <>
            {row.paused && (
                <Toggletip tip={words.pausedTip} className="rounded-pill">
                    <Chip tone="warning">{words.paused}</Chip>
                </Toggletip>
            )}
            {!row.reliable && (
                <Toggletip tip={words.doubtTip} className="rounded-pill">
                    <Chip>{words.doubt}</Chip>
                </Toggletip>
            )}
        </>
    );
}

function Header({ label, tip }: { label: string; tip: string }) {
    return (
        <Toggletip tip={tip} className="rounded-xs underline decoration-dotted underline-offset-2">
            {label}
        </Toggletip>
    );
}

/** The resources by own time: a table, or a card each on a phone. */
function ByResource({ data, find }: { data: DebugThreads; find: string }) {
    const { t } = useI18n();
    const words = t.debug.threads;
    const numbers = useNumbers(data.seconds);
    const clock = useClock();
    const phone = useMedia(PHONE);
    const needle = find.trim().toLowerCase();
    const rows = data.resources.filter((row) => needle === '' || row.resource.toLowerCase().includes(needle));
    const busiest = Math.max(1, ...data.resources.map((row) => row.ownUs));
    if (rows.length === 0) {
        return (
            <p className="p-5 text-small text-ink-3 max-md:p-4">
                {data.resources.length === 0 ? words.none : t.debug.noMatch}
            </p>
        );
    }
    const own = (row: ThreadResourceRow) => words.msPerSecond(numbers.ms(row.ownUs / data.seconds));
    const longest = (row: ThreadResourceRow) => words.ms(numbers.ms(row.longestUs));
    if (phone) {
        return (
            <ul className="flex flex-col">
                {rows.map((row) => (
                    <li
                        key={row.resource}
                        className="flex flex-col gap-2 border-b border-line px-4 py-3 last:border-b-0"
                    >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="font-mono text-small text-ink [overflow-wrap:anywhere]">
                                {row.resource}
                            </span>
                            <span className="flex flex-wrap gap-1.5">
                                <Flags row={row} />
                            </span>
                        </div>
                        <Share share={row.ownUs / busiest}>{own(row)}</Share>
                        <dl className="grid grid-cols-3 gap-2 text-meta">
                            <div>
                                <dt className="text-ink-3">{words.columns.longest}</dt>
                                <dd
                                    className={cn(
                                        'font-mono text-ink',
                                        holdsUp(row.longestUs) && 'text-warning',
                                    )}
                                >
                                    {longest(row)}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-ink-3">{words.columns.runs}</dt>
                                <dd className="font-mono text-ink">
                                    {words.perSecond(numbers.rate(row.runs))}
                                </dd>
                            </div>
                            <div>
                                <dt className="text-ink-3">{words.columns.past(data.floorMs)}</dt>
                                <dd className="font-mono text-ink">
                                    {words.aMinute(numbers.aMinute(row.overFloor))}
                                </dd>
                            </div>
                        </dl>
                    </li>
                ))}
            </ul>
        );
    }
    return (
        <div className={table.scroll}>
            <table className={table.table}>
                <caption className="sr-only">{words.views.resources}</caption>
                <thead>
                    <tr>
                        <th scope="col" className={cn(table.th, 'min-w-44')}>
                            {words.columns.resource}
                        </th>
                        <th scope="col" className={cn(table.th, 'min-w-48')}>
                            <Header label={words.columns.own} tip={words.ownTip} />
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            {words.columns.longest}
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            {words.columns.runs}
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            <Header
                                label={words.columns.past(data.floorMs)}
                                tip={words.pastTip(data.floorMs)}
                            />
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {rows.map((row) => (
                        <tr key={row.resource} className={table.row}>
                            <td className={table.td}>
                                <span className="flex flex-wrap items-center gap-2">
                                    <span className={table.mono}>{row.resource}</span>
                                    <Flags row={row} />
                                </span>
                            </td>
                            <td className={table.td}>
                                <Share share={row.ownUs / busiest}>{own(row)}</Share>
                            </td>
                            <td className={cn(table.td, 'text-right')}>
                                <span
                                    className={cn(
                                        table.mono,
                                        'tabular-nums',
                                        holdsUp(row.longestUs) && 'text-warning',
                                    )}
                                >
                                    {longest(row)}
                                </span>
                                {row.longestAt !== null && (
                                    <span className="block font-mono text-micro text-ink-3">
                                        {clock(row.longestAt)}
                                    </span>
                                )}
                            </td>
                            <td className={cn(table.td, table.mono, 'text-right tabular-nums')}>
                                {words.perSecond(numbers.rate(row.runs))}
                            </td>
                            <td className={cn(table.td, table.mono, 'text-right tabular-nums')}>
                                {words.aMinute(numbers.aMinute(row.overFloor))}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

/** Where the threads waited after running past the floor, by longest run. */
function ByPlace({ data, find }: { data: DebugThreads; find: string }) {
    const { t } = useI18n();
    const words = t.debug.threads;
    const needle = find.trim().toLowerCase();
    const rows = data.sites.filter(
        (row) => needle === '' || `${row.site} ${row.resource}`.toLowerCase().includes(needle),
    );
    if (rows.length === 0) {
        return (
            <p className="p-5 text-small text-ink-3 max-md:p-4">
                {data.sites.length === 0 ? words.nonePlaces(data.floorMs) : t.debug.noMatch}
            </p>
        );
    }
    return (
        <ul className="flex flex-col" aria-label={words.views.places}>
            {rows.map((row) => (
                <Site key={`${row.resource} ${row.site}`} row={row} floor={data.floorMs} />
            ))}
        </ul>
    );
}

function Site({ row, floor }: { row: ThreadSiteRow; floor: number }) {
    const { t, format } = useI18n();
    const words = t.debug.threads;
    const numbers = useNumbers(1);
    const clock = useClock();
    return (
        <li className="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-x-6 gap-y-2 border-b border-line px-5 py-3 last:border-b-0 hover:bg-surface-2 max-md:grid-cols-1 max-md:px-4">
            <div className="flex min-w-0 flex-col gap-0.75">
                <Place site={row.site} />
                <span className={table.sub}>
                    <span className="font-mono text-ink-2">{row.resource}</span>
                    {row.lines !== '' && (
                        <>
                            <span aria-hidden="true">·</span>
                            <Lines range={row.lines} />
                        </>
                    )}
                    <span aria-hidden="true">·</span>
                    <span>{words.pastAndAll(row.count, floor, numbers.ms(row.ownUs))}</span>
                </span>
            </div>
            <div className="flex items-center gap-3">
                {row.hitch !== null && (
                    <Chip tone={row.hitch.verdict === 'explained' ? 'accent' : 'neutral'}>
                        {row.hitch.verdict === 'explained'
                            ? words.hitchThen(format.number(row.hitch.ms))
                            : words.inHitch(format.number(row.hitch.ms))}
                    </Chip>
                )}
                <span className="ml-auto flex flex-col items-end">
                    <span
                        className={cn(
                            'font-mono text-small text-ink tabular-nums',
                            holdsUp(row.longestUs) && 'text-warning',
                        )}
                    >
                        {words.ms(numbers.ms(row.longestUs))}
                    </span>
                    {row.longestAt !== null && (
                        <span className="font-mono text-micro text-ink-3">
                            {words.longestAt(clock(row.longestAt))}
                        </span>
                    )}
                </span>
            </div>
        </li>
    );
}
