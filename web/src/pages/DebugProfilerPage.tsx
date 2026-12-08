import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { LoaderCircle } from 'lucide-react';
import { useId, useState } from 'react';

import { debugProfilerQuery, profileQuery, startCapture } from '../api/debug';
import type { DebugProfiler } from '../api/generated/DebugProfiler';
import { Permission } from '../api/generated/Permission';
import type { ProfileDetail } from '../api/generated/ProfileDetail';
import type { ProfileSummary } from '../api/generated/ProfileSummary';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { table } from '../components/table';
import { Toggletip } from '../components/Toggletip';
import { Off, offOf, useDebug } from '../debug/DebugFrame';
import { Share, Tile, Tiles, useNumbers } from '../debug/parts';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { PHONE, useMedia } from '../lib/useMedia';
import { useNow } from '../lib/useNow';
import '../i18n/en/debug';

const LENGTHS = ['100', '200', '400', '600'] as const;
type Length = (typeof LENGTHS)[number];
const VIEWS = ['resources', 'events', 'threads'] as const;
type View = (typeof VIEWS)[number];

/** FXServer ticks every 50 ms. */
const TICK_MS = 50;
/** FXServer's own threshold for a hitch of its main thread. */
const HITCH_US = 150_000;
const SLOWEST_SHOWN = 5;

const holdsUp = (us: number) => us > HITCH_US;

/** Debug, Profiler: captures of FXServer's own profiler, asked from here and read here. */
export function DebugProfilerPage() {
    const { t } = useI18n();
    const words = t.debug.profiler;
    const debug = useDebug();
    const profiler = useQuery({ ...debugProfilerQuery, enabled: debug.runs });
    const off = offOf(debug, profiler.error);
    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">{words.title}</h1>
            </div>
            <p className="-mt-2 max-w-3xl text-body text-pretty text-ink-2">{words.lead}</p>
            {off === null && (debug.status.isPending || profiler.isPending) && (
                <div className="skeleton h-40 rounded-card" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                </div>
            )}
            {off !== null && <Off locked={off === 'host'} profiler />}
            {profiler.isError && off === null && (
                <Notice tone="danger">
                    {t.debug.loadFailed} {errorMessage(t, profiler.error)}
                </Notice>
            )}
            {profiler.data !== undefined && <Profiler data={profiler.data} />}
        </div>
    );
}

/** A time of the server as hours, minutes and seconds. */
const useClock = () => {
    const { format } = useI18n();
    return (at: string) => format.dateTime(new Date(at), { dateStyle: undefined, timeStyle: 'medium' });
};

function Profiler({ data }: { data: DebugProfiler }) {
    const { t } = useI18n();
    const me = useMe();
    const [picked, setPicked] = useState<number | null>(null);
    const shown = data.captures.find((capture) => capture.id === picked) ?? data.captures[0];
    return (
        <>
            {allows(me, Permission.ConsoleWrite) ? (
                <Capture data={data} />
            ) : (
                <Notice>{t.debug.profiler.capture.noRight}</Notice>
            )}
            <Captures data={data} shown={shown?.id ?? null} onPick={setPicked} />
            {shown !== undefined && <Shown summary={shown} />}
        </>
    );
}

/** The capture under way, or the choice of a length and the button that starts one. */
function Capture({ data }: { data: DebugProfiler }) {
    const { t } = useI18n();
    const words = t.debug.profiler.capture;
    const clock = useClock();
    const client = useQueryClient();
    const [length, setLength] = useState<Length>('200');
    const phone = useMedia(PHONE);
    const start = useMutation({
        mutationFn: (ticks: number) => startCapture({ ticks }),
        onSuccess: (answer) => client.setQueryData(debugProfilerQuery.queryKey, answer),
    });
    const ticks = data.capture?.ticks ?? Number(length);
    const typed = words.typed(ticks);
    return (
        <section className="card flex flex-col gap-3.5 p-5 max-md:p-4" aria-label={words.title}>
            <div className="flex flex-col gap-1">
                <h2 className="card-title">{words.title}</h2>
                <p className="max-w-3xl text-small text-pretty text-ink-2">{words.about}</p>
            </div>
            {data.capture !== null ? (
                <Running data={data} />
            ) : (
                <div className="flex flex-wrap items-center gap-2.5">
                    <Segmented
                        label={words.length}
                        choices={LENGTHS}
                        value={length}
                        words={words.lengths}
                        counts={
                            phone
                                ? undefined
                                : {
                                      '100': words.ticks(100),
                                      '200': words.ticks(200),
                                      '400': words.ticks(400),
                                      '600': words.ticks(600),
                                  }
                        }
                        onChange={setLength}
                    />
                    <Button
                        tone="ink"
                        pending={start.isPending}
                        disabled={!data.running}
                        onClick={() => start.mutate(Number(length))}
                    >
                        {words.start}
                    </Button>
                </div>
            )}
            {!data.running && data.capture === null && <Notice>{words.stopped}</Notice>}
            {start.isError && <Notice tone="danger">{errorMessage(t, start.error)}</Notice>}
            {data.failed !== null && data.capture === null && (
                <Notice tone="warning">
                    {words.failed(clock(data.failed.at), data.failed.by)}{' '}
                    {words.failures[data.failed.failure]}
                </Notice>
            )}
            <p className="text-meta text-ink-3">
                {typed.map((part, index) =>
                    index % 2 === 1 ? (
                        <code key={part} className="font-mono text-ink-2">
                            {part}
                        </code>
                    ) : (
                        part
                    ),
                )}
            </p>
        </section>
    );
}

/** How far the capture under way is: the recording by the time its ticks should take, then the read. */
function Running({ data }: { data: DebugProfiler }) {
    const { t } = useI18n();
    const words = t.debug.profiler.capture;
    const clock = useClock();
    const now = useNow(500);
    const capture = data.capture;
    if (capture === null) {
        return null;
    }
    const reading = capture.step === 'reading';
    const elapsed = now - Date.parse(capture.startedAt);
    const share = reading ? 1 : Math.min(0.95, Math.max(0.02, elapsed / (capture.ticks * TICK_MS)));
    return (
        <div className="flex flex-col gap-2.5 rounded-box border border-line bg-surface-2 px-4 py-3.5">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
                <LoaderCircle
                    size={16}
                    strokeWidth={1.5}
                    className="animate-spin text-accent"
                    aria-hidden="true"
                />
                <span className="text-body font-semibold text-ink">
                    {reading ? words.reading : words.recording(capture.ticks)}
                </span>
                <span className="font-mono text-meta text-ink-3">
                    {words.startedBy(clock(capture.startedAt), capture.by)}
                </span>
            </div>
            <div className="h-1.5 rounded-full bg-surface-3" aria-hidden="true">
                <span
                    className="block h-1.5 rounded-full bg-accent transition-[width] duration-500"
                    style={{ width: `${Math.round(share * 100)}%` }}
                />
            </div>
            <ol className="flex flex-wrap gap-2">
                <li>
                    <Chip tone={reading ? 'neutral' : 'accent'}>1 · {words.steps.recording}</Chip>
                </li>
                <li>
                    <Chip tone={reading ? 'accent' : 'neutral'}>2 · {words.steps.reading}</Chip>
                </li>
            </ol>
        </div>
    );
}

/** The last captures, the one shown by its background. */
function Captures({
    data,
    shown,
    onPick,
}: {
    data: DebugProfiler;
    shown: number | null;
    onPick: (id: number) => void;
}) {
    const { t, format } = useI18n();
    const words = t.debug.profiler;
    const numbers = useNumbers(1);
    const clock = useClock();
    const phone = useMedia(PHONE);
    const titleId = useId();
    const median = (row: ProfileSummary) => numbers.ms(row.medianTickUs);
    const longest = (row: ProfileSummary) => numbers.ms(row.longestTickUs);
    return (
        <section className="card min-w-0" aria-labelledby={titleId}>
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-line px-5 py-4 max-md:px-4">
                <h2 id={titleId} className="card-title">
                    {words.captures}
                </h2>
                <span className="text-meta text-ink-3">{words.capturesAbout}</span>
            </div>
            {data.captures.length === 0 ? (
                <p className="px-5 py-4 text-small text-ink-3 max-md:px-4">{words.none}</p>
            ) : phone ? (
                <ul className="flex flex-col">
                    {data.captures.map((row) => (
                        <li key={row.id} className="border-b border-line last:border-b-0">
                            <button
                                type="button"
                                aria-pressed={row.id === shown}
                                aria-label={words.show(clock(row.at))}
                                className={cn(
                                    'flex w-full flex-col gap-1.5 px-4 py-3 text-left',
                                    row.id === shown && 'bg-accent-soft',
                                    row.id === data.captures.at(-1)?.id && 'rounded-b-card',
                                )}
                                onClick={() => onPick(row.id)}
                            >
                                <span className="flex w-full items-baseline justify-between gap-2">
                                    <span className="font-mono text-small text-ink">{clock(row.at)}</span>
                                    <span className="text-meta text-ink-3">
                                        {words.phoneTicks(row.by, row.ticks)}
                                    </span>
                                </span>
                                <span className="flex flex-wrap items-center gap-2 text-meta text-ink-2">
                                    <span className="font-mono">{words.phoneMedian(median(row))}</span>
                                    <span aria-hidden="true">·</span>
                                    <span
                                        className={cn(
                                            'font-mono',
                                            holdsUp(row.longestTickUs) && 'text-warning',
                                        )}
                                    >
                                        {words.phoneLongest(longest(row))}
                                    </span>
                                    {row.slowTicks > 0 && (
                                        <Chip tone="warning">{words.phoneSlow(row.slowTicks)}</Chip>
                                    )}
                                </span>
                            </button>
                        </li>
                    ))}
                </ul>
            ) : (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <caption className="sr-only">{words.captures}</caption>
                        <thead>
                            <tr>
                                <th scope="col" className={table.th}>
                                    {words.columns.when}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.ticks}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.median}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.longest}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.slow}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.columns.busiest}
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {data.captures.map((row) => {
                                const current = row.id === shown;
                                return (
                                    <tr
                                        key={row.id}
                                        className={cn(
                                            table.row,
                                            current && 'bg-accent-soft hover:bg-accent-soft',
                                        )}
                                    >
                                        <td className={table.td}>
                                            <button
                                                type="button"
                                                aria-pressed={current}
                                                aria-label={words.show(clock(row.at))}
                                                className="flex flex-col items-start rounded-xs text-left"
                                                onClick={() => onPick(row.id)}
                                            >
                                                <span className={cn(table.mono, current && 'font-semibold')}>
                                                    {clock(row.at)}
                                                </span>
                                                <span className="text-meta text-ink-3">
                                                    {words.by(row.by)}
                                                </span>
                                            </button>
                                        </td>
                                        <td className={cn(table.td, table.mono, 'text-right')}>
                                            {format.number(row.ticks)}
                                        </td>
                                        <td className={cn(table.td, table.mono, 'text-right')}>
                                            {words.ms(median(row))}
                                        </td>
                                        <td className={cn(table.td, 'text-right')}>
                                            <span
                                                className={cn(
                                                    table.mono,
                                                    holdsUp(row.longestTickUs) && 'text-warning',
                                                )}
                                            >
                                                {words.ms(longest(row))}
                                            </span>
                                        </td>
                                        <td className={cn(table.td, 'text-right')}>
                                            {row.slowTicks > 0 ? (
                                                <Chip tone="warning">{format.number(row.slowTicks)}</Chip>
                                            ) : (
                                                <span className={table.mono}>0</span>
                                            )}
                                        </td>
                                        <td className={cn(table.td, table.mono)}>{row.busiest ?? ''}</td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            )}
        </section>
    );
}

/** The capture picked, read once and kept. */
function Shown({ summary }: { summary: ProfileSummary }) {
    const { t } = useI18n();
    const detail = useQuery(profileQuery(summary.id));
    if (detail.isPending) {
        return (
            <div className="skeleton h-40 rounded-card" aria-busy="true">
                <span className="sr-only">{t.common.loading}</span>
            </div>
        );
    }
    if (detail.isError) {
        return (
            <Notice tone="danger">
                {t.debug.loadFailed} {errorMessage(t, detail.error)}
            </Notice>
        );
    }
    return <Detail detail={detail.data} />;
}

const seconds = (us: number) => (us / 1_000_000).toFixed(1);

function Detail({ detail }: { detail: ProfileDetail }) {
    const { t, format } = useI18n();
    const words = t.debug.profiler;
    const numbers = useNumbers(1);
    const clock = useClock();
    const [view, setView] = useState<View>('resources');
    const { summary } = detail;
    const longest = detail.slowest[0];
    return (
        <>
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 pt-1">
                <h2 className="text-[18px] font-semibold tracking-tight text-ink">
                    {words.heading(clock(summary.at))}
                </h2>
                <span className="text-meta text-ink-3">
                    {words.asked(summary.by, summary.asked, summary.ticks)}
                </span>
            </div>
            <Tiles label={words.heading(clock(summary.at))}>
                <Tile
                    label={words.tiles.ticks}
                    value={format.number(summary.ticks)}
                    unit={words.tiles.ticksUnit}
                    about={words.tiles.ticksAbout(seconds(summary.spanUs))}
                />
                <Tile
                    label={words.tiles.median}
                    value={numbers.ms(summary.medianTickUs)}
                    unit="ms"
                    about={words.tiles.medianAbout}
                />
                <Tile
                    label={words.tiles.longest}
                    value={numbers.ms(summary.longestTickUs)}
                    unit="ms"
                    about={
                        longest === undefined
                            ? ''
                            : words.tiles.longestAbout(longest.index, seconds(longest.startUs))
                    }
                    warning={holdsUp(summary.longestTickUs)}
                />
                <Tile
                    label={words.tiles.slow}
                    value={format.number(summary.slowTicks)}
                    unit={words.tiles.ticksUnit}
                    about={words.tiles.slowAbout}
                    warning={summary.slowTicks > 0}
                />
            </Tiles>
            <TickChart detail={detail} />
            <Slowest detail={detail} />
            <Segmented
                label={words.view}
                choices={VIEWS}
                value={view}
                words={words.views}
                counts={{
                    resources: format.number(detail.resources.length),
                    events: format.number(detail.events.length),
                    threads: format.number(detail.threads.length),
                }}
                onChange={setView}
            />
            <section className="card min-w-0" aria-label={words.views[view]}>
                {view === 'resources' && <Resources detail={detail} />}
                {view === 'events' && (
                    <Rows
                        empty={words.noneOf.events}
                        rows={detail.events.map((row) => ({
                            name: row.event,
                            resource: row.resource,
                            count: words.times(format.number(row.count)),
                            totalUs: row.totalUs,
                            longestUs: row.longestUs,
                        }))}
                    />
                )}
                {view === 'threads' && (
                    <Rows
                        empty={words.noneOf.threads}
                        rows={detail.threads.map((row) => ({
                            name: row.thread,
                            resource: row.resource,
                            count: words.runs(format.number(row.runs)),
                            totalUs: row.totalUs,
                            longestUs: row.longestUs,
                        }))}
                    />
                )}
            </section>
            <p className="-mt-2 text-meta text-ink-3">{words.footnote}</p>
        </>
    );
}

/** A top for the scale that reads as a round figure, above FXServer's hitch threshold. */
const roundTop = (ms: number) =>
    [200, 300, 500, 1000, 2000, 5000, 10_000].find((top) => top >= ms) ?? Math.ceil(ms / 10_000) * 10_000;

/** Each tick's length, in order, against one tick's 50 ms and the 150 ms of a hitch. */
function TickChart({ detail }: { detail: ProfileDetail }) {
    const { t, format } = useI18n();
    const words = t.debug.profiler;
    const numbers = useNumbers(1);
    const titleId = useId();
    const ticks = detail.ticksUs.map((us) => us / 1000);
    const top = roundTop(Math.max(160, ...ticks) * 1.05);
    const bar = 600 / Math.max(1, ticks.length);
    const y = (ms: number) => (95 - (ms / top) * 92).toFixed(1);
    const gap = Math.min(0.4, bar * 0.2);
    return (
        <section className="card flex flex-col gap-2.5 px-5 py-4 max-md:px-4" aria-labelledby={titleId}>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                <h2 id={titleId} className="text-small font-semibold text-ink">
                    {words.chart}
                </h2>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="w-3.5 border-t-2 border-dotted border-ink-3" aria-hidden="true" />
                    {words.budget}
                </span>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="w-3.5 border-t-2 border-dashed border-warning" aria-hidden="true" />
                    {words.hitch}
                </span>
                <span className="ml-auto font-mono text-micro text-ink-3">
                    {words.ms(format.number(top))}
                </span>
            </div>
            <svg
                className="block h-28 w-full"
                viewBox="0 0 600 96"
                preserveAspectRatio="none"
                {...{
                    role: 'img',
                    'aria-label': words.chartLabel(ticks.length, numbers.ms(detail.summary.longestTickUs)),
                }}
            >
                <path
                    d="M0 95.5H600"
                    className="stroke-line"
                    strokeWidth={1}
                    vectorEffect="non-scaling-stroke"
                />
                <path
                    d={`M0 ${y(TICK_MS)}H600`}
                    className="stroke-ink-3"
                    strokeWidth={1}
                    strokeDasharray="1 3"
                    vectorEffect="non-scaling-stroke"
                />
                <path
                    d={`M0 ${y(HITCH_US / 1000)}H600`}
                    className="stroke-warning"
                    strokeWidth={1}
                    strokeDasharray="4 3"
                    vectorEffect="non-scaling-stroke"
                />
                {ticks.map((ms, index) => {
                    const height = Math.max(1, (Math.min(ms, top) / top) * 92);
                    return (
                        <rect
                            // oxlint-disable-next-line react/no-array-index-key -- a tick is its place
                            key={index}
                            x={index * bar + gap}
                            y={95 - height}
                            width={Math.max(0.3, bar - 2 * gap)}
                            height={height}
                            className={ms * 1000 > HITCH_US ? 'fill-warning' : 'fill-accent'}
                            opacity={0.9}
                        />
                    );
                })}
            </svg>
            <div className="flex justify-between font-mono text-micro text-ink-3">
                <span>{words.first}</span>
                <span>{words.last(Math.max(0, ticks.length - 1), seconds(detail.summary.spanUs))}</span>
            </div>
        </section>
    );
}

function Slowest({ detail }: { detail: ProfileDetail }) {
    const { t } = useI18n();
    const words = t.debug.profiler;
    const numbers = useNumbers(1);
    const titleId = useId();
    return (
        <section className="card min-w-0" aria-labelledby={titleId}>
            <div className="flex flex-col gap-1 border-b border-line px-5 py-4 max-md:px-4">
                <h2 id={titleId} className="card-title">
                    {words.slowest}
                </h2>
                <p className="text-small text-ink-2">{words.slowestAbout}</p>
            </div>
            <ol className="flex flex-col">
                {detail.slowest.slice(0, SLOWEST_SHOWN).map((tick) => (
                    <li
                        key={tick.index}
                        className="grid grid-cols-[11rem_minmax(0,1fr)] items-baseline gap-x-4 gap-y-1 border-b border-line px-5 py-3 last:border-b-0 max-md:grid-cols-1 max-md:px-4"
                    >
                        <span className="flex items-baseline gap-2 whitespace-nowrap">
                            <span
                                className={cn(
                                    'font-mono text-small font-semibold',
                                    holdsUp(tick.durationUs) ? 'text-warning' : 'text-ink',
                                )}
                            >
                                {words.ms(numbers.ms(tick.durationUs))}
                            </span>
                            <span className="font-mono text-meta text-ink-3">
                                {words.tick(tick.index, seconds(tick.startUs))}
                            </span>
                        </span>
                        <span className="flex flex-wrap gap-x-3 gap-y-1 text-small text-ink-2">
                            {tick.resources.map((resource) => (
                                <span key={resource.resource}>
                                    <span className="font-mono text-ink">{resource.resource}</span>{' '}
                                    <span className="font-mono">{words.ms(numbers.ms(resource.ownUs))}</span>
                                </span>
                            ))}
                        </span>
                    </li>
                ))}
            </ol>
        </section>
    );
}

function Resources({ detail }: { detail: ProfileDetail }) {
    const { t } = useI18n();
    const words = t.debug.profiler;
    const columns = words.resourceColumns;
    const numbers = useNumbers(1);
    const phone = useMedia(PHONE);
    const busiest = Math.max(1, ...detail.resources.map((row) => row.ownUs));
    const ms = (us: number) => words.ms(numbers.ms(us));
    if (detail.resources.length === 0) {
        return <p className="p-5 text-small text-ink-3 max-md:p-4">{words.noneOf.resources}</p>;
    }
    if (phone) {
        return (
            <ul className="flex flex-col">
                {detail.resources.map((row) => (
                    <li
                        key={row.resource}
                        className="flex flex-col gap-2 border-b border-line px-4 py-3 last:border-b-0"
                    >
                        <span className="font-mono text-small text-ink [overflow-wrap:anywhere]">
                            {row.resource}
                        </span>
                        <Share share={row.ownUs / busiest}>{ms(row.ownUs)}</Share>
                        <dl className="grid grid-cols-3 gap-2 text-meta">
                            <div>
                                <dt className="text-ink-3">{columns.ticks}</dt>
                                <dd className="font-mono text-ink">{ms(row.ticksUs)}</dd>
                            </div>
                            <div>
                                <dt className="text-ink-3">{columns.events}</dt>
                                <dd className="font-mono text-ink">{ms(row.eventsUs)}</dd>
                            </div>
                            <div>
                                <dt className="text-ink-3">{columns.longestShort}</dt>
                                <dd
                                    className={cn(
                                        'font-mono text-ink',
                                        holdsUp(row.longestUs) && 'text-warning',
                                    )}
                                >
                                    {ms(row.longestUs)}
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
                        <th scope="col" className={cn(table.th, 'min-w-40')}>
                            {columns.resource}
                        </th>
                        <th scope="col" className={cn(table.th, 'min-w-48')}>
                            <Toggletip
                                tip={words.ownTip}
                                className="rounded-xs underline decoration-dotted underline-offset-2"
                            >
                                {columns.own}
                            </Toggletip>
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            {columns.ticks}
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            {columns.events}
                        </th>
                        <th scope="col" className={cn(table.th, 'text-right')}>
                            {columns.longest}
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {detail.resources.map((row) => (
                        <tr key={row.resource} className={table.row}>
                            <td className={cn(table.td, table.mono)}>{row.resource}</td>
                            <td className={table.td}>
                                <Share share={row.ownUs / busiest}>{ms(row.ownUs)}</Share>
                            </td>
                            <td className={cn(table.td, table.mono, 'text-right')}>{ms(row.ticksUs)}</td>
                            <td className={cn(table.td, table.mono, 'text-right')}>{ms(row.eventsUs)}</td>
                            <td className={cn(table.td, 'text-right')}>
                                <span className={cn(table.mono, holdsUp(row.longestUs) && 'text-warning')}>
                                    {ms(row.longestUs)}
                                </span>
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

type Row = { name: string; resource: string; count: string; totalUs: number; longestUs: number };

/** The events or the threads, by time in all. */
function Rows({ rows, empty }: { rows: Row[]; empty: string }) {
    const { t } = useI18n();
    const words = t.debug.profiler;
    const numbers = useNumbers(1);
    if (rows.length === 0) {
        return <p className="p-5 text-small text-ink-3 max-md:p-4">{empty}</p>;
    }
    return (
        <ul className="flex flex-col">
            {rows.map((row) => (
                <li
                    key={`${row.resource} ${row.name}`}
                    className="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-x-6 gap-y-1.5 border-b border-line px-5 py-3 last:border-b-0 max-md:grid-cols-1 max-md:px-4"
                >
                    <div className="flex min-w-0 flex-col gap-0.5">
                        <span className="font-mono text-small text-ink [overflow-wrap:anywhere]">
                            {row.name}
                        </span>
                        <span className="text-meta text-ink-3">
                            <span className="font-mono text-ink-2">{row.resource}</span> · {row.count}
                        </span>
                    </div>
                    <span className="flex gap-5 font-mono text-small max-md:justify-between">
                        <span className="flex flex-col items-end">
                            <span className="text-ink">{words.ms(numbers.ms(row.totalUs))}</span>
                            <span className="text-micro text-ink-3">{words.inAll}</span>
                        </span>
                        <span className="flex flex-col items-end">
                            <span className={cn('text-ink', holdsUp(row.longestUs) && 'text-warning')}>
                                {words.ms(numbers.ms(row.longestUs))}
                            </span>
                            <span className="text-micro text-ink-3">{words.longest}</span>
                        </span>
                    </span>
                </li>
            ))}
        </ul>
    );
}
