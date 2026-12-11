import { Activity, Gauge, OctagonX, RotateCw, Square, TimerOff, type LucideIcon } from 'lucide-react';
import { useId } from 'react';

import type { MetricsSeries } from '../api/generated/MetricsSeries';
import type { TimelineEvent } from '../api/generated/TimelineEvent';
import { formatClock, formatDay, knownZone } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useSchedule } from '../schedule/context';
import { onlineShare, runCounts, usePeriodEvents, usePeriodSeries, valuesOf } from './data';
import type { Period } from './period';
import { total } from './Tiles';

type CellState = 'up' | 'part' | 'down' | 'none';

/** Observer takes a sample every five seconds: the counts of a bucket are samples. */
const SLOT_SECONDS = 5;

/** An hour of the server's zone, and how much of it the server was online. */
export type Hour = {
    /** Its start, Unix seconds. */
    start: number;
    /** Its day in the zone, `2026-12-11`, and its hour, 0 to 23. */
    day: string;
    hour: number;
    observed: number;
    online: number;
};

const CELL: Record<CellState, string> = {
    up: 'bg-success/55',
    part: 'bg-warning-fill',
    down: 'bg-danger',
    none: 'border border-dashed border-line-strong',
};

const PROBLEMS = ['mainThreadStalled', 'heartbeatLate', 'watchdogBark', 'httpLate'] as const;

/** Each bucket's day and hour in `zone`, from one formatter: a week has 672 buckets. */
const hourOf = (zone: string) => {
    const parts = new Intl.DateTimeFormat('en-CA', {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        hourCycle: 'h23',
        timeZone: knownZone(zone),
    });
    return (seconds: number) => {
        const read = parts.formatToParts(new Date(seconds * 1000));
        const part = (type: Intl.DateTimeFormatPartTypes) =>
            read.find((each) => each.type === type)?.value ?? '';
        return { day: `${part('year')}-${part('month')}-${part('day')}`, hour: Number(part('hour')) };
    };
};

/** The buckets grouped by the hour of the zone they fall in, oldest first. */
export const hoursOf = (page: MetricsSeries, zone: string): Hour[] => {
    const read = hourOf(zone);
    const hours: Hour[] = [];
    for (let index = 0; index < page.buckets; index += 1) {
        const start = page.from + index * page.step;
        const { day, hour } = read(start);
        const last = hours.at(-1);
        if (last !== undefined && last.day === day && last.hour === hour) {
            last.observed += page.observed[index] ?? 0;
            last.online += page.online[index] ?? 0;
        } else {
            hours.push({
                start,
                day,
                hour,
                observed: page.observed[index] ?? 0,
                online: page.online[index] ?? 0,
            });
        }
    }
    return hours;
};

/** The hour as the zone's clock starts it, `21:00`, even for a first hour the period cuts. */
export const hourClock = (hour: Pick<Hour, 'hour'>) => `${String(hour.hour).padStart(2, '0')}:00`;

export const stateOf = (hour: Pick<Hour, 'observed' | 'online'>): CellState => {
    if (hour.observed === 0) {
        return 'none';
    }
    if (hour.online >= hour.observed) {
        return 'up';
    }
    return hour.online * 2 >= hour.observed ? 'part' : 'down';
};

/**
 * Hour by hour, whether the server was online over the period: one row for a day, a row a day for
 * a week; then its restarts, crashes, hangs and stops, and how long it ran degraded and why.
 */
export function Availability({ period }: { period: Period }) {
    const { t, locale, format } = useI18n();
    const words = t.overview.availability;
    const zone = useSchedule().zone ?? 'UTC';
    const series = usePeriodSeries(period);
    const events = usePeriodEvents(period);
    const titleId = useId();
    const page = series.data ?? null;
    const over = t.overview.period.over[period];
    const share = page === null ? null : onlineShare(page);
    const hours = page === null ? [] : hoursOf(page, zone);
    const label = (hour: Hour) => {
        const clock = hourClock(hour);
        const name = period === '24h' ? clock : `${formatDay(locale, hour.start * 1000, zone)} ${clock}`;
        const state = stateOf(hour);
        const cell = words.cell(name, words.states[state]);
        const offline = Math.max(0, hour.observed - hour.online) * SLOT_SECONDS;
        return state === 'part' || state === 'down' ? words.offlineFor(cell, format.duration(offline)) : cell;
    };
    const troubled = hours.filter((hour) => stateOf(hour) !== 'up' && stateOf(hour) !== 'none');

    return (
        <section className="card" aria-labelledby={titleId}>
            <div className="card-head">
                <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                    <Activity size={14} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <h2 id={titleId} className="card-title">
                    {words.title}
                </h2>
                {page !== null && (
                    <span className="text-meta text-ink-3">
                        {share === null
                            ? words.notWatched(over)
                            : words.online(
                                  format.number(share, { style: 'percent', maximumFractionDigits: 1 }),
                                  over,
                              )}
                    </span>
                )}
            </div>
            <div className="card-body flex flex-col gap-3.5 max-md:p-4">
                {page !== null &&
                    (period === '24h' ? (
                        <DayRow hours={hours} label={label} />
                    ) : (
                        <WeekGrid hours={hours} label={label} />
                    ))}
                <div className="sr-only">
                    <p>{troubled.length === 0 ? words.allOnline(over) : words.caption}</p>
                    {troubled.length > 0 && (
                        <ul>
                            {troubled.map((hour) => (
                                <li key={hour.start}>{label(hour)}</li>
                            ))}
                        </ul>
                    )}
                </div>
                <RunFacts period={period} events={events.data?.events ?? null} />
                {page !== null && <DegradedLine page={page} />}
                <ul className="flex flex-wrap gap-x-4 gap-y-1.5 text-meta text-ink-3" aria-hidden="true">
                    {(['up', 'part', 'down', 'none'] as const).map((state) => (
                        <li key={state} className="inline-flex items-center gap-1.5">
                            <span className={cn('size-2.5 rounded-[3px]', CELL[state])} />
                            {words.states[state]}
                        </li>
                    ))}
                </ul>
            </div>
        </section>
    );
}

/** A day as one row of hours, a time every three hours under it, every six on a phone. */
function DayRow({ hours, label }: { hours: Hour[]; label: (hour: Hour) => string }) {
    const columns = { gridTemplateColumns: `repeat(${hours.length}, minmax(0, 1fr))` };
    return (
        <div aria-hidden="true">
            <div className="grid gap-0.75 max-md:gap-0.5" style={columns}>
                {hours.map((hour) => (
                    <span
                        key={hour.start}
                        title={label(hour)}
                        className={cn(
                            'h-7.5 rounded-[4px] max-md:h-6.5 max-md:rounded-[3px]',
                            CELL[stateOf(hour)],
                        )}
                    />
                ))}
            </div>
            <div className="mt-1.5 grid gap-0.75 max-md:gap-0.5" style={columns}>
                {hours.map((hour) => (
                    <span
                        key={hour.start}
                        className={cn(
                            'font-mono text-micro whitespace-nowrap text-ink-3',
                            hour.hour % 3 !== 0 && 'invisible',
                            hour.hour % 6 !== 0 && 'max-md:invisible',
                        )}
                    >
                        {hourClock(hour)}
                    </span>
                ))}
            </div>
        </div>
    );
}

/** A week as a row a day, a column an hour, the hours numbered every three, every six on a phone. */
function WeekGrid({ hours, label }: { hours: Hour[]; label: (hour: Hour) => string }) {
    const { locale } = useI18n();
    const zone = useSchedule().zone ?? 'UTC';
    const days = [...new Set(hours.map((hour) => hour.day))];
    return (
        <div
            className="grid grid-cols-[52px_repeat(24,minmax(0,1fr))] items-center gap-0.75 max-md:grid-cols-[42px_repeat(24,minmax(0,1fr))] max-md:gap-0.5"
            aria-hidden="true"
        >
            <span />
            {Array.from({ length: 24 }, (_, hour) => (
                <span
                    key={hour}
                    className={cn(
                        'font-mono text-micro text-ink-3',
                        hour % 3 !== 0 && 'invisible',
                        hour % 6 !== 0 && 'max-md:invisible',
                    )}
                >
                    {String(hour).padStart(2, '0')}
                </span>
            ))}
            {days.map((day) => {
                const row = hours.filter((hour) => hour.day === day);
                const first = row[0];
                return [
                    <span key={day} className="font-mono text-micro whitespace-nowrap text-ink-3">
                        {first === undefined
                            ? day
                            : formatDay(locale, first.start * 1000, zone, { weekday: true })}
                    </span>,
                    ...Array.from({ length: 24 }, (_, at) => {
                        const hour = row.find((each) => each.hour === at);
                        return hour === undefined ? (
                            <span key={`${day}-${at}`} />
                        ) : (
                            <span
                                key={hour.start}
                                title={label(hour)}
                                className={cn(
                                    'h-4.5 rounded-[3px] max-md:h-3.5 max-md:rounded-[2px]',
                                    CELL[stateOf(hour)],
                                )}
                            />
                        );
                    }),
                ];
            })}
        </div>
    );
}

/**
 * The period's restarts, crashes, hangs and stops: each with its time when there are four at most,
 * counted when there are more.
 */
function RunFacts({ period, events }: { period: Period; events: readonly TimelineEvent[] | null }) {
    const { t, locale, format } = useI18n();
    const words = t.overview.availability;
    const zone = useSchedule().zone ?? 'UTC';
    if (events === null) {
        return null;
    }
    const runs = events.filter(
        (event) =>
            event.detail.kind === 'restart' || event.detail.kind === 'stop' || event.detail.kind === 'crash',
    );
    if (runs.length === 0) {
        return null;
    }
    const time = (seconds: number) => {
        const clock = formatClock(locale, seconds * 1000, zone);
        return period === '24h' ? clock : `${formatDay(locale, seconds * 1000, zone)} ${clock}`;
    };
    let facts: { key: string; icon: LucideIcon; text: string }[];
    if (runs.length <= 4) {
        facts = runs.map((event) => {
            const { detail } = event;
            if (detail.kind === 'crash') {
                const back =
                    detail.backOnlineAt === null ? null : format.duration(detail.backOnlineAt - event.at);
                return detail.hang
                    ? { key: event.key, icon: TimerOff, text: words.hang(time(event.at)) }
                    : {
                          key: event.key,
                          icon: OctagonX,
                          text:
                              back === null
                                  ? words.crash(time(event.at))
                                  : words.crashBack(time(event.at), back),
                      };
            }
            return detail.kind === 'stop'
                ? { key: event.key, icon: Square, text: words.stop(time(event.at)) }
                : { key: event.key, icon: RotateCw, text: words.restart(time(event.at)) };
        });
    } else {
        const counts = runCounts(runs);
        facts = [
            { key: 'restarts', icon: RotateCw, text: words.restarts(counts.restarts) },
            { key: 'crashes', icon: OctagonX, text: words.crashes(counts.crashes) },
            { key: 'hangs', icon: TimerOff, text: words.hangs(counts.hangs) },
            { key: 'stops', icon: Square, text: words.stops(counts.stops) },
        ].filter((fact) => !fact.text.startsWith(format.number(0)));
    }
    return (
        <ul className="flex flex-wrap gap-x-4.5 gap-y-1.5 text-small text-ink-2">
            {facts.map(({ key, icon: Icon, text }) => (
                <li key={key} className="inline-flex items-center gap-1.5">
                    <Icon size={14} strokeWidth={1.5} className="shrink-0 text-ink-3" aria-hidden="true" />
                    {text}
                </li>
            ))}
        </ul>
    );
}

/** How long the server ran degraded over the period, and the time of each problem behind it. */
function DegradedLine({ page }: { page: MetricsSeries }) {
    const { t, format } = useI18n();
    const words = t.overview.availability;
    const degraded = total(valuesOf(page, 'degraded'));
    if (degraded === null) {
        return null;
    }
    const parts = PROBLEMS.map((problem) => ({ problem, seconds: total(valuesOf(page, problem)) ?? 0 }))
        .filter((part) => part.seconds > 0)
        .toSorted((a, b) => b.seconds - a.seconds)
        .map((part) => words.problem(words.problems[part.problem], format.duration(part.seconds)));
    return (
        <p className="inline-flex items-start gap-1.5 text-small text-ink-2">
            <Gauge size={14} strokeWidth={1.5} className="mt-0.75 shrink-0 text-ink-3" aria-hidden="true" />
            {degraded === 0 ? words.neverDegraded : words.degraded(format.duration(degraded), parts)}
        </p>
    );
}
