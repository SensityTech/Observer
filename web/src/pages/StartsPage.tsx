import { useQuery } from '@tanstack/react-query';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { useId, useState } from 'react';

import type { StartComparison } from '../api/generated/StartComparison';
import type { StartRow } from '../api/generated/StartRow';
import type { StartSummary } from '../api/generated/StartSummary';
import { isFeatureDisabled, startHistoryQuery, startQuery } from '../api/statistics';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { table } from '../components/table';
import { Share, Tile, Tiles } from '../debug/parts';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { PHONE, useMedia } from '../lib/useMedia';
import { useWhen } from '../lib/useWhen';

const SORTS = ['change', 'time', 'order'] as const;
type Sort = (typeof SORTS)[number];

/** The starts the list shows before the rest are asked for. */
const LISTED = 10;
/** The starts the median is taken over. */
const MEDIAN_OF = 20;
/** A change smaller than this is the console's own noise. */
const NOISE_MS = 100;
/** The places the chart has at least: a few starts stay bars, not blocks. */
const CHART_PLACES = 20;
/** A last start this much longer than the median stands out. */
const SLOW_SHARE = 1.2;

const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];

/** The median of the latest starts that became ready. */
const medianOf = (starts: StartSummary[]) =>
    median(starts.slice(0, MEDIAN_OF).flatMap((start) => (start.tookMs === null ? [] : [start.tookMs])));

/** A start that took well over the median. */
const slow = (start: StartSummary, middle: number | undefined) =>
    start.tookMs !== null && middle !== undefined && start.tookMs > middle * SLOW_SHARE;

/** Starts: how long each start of FXServer took, and each resource's part in it. */
export function StartsPage() {
    const { t } = useI18n();
    const words = t.starts;
    const starts = useQuery(startHistoryQuery);
    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">{words.title}</h1>
            </div>
            <p className="-mt-2 max-w-3xl text-body text-pretty text-ink-2">{words.lead}</p>
            {starts.isPending && (
                <div className="skeleton h-40 rounded-card" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                </div>
            )}
            {starts.isError && (
                <Notice tone={isFeatureDisabled(starts.error) ? 'neutral' : 'danger'}>
                    {errorMessage(t, starts.error)}
                </Notice>
            )}
            {starts.data !== undefined &&
                (starts.data.starts.length === 0 ? (
                    <Notice>{words.none}</Notice>
                ) : (
                    <Starts starts={starts.data.starts} />
                ))}
        </div>
    );
}

/** How a time reads: milliseconds under a second, seconds above, with fewer digits as it grows. */
const useTime = () => {
    const { t, format } = useI18n();
    return (ms: number) =>
        ms < 1000
            ? `${format.number(ms)} ms`
            : `${format.number(ms / 1000, { maximumFractionDigits: ms >= 10_000 ? 1 : 2, minimumFractionDigits: ms >= 10_000 ? 1 : 2 })} ${t.starts.seconds}`;
};

/** How long a whole start took: seconds with one decimal, the unit apart for a tile's value. */
const useStartSeconds = () => {
    const { t, format } = useI18n();
    const value = (ms: number) =>
        format.number(ms / 1000, { maximumFractionDigits: 1, minimumFractionDigits: 1 });
    return { value, text: (ms: number | null) => (ms === null ? '—' : `${value(ms)} ${t.starts.seconds}`) };
};

function Starts({ starts }: { starts: StartSummary[] }) {
    const [picked, setPicked] = useState<number | null>(null);
    const shown = starts.find((start) => start.id === picked) ?? starts[0];
    return (
        <>
            <Totals starts={starts} />
            <Chart starts={starts} shown={shown?.id ?? null} />
            <List starts={starts} shown={shown?.id ?? null} onPick={setPicked} />
            {shown !== undefined && <Shown key={shown.id} start={shown} starts={starts} />}
        </>
    );
}

function Totals({ starts }: { starts: StartSummary[] }) {
    const { t, format } = useI18n();
    const words = t.starts.tiles;
    const time = useTime();
    const [last, before] = starts;
    const took = starts
        .slice(0, MEDIAN_OF)
        .map((start) => start.tookMs)
        .filter((ms): ms is number => ms !== null);
    const middle = median(took);
    const change = last?.tookMs != null && before?.tookMs != null ? last.tookMs - before.tookMs : null;
    const seconds = useStartSeconds().value;
    if (last === undefined) {
        return null;
    }
    return (
        <Tiles label={t.starts.title}>
            <Tile
                label={words.last}
                value={last.tookMs === null ? '—' : seconds(last.tookMs)}
                unit={t.starts.seconds}
                about={
                    last.tookMs === null
                        ? words.lastNone
                        : change === null
                          ? words.lastFirst
                          : words.lastAbout(`${change >= 0 ? '+' : '−'}${time(Math.abs(change))}`)
                }
                warning={last.tookMs !== null && middle !== undefined && last.tookMs > middle * SLOW_SHARE}
            />
            <Tile
                label={words.median}
                value={middle === undefined ? '—' : seconds(middle)}
                unit={t.starts.seconds}
                about={words.medianAbout(took.length)}
            />
            <Tile
                label={words.slowest}
                value={last.slowest === null ? '—' : (time(last.slowest.ms).split(' ')[0] ?? '')}
                unit={last.slowest === null ? '' : (time(last.slowest.ms).split(' ')[1] ?? '')}
                about={last.slowest === null ? words.slowestNone : words.slowestAbout(last.slowest.resource)}
            />
            <Tile
                label={words.failed}
                value={format.number(last.failed)}
                unit={words.failedUnit(last.failed)}
                about={words.failedAbout}
                warning={last.failed > 0}
            />
        </Tiles>
    );
}

/** A top for the scale that reads as a round figure. */
const roundTop = (ms: number) =>
    [10_000, 20_000, 30_000, 50_000, 60_000, 120_000, 300_000, 600_000].find((top) => top >= ms) ??
    Math.ceil(ms / 600_000) * 600_000;

function Chart({ starts, shown }: { starts: StartSummary[]; shown: number | null }) {
    const { t, format } = useI18n();
    const words = t.starts;
    const when = useWhen();
    const time = useTime();
    const titleId = useId();
    const oldest = starts.toReversed();
    const top = roundTop(Math.max(1000, ...oldest.map((start) => start.tookMs ?? 0)) * 1.05);
    const bar = 600 / Math.max(CHART_PLACES, oldest.length);
    // The newest start stands at the right edge, whatever the count.
    const offset = 600 - bar * oldest.length;
    const width = Math.min(bar - 1, Math.max(bar * 0.6, bar - 4));
    const [first, last] = [oldest[0], oldest.at(-1)];
    return (
        <section className="card flex flex-col gap-2.5 px-5 py-4 max-md:px-4" aria-labelledby={titleId}>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                <h2 id={titleId} className="text-small font-semibold text-ink">
                    {words.chart}
                </h2>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="size-2.5 rounded-[2px] bg-accent" aria-hidden="true" />
                    {words.chartRestarted}
                </span>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="size-2.5 rounded-[2px] bg-warning" aria-hidden="true" />
                    {words.chartRecovery}
                </span>
                <span className="flex items-center gap-1.5 text-meta text-ink-2">
                    <span className="size-2.5 rounded-[2px] bg-ink" aria-hidden="true" />
                    {words.chartShown}
                </span>
                <span className="ml-auto font-mono text-micro text-ink-3">
                    {format.number(top / 1000)} {words.seconds}
                </span>
            </div>
            <svg
                className="block h-24 w-full"
                viewBox="0 0 600 96"
                preserveAspectRatio="none"
                {...{
                    role: 'img',
                    'aria-label': words.chartLabel(
                        oldest.length,
                        last?.tookMs == null ? '—' : time(last.tookMs),
                    ),
                }}
            >
                <path
                    d="M0 95.5H600"
                    className="stroke-line"
                    strokeWidth={1}
                    vectorEffect="non-scaling-stroke"
                />
                {oldest.map((start, index) => {
                    const height = start.tookMs === null ? 1 : Math.max(1, (start.tookMs / top) * 92);
                    return (
                        <rect
                            key={start.id}
                            x={offset + index * bar + (bar - width) / 2}
                            y={95 - height}
                            width={width}
                            height={height}
                            rx={1.5}
                            className={
                                start.id === shown
                                    ? 'fill-ink'
                                    : start.kind === 'recovery'
                                      ? 'fill-warning'
                                      : 'fill-accent'
                            }
                            opacity={start.id === shown ? 1 : 0.8}
                        />
                    );
                })}
            </svg>
            {first !== undefined && last !== undefined && (
                <div className="flex justify-between font-mono text-micro text-ink-3">
                    <span>{when(first.startedAt).both}</span>
                    <span>{when(last.startedAt).both}</span>
                </div>
            )}
        </section>
    );
}

function List({
    starts,
    shown,
    onPick,
}: {
    starts: StartSummary[];
    shown: number | null;
    onPick: (id: number) => void;
}) {
    const { t, format } = useI18n();
    const words = t.starts;
    const when = useWhen();
    const time = useTime();
    const phone = useMedia(PHONE);
    const titleId = useId();
    const [all, setAll] = useState(false);
    const listed = all ? starts : starts.slice(0, LISTED);
    const seconds = useStartSeconds().text;
    const middle = medianOf(starts);
    return (
        <section className="card min-w-0" aria-labelledby={titleId}>
            <div className="flex items-baseline justify-between border-b border-line px-5 py-4 max-md:px-4">
                <h2 id={titleId} className="card-title">
                    {words.list}
                </h2>
                <span className="text-meta text-ink-3">{words.kept(starts.length)}</span>
            </div>
            {phone ? (
                <ul className="flex flex-col">
                    {listed.map((start) => (
                        <li key={start.id} className="border-b border-line last:border-b-0">
                            <button
                                type="button"
                                aria-pressed={start.id === shown}
                                aria-label={words.show(when(start.startedAt).both)}
                                className={cn(
                                    'flex w-full flex-col gap-1.5 px-4 py-3 text-left',
                                    start.id === shown && 'bg-accent-soft',
                                    start.id === listed.at(-1)?.id &&
                                        listed.length === starts.length &&
                                        'rounded-b-card',
                                )}
                                onClick={() => onPick(start.id)}
                            >
                                <span className="flex w-full items-baseline justify-between gap-2">
                                    <span className="font-mono text-small text-ink">
                                        {when(start.startedAt).both}
                                    </span>
                                    <span
                                        className={cn(
                                            'font-mono text-small font-semibold text-ink',
                                            slow(start, middle) && 'text-warning',
                                        )}
                                    >
                                        {seconds(start.tookMs)}
                                    </span>
                                </span>
                                <span className="flex flex-wrap items-center gap-2 text-meta text-ink-2">
                                    <Chip tone={start.kind === 'recovery' ? 'warning' : 'neutral'}>
                                        {words.kinds[start.kind]}
                                    </Chip>
                                    <span>{words.resources(start.started)}</span>
                                    {start.failed > 0 && (
                                        <Chip tone="danger">{words.didNotStartChip(start.failed)}</Chip>
                                    )}
                                </span>
                            </button>
                        </li>
                    ))}
                </ul>
            ) : (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <caption className="sr-only">{words.list}</caption>
                        <thead>
                            <tr>
                                <th scope="col" className={table.th}>
                                    {words.columns.when}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.columns.kind}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.build}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.took}
                                </th>
                                <th scope="col" className={cn(table.th, 'text-right')}>
                                    {words.columns.resources}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.columns.slowest}
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {listed.map((start) => {
                                const current = start.id === shown;
                                const at = when(start.startedAt);
                                return (
                                    <tr
                                        key={start.id}
                                        className={cn(
                                            table.row,
                                            current && 'bg-accent-soft hover:bg-accent-soft',
                                        )}
                                    >
                                        <td className={table.td}>
                                            <button
                                                type="button"
                                                aria-pressed={current}
                                                aria-label={words.show(at.both)}
                                                className="flex flex-col items-start rounded-xs text-left"
                                                onClick={() => onPick(start.id)}
                                            >
                                                <span className={cn(table.mono, current && 'font-semibold')}>
                                                    {at.time}
                                                </span>
                                                {/* --ink-3 on the tint of the start shown falls under AA in the light theme. */}
                                                <span
                                                    className={cn(
                                                        'text-meta',
                                                        current ? 'text-ink-2' : 'text-ink-3',
                                                    )}
                                                >
                                                    {at.day}
                                                </span>
                                            </button>
                                        </td>
                                        <td className={table.td}>
                                            <Chip tone={start.kind === 'recovery' ? 'warning' : 'neutral'}>
                                                {words.kinds[start.kind]}
                                            </Chip>
                                        </td>
                                        <td className={cn(table.td, table.mono, 'text-right')}>
                                            {start.build ?? '—'}
                                        </td>
                                        <td className={cn(table.td, 'text-right')}>
                                            <span
                                                className={cn(
                                                    table.mono,
                                                    slow(start, middle) && 'text-warning',
                                                )}
                                            >
                                                {seconds(start.tookMs)}
                                            </span>
                                        </td>
                                        <td className={cn(table.td, 'text-right')}>
                                            <span className="flex items-center justify-end gap-2">
                                                <span className={table.mono}>
                                                    {format.number(start.started)}
                                                </span>
                                                {start.failed > 0 && (
                                                    <Chip tone="danger">
                                                        {words.failedChip(start.failed)}
                                                    </Chip>
                                                )}
                                            </span>
                                        </td>
                                        <td className={table.td}>
                                            {start.slowest !== null && (
                                                <span className="flex items-baseline gap-2">
                                                    <span className={table.mono}>
                                                        {start.slowest.resource}
                                                    </span>
                                                    <span
                                                        className={cn(
                                                            'font-mono text-meta',
                                                            current ? 'text-ink-2' : 'text-ink-3',
                                                        )}
                                                    >
                                                        {time(start.slowest.ms)}
                                                    </span>
                                                </span>
                                            )}
                                        </td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            )}
            {listed.length < starts.length && (
                <div className="border-t border-line px-5 py-3 max-md:px-4">
                    <button
                        type="button"
                        className="rounded-xs text-small font-medium text-ink-2 underline underline-offset-2 hover:text-ink"
                        onClick={() => setAll(true)}
                    >
                        {words.showAll(starts.length)}
                    </button>
                </div>
            )}
        </section>
    );
}

/** The start picked, set beside the one before it or the one chosen. */
function Shown({ start, starts }: { start: StartSummary; starts: StartSummary[] }) {
    const { t } = useI18n();
    const [against, setAgainst] = useState<number | null>(null);
    const comparison = useQuery(startQuery(start.id, against));
    return (
        <>
            <Heading start={start} starts={starts} comparison={comparison.data} onAgainst={setAgainst} />
            {comparison.isPending && (
                <div className="skeleton h-40 rounded-card" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                </div>
            )}
            {comparison.isError && <Notice tone="danger">{errorMessage(t, comparison.error)}</Notice>}
            {comparison.data !== undefined && <Resources comparison={comparison.data} />}
        </>
    );
}

function Heading({
    start,
    starts,
    comparison,
    onAgainst,
}: {
    start: StartSummary;
    starts: StartSummary[];
    comparison: StartComparison | undefined;
    onAgainst: (id: number) => void;
}) {
    const { t } = useI18n();
    const words = t.starts;
    const when = useWhen();
    const seconds = useStartSeconds().text;
    const selectId = useId();
    const index = starts.findIndex((other) => other.id === start.id);
    const previous = starts[index + 1];
    const others = starts.filter((other) => other.id !== start.id);
    const meta = [
        words.kinds[start.kind],
        start.build === null ? null : words.meta.build(start.build),
        start.tookMs === null ? null : seconds(start.tookMs),
        words.meta.started(start.started, start.failed),
        start.cut ? words.meta.cut : null,
    ].filter((part): part is string => part !== null);
    return (
        <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2 pt-1">
            <div className="flex flex-col gap-0.5">
                <h2 className="text-[18px] font-semibold tracking-tight text-ink">
                    {words.heading(when(start.startedAt).inline)}
                </h2>
                <span className="text-meta text-ink-3">{meta.join(' · ')}</span>
            </div>
            {others.length > 0 && (
                <div className="flex items-center gap-2 text-small text-ink-2 max-md:w-full max-md:flex-col max-md:items-stretch">
                    <label htmlFor={selectId}>{words.compare}</label>
                    <select
                        id={selectId}
                        className={cn(inputClass, 'h-8 w-60 text-small max-md:h-11 max-md:w-full')}
                        value={comparison?.against?.id ?? ''}
                        onChange={(event) => onAgainst(Number(event.target.value))}
                    >
                        {comparison?.against == null && <option value="">{words.nothingBefore}</option>}
                        {others.map((other) => (
                            <option key={other.id} value={other.id}>
                                {other.id === previous?.id
                                    ? words.before(when(other.startedAt).both)
                                    : when(other.startedAt).both}
                            </option>
                        ))}
                    </select>
                </div>
            )}
        </div>
    );
}

/** A row's change, in words or with an arrow; a colour never says it alone. */
function Change({ row }: { row: StartRow }) {
    const { t } = useI18n();
    const words = t.starts;
    const time = useTime();
    if (row.ms === null) {
        return <Chip tone="danger">{words.didNotStart}</Chip>;
    }
    if (row.before === null) {
        return null;
    }
    if (row.before === 'absent') {
        return <Chip tone="accent">{words.new}</Chip>;
    }
    if (row.before === 'failed') {
        return <Chip>{words.failedBefore}</Chip>;
    }
    const change = row.deltaMs ?? 0;
    if (Math.abs(change) < NOISE_MS) {
        return <span className="font-mono text-small text-ink-3">{words.same}</span>;
    }
    const slower = change > 0;
    const amount = `${slower ? '+' : '−'}${time(Math.abs(change))}`;
    return (
        <span
            className={cn(
                'inline-flex items-center gap-1 font-mono text-small',
                slower ? 'text-warning' : 'text-success',
            )}
            title={slower ? words.slower(time(Math.abs(change))) : words.faster(time(Math.abs(change)))}
        >
            {slower ? (
                <ArrowUp size={13} strokeWidth={2} aria-hidden="true" />
            ) : (
                <ArrowDown size={13} strokeWidth={2} aria-hidden="true" />
            )}
            <span className="sr-only">
                {slower ? words.slower(time(Math.abs(change))) : words.faster(time(Math.abs(change)))}
            </span>
            <span aria-hidden="true">{amount}</span>
        </span>
    );
}

/** How much a row stands out by its change: a resource that failed or is new comes first. */
const weight = (row: StartRow) =>
    row.ms === null || row.before === 'absent' || row.before === 'failed'
        ? Number.MAX_SAFE_INTEGER
        : Math.abs(row.deltaMs ?? 0);

function Resources({ comparison }: { comparison: StartComparison }) {
    const { t } = useI18n();
    const words = t.starts;
    const time = useTime();
    const phone = useMedia(PHONE);
    const [sort, setSort] = useState<Sort>('change');
    const busiest = Math.max(1, ...comparison.resources.map((row) => row.ms ?? 0));
    const rows =
        sort === 'order'
            ? comparison.resources
            : comparison.resources.toSorted((a, b) =>
                  sort === 'time' ? (b.ms ?? -1) - (a.ms ?? -1) : weight(b) - weight(a),
              );
    const before = (row: StartRow) => (row.beforeMs === null ? '—' : time(row.beforeMs));
    return (
        <>
            <Segmented
                label={words.sort}
                choices={SORTS}
                value={sort}
                words={words.sorts}
                onChange={setSort}
            />
            <section className="card min-w-0" aria-label={words.cols.resource}>
                {phone ? (
                    <ul className="flex flex-col">
                        {rows.map((row) => (
                            <li
                                key={row.resource}
                                className="flex flex-col gap-2 border-b border-line px-4 py-3 last:border-b-0"
                            >
                                <span className="flex items-center justify-between gap-2">
                                    <span className="font-mono text-small text-ink [overflow-wrap:anywhere]">
                                        {row.resource}
                                    </span>
                                    <Change row={row} />
                                </span>
                                {row.ms !== null && <Share share={row.ms / busiest}>{time(row.ms)}</Share>}
                                {row.beforeMs !== null && (
                                    <span className="font-mono text-meta text-ink-3">
                                        {words.beforeAt(time(row.beforeMs))}
                                    </span>
                                )}
                            </li>
                        ))}
                    </ul>
                ) : (
                    <div className={table.scroll}>
                        <table className={table.table}>
                            <caption className="sr-only">{words.cols.resource}</caption>
                            <thead>
                                <tr>
                                    <th scope="col" className={cn(table.th, 'min-w-44')}>
                                        {words.cols.resource}
                                    </th>
                                    <th scope="col" className={cn(table.th, 'min-w-52')}>
                                        {words.cols.time}
                                    </th>
                                    {comparison.against !== null && (
                                        <>
                                            <th scope="col" className={cn(table.th, 'text-right')}>
                                                {words.cols.before}
                                            </th>
                                            <th scope="col" className={cn(table.th, 'text-right')}>
                                                {words.cols.change}
                                            </th>
                                        </>
                                    )}
                                </tr>
                            </thead>
                            <tbody>
                                {rows.map((row) => (
                                    <tr key={row.resource} className={table.row}>
                                        <td className={cn(table.td, table.mono)}>{row.resource}</td>
                                        <td className={table.td}>
                                            {row.ms === null ? (
                                                <Chip tone="danger">{words.didNotStart}</Chip>
                                            ) : (
                                                <Share share={row.ms / busiest}>{time(row.ms)}</Share>
                                            )}
                                        </td>
                                        {comparison.against !== null && (
                                            <>
                                                <td
                                                    className={cn(
                                                        table.td,
                                                        table.mono,
                                                        'text-right text-ink-2',
                                                    )}
                                                >
                                                    {before(row)}
                                                </td>
                                                <td className={cn(table.td, 'text-right')}>
                                                    {row.ms !== null && <Change row={row} />}
                                                </td>
                                            </>
                                        )}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
                {comparison.gone.length > 0 && (
                    <div className="flex flex-wrap items-center gap-2 border-t border-line px-5 py-3 text-small text-ink-2 max-md:px-4">
                        <span>{words.gone}</span>
                        {comparison.gone.map((resource) => (
                            <span key={resource} className="font-mono text-ink">
                                {resource}
                            </span>
                        ))}
                    </div>
                )}
            </section>
            <p className="-mt-2 max-w-3xl text-meta text-pretty text-ink-3">{words.footnote}</p>
        </>
    );
}
