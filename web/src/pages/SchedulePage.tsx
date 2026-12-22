import { useMutation } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
    CalendarClock,
    CalendarX2,
    Clock,
    History,
    RotateCw,
    SkipForward,
    Undo2,
    X,
    type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { Permission } from '../api/generated/Permission';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { cancelOnce, delayNext, restoreSkipped, skipNext } from '../api/schedule';
import { allows, useMe } from '../auth/me';
import { Button, buttonVariants } from '../components/Button';
import { Card } from '../components/Card';
import { Chip } from '../components/Chip';
import { Menu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { knownZone } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { useLinkState } from '../live/context';
import { cn } from '../lib/cn';
import { secondsUntil, useNow } from '../lib/useNow';
import { useSchedule } from '../schedule/context';
import { OnceDialog } from '../schedule/OnceDialog';
import { dueAt, onceBlocked, skippedByHand, standingOf } from '../schedule/plan';
import { useZoned } from '../schedule/useZoned';
import { useServerStatus } from '../server/context';
import { isRunning } from '../server/state';
import { MovedSettings } from '../settings/Moved';

const DELAYS = [5, 15, 30, 60, 120];
const MEGABYTE = 1024 * 1024;

type Outcome = {
    tone: 'neutral' | 'success' | 'warning' | 'danger';
    message: string;
    /** The next restart and the single one it was said of, by `restartsOf`. */
    about?: string;
};

/** What an outcome of the Next restart card holds for: once these move on, it no longer does. */
const restartsOf = (status: ScheduleStatus) => `${status.next?.at ?? ''} ${status.oneOff?.at ?? ''}`;

export function SchedulePage() {
    const { t } = useI18n();
    const link = useLinkState();
    const { schedule: live, refused } = useSchedule();
    const { status: server } = useServerStatus();
    const now = useNow();
    // While the link is down the page keeps the last status it had, so that the settings form,
    // and what is typed in it, stays.
    const [last, setLast] = useState(live);
    if (live !== null && live !== last) {
        setLast(live);
    }
    const schedule = live ?? (refused ? null : last);

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">
                    {t.schedule.title} <span className="gloss">{t.schedule.gloss}</span>
                </h1>
                {schedule !== null && <ZoneNote zone={schedule.zone} now={now} />}
            </div>
            {schedule !== null && live === null && <Notice tone="warning">{t.schedule.outOfDate}</Notice>}
            {schedule === null ? (
                <section className="card">
                    <div className="card-body flex flex-col gap-3" aria-busy={link !== 'offline'}>
                        <span className="sr-only">
                            {link === 'live' || link === 'connecting'
                                ? t.schedule.loading
                                : t.schedule.unknown}
                        </span>
                        {link === 'live' || link === 'connecting' ? (
                            <>
                                <span className="skeleton w-1/3" />
                                <span className="skeleton w-1/2" />
                            </>
                        ) : (
                            <p className="text-ink-3">{t.schedule.unknown}</p>
                        )}
                    </div>
                </section>
            ) : (
                <>
                    <NextRestart schedule={schedule} server={server} now={now} />
                    <Upcoming schedule={schedule} server={server} now={now} />
                    <MovedSettings category="restarts" page="schedule" />
                </>
            )}
        </div>
    );
}

function ZoneNote({ zone, now }: { zone: string; now: number }) {
    const { note } = useZoned(zone);
    return (
        <span className="inline-flex items-center gap-1.5 text-ui text-ink-3">
            <Clock size={14} strokeWidth={1.5} aria-hidden="true" />
            {note(now)}
        </span>
    );
}

/** A control the account cannot use, or that does nothing now, stays visible and says why when pressed. */
function Action({
    label,
    icon,
    reason,
    pending,
    onPress,
    onBlocked,
}: {
    label: string;
    icon: LucideIcon;
    reason: string | null;
    pending?: boolean;
    onPress: () => void;
    onBlocked: (label: string, reason: string) => void;
}) {
    return (
        <Button
            icon={icon}
            aria-disabled={reason !== null || undefined}
            title={reason ?? undefined}
            pending={pending}
            className={cn(
                'max-md:flex-1',
                reason !== null && 'cursor-not-allowed opacity-45 shadow-none active:translate-y-0',
            )}
            onClick={() => (reason === null ? onPress() : onBlocked(label, reason))}
        >
            {label}
        </Button>
    );
}

function NextRestart({
    schedule,
    server,
    now,
}: {
    schedule: ScheduleStatus;
    server: ServerStatus | null;
    now: number;
}) {
    const { t, format } = useI18n();
    const me = useMe();
    const zoned = useZoned(schedule.zone);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [planning, setPlanning] = useState(false);
    const notice = useRef<HTMLDivElement>(null);
    // An action pressed from the keyboard loses it: its button is disabled while it runs, and Restore
    // or Cancel goes once done. The outcome gets it then.
    const refocus = useRef(false);
    const canPlan = allows(me, Permission.ScheduleManage);
    const canRestart = allows(me, Permission.ServerControl);
    const next = schedule.next;
    const skipped = skippedByHand(schedule);
    const standing = standingOf(schedule);
    const restarts = restartsOf(schedule);
    const [seen, setSeen] = useState(restarts);
    if (seen !== restarts) {
        setSeen(restarts);
        if (outcome !== null && outcome.about !== restarts) {
            setOutcome(null);
        }
    }

    const action = useMutation({
        mutationFn: ({
            call,
        }: {
            label: string;
            call: () => Promise<ScheduleStatus>;
            done: (status: ScheduleStatus) => string;
        }) => call(),
        onMutate: () => {
            refocus.current = document.activeElement !== document.body;
            setOutcome(null);
        },
        onSuccess: (status, { done }) =>
            setOutcome({ tone: 'success', message: done(status), about: restartsOf(status) }),
        onError: (error, { label }) =>
            setOutcome({
                tone: 'danger',
                message: t.schedule.failed(label, errorMessage(t, error)),
                about: restarts,
            }),
    });
    const blocked = (label: string, reason: string) =>
        setOutcome({ tone: 'warning', message: t.schedule.unavailable(label, reason), about: restarts });
    const pending = (label: string) => action.isPending && action.variables?.label === label;
    const planReason = canPlan ? null : t.schedule.notPermittedPlan;
    const skipReason =
        planReason ?? (skipped === undefined ? null : t.schedule.oneSkip(zoned.clock(dueAt(skipped))));
    const onceReason = onceBlocked(t, server, canRestart);

    const skip = () =>
        action.mutate({
            label: t.schedule.skip,
            call: skipNext,
            done: (status) => {
                const found = skippedByHand(status);
                return found === undefined
                    ? t.schedule.fromSchedule
                    : t.schedule.skipped(zoned.clock(dueAt(found)));
            },
        });
    const delay = (minutes: number) =>
        action.mutate({
            label: t.schedule.delay,
            call: () => delayNext(minutes),
            done: (status) => t.schedule.delayed(status.next === null ? '' : zoned.clock(status.next.at)),
        });

    // After every render: the button may go with the status that follows the answer.
    useEffect(() => {
        if (refocus.current && outcome !== null && document.activeElement === document.body) {
            refocus.current = false;
            notice.current?.focus();
        }
    });

    let summary;
    if (next === null) {
        summary = (
            <div className="flex flex-col items-center gap-3 rounded-card border border-dashed border-line-strong bg-bg-subtle px-6 py-10 text-center dot-grid">
                <span className="grid size-12 place-items-center rounded-box border border-line-strong bg-surface text-ink-2 shadow-sm">
                    <CalendarX2 size={20} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <p className="text-[16px] font-semibold text-ink">{t.schedule.emptyTitle}</p>
                {schedule.settings.enabled &&
                schedule.settings.mode === 'interval' &&
                !(server !== null && isRunning(server.state)) ? (
                    <p className="max-w-empty text-body text-ink-3">{t.schedule.countsFromStart}</p>
                ) : (
                    <>
                        <p className="max-w-empty text-body text-ink-3">{t.schedule.emptyBody}</p>
                        <Link
                            to="/settings/$category"
                            params={{ category: 'restarts' }}
                            className={buttonVariants({ tone: 'secondary' })}
                        >
                            {t.schedule.setUp}
                        </Link>
                    </>
                )}
            </div>
        );
    } else {
        const left = format.duration(secondsUntil(next.at, now));
        const stands =
            standing !== null &&
            t.schedule.planner.standings[standing.standing](zoned.moment(dueAt(standing.other), now));
        const memory = next.source === 'oneOff' ? (schedule.oneOff?.memory ?? null) : null;
        const source =
            memory !== null
                ? t.schedule.oneOffMemory(format.bytes(memory.bytes), format.bytes(memory.limitMb * MEGABYTE))
                : next.source === 'oneOff'
                  ? t.schedule.oneOff(next.by ?? '')
                  : next.delayedFrom !== null
                    ? t.schedule.delayedFrom(zoned.clock(next.delayedFrom), next.by ?? '')
                    : t.schedule.fromSchedule;
        summary = (
            <div className="flex flex-col gap-1">
                <p className="font-mono text-tile text-ink tabular-nums">{zoned.clock(next.at)}</p>
                <p className="text-body text-ink-2">{t.schedule.when(zoned.day(next.at), left)}</p>
                <p className="text-small text-ink-3">
                    {source} {next.source === 'oneOff' && stands}
                </p>
                {next.source === 'schedule' && schedule.settings.skipWhenEmpty && (
                    <p className="text-small text-ink-3">{t.schedule.skipsWhenEmpty}</p>
                )}
                {next.source === 'schedule' && schedule.oneOff !== null && (
                    <p className="text-small text-ink-3">
                        {t.schedule.plannedToo(zoned.moment(schedule.oneOff.at, now), schedule.oneOff.by)}{' '}
                        {stands}
                    </p>
                )}
                {schedule.oneOff !== null && schedule.oneOff.message !== null && (
                    <p className="text-small wrap-anywhere text-ink-2">
                        {t.schedule.reasonGiven(schedule.oneOff.message)}
                    </p>
                )}
            </div>
        );
    }

    return (
        <Card id="schedule-next" icon={CalendarClock} title={t.schedule.nextTitle}>
            <div className="flex flex-col gap-4">
                {summary}
                {server?.state === 'stopped' && (schedule.settings.enabled || schedule.oneOff !== null) && (
                    <Notice>{t.schedule.stopped}</Notice>
                )}
                {outcome && (
                    <Notice ref={notice} tabIndex={-1} tone={outcome.tone}>
                        <div className="flex items-start gap-3">
                            <p className="flex-1">{outcome.message}</p>
                            <button
                                type="button"
                                className="-m-1 grid place-items-center rounded-sm p-1 max-md:-my-3 max-md:-mr-3 max-md:size-11 max-md:p-0"
                                aria-label={t.schedule.dismiss}
                                onClick={() => setOutcome(null)}
                            >
                                <X size={14} strokeWidth={1.5} aria-hidden="true" />
                            </button>
                        </div>
                    </Notice>
                )}
                <fieldset className="flex min-w-0 flex-wrap gap-2">
                    <legend className="sr-only">{t.schedule.actions}</legend>
                    {schedule.settings.enabled && (
                        <Action
                            label={t.schedule.skip}
                            icon={SkipForward}
                            reason={skipReason}
                            pending={pending(t.schedule.skip)}
                            onPress={skip}
                            onBlocked={blocked}
                        />
                    )}
                    {next?.source === 'schedule' &&
                        (planReason === null ? (
                            <Menu
                                label={t.schedule.delay}
                                placement="below-end"
                                buttonClassName={cn(buttonVariants({ tone: 'secondary' }), 'max-md:flex-1')}
                                items={DELAYS.map((minutes) => ({
                                    label: t.schedule.delayBy(format.duration(minutes * 60)),
                                    icon: History,
                                    onSelect: () => delay(minutes),
                                }))}
                            >
                                <History size={16} strokeWidth={1.5} aria-hidden="true" />
                                {t.schedule.delay}
                            </Menu>
                        ) : (
                            <Action
                                label={t.schedule.delay}
                                icon={History}
                                reason={planReason}
                                onPress={() => {}}
                                onBlocked={blocked}
                            />
                        ))}
                    {skipped !== undefined && (
                        <Action
                            label={t.schedule.restore}
                            icon={Undo2}
                            reason={planReason}
                            pending={pending(t.schedule.restore)}
                            onPress={() =>
                                action.mutate({
                                    label: t.schedule.restore,
                                    call: restoreSkipped,
                                    done: () => t.schedule.restored(zoned.clock(dueAt(skipped))),
                                })
                            }
                            onBlocked={blocked}
                        />
                    )}
                    <Action
                        label={t.schedule.restartOnce}
                        icon={RotateCw}
                        reason={onceReason}
                        onPress={() => setPlanning(true)}
                        onBlocked={blocked}
                    />
                    {schedule.oneOff !== null && (
                        <Action
                            label={t.schedule.cancelOneOff}
                            icon={X}
                            reason={canRestart ? null : t.schedule.notPermittedOnce}
                            pending={pending(t.schedule.cancelOneOff)}
                            onPress={() =>
                                action.mutate({
                                    label: t.schedule.cancelOneOff,
                                    call: cancelOnce,
                                    done: () => t.schedule.cancelled,
                                })
                            }
                            onBlocked={blocked}
                        />
                    )}
                </fieldset>
            </div>
            {planning && (
                <OnceDialog
                    schedule={schedule}
                    onClose={() => setPlanning(false)}
                    onPlanned={(status) =>
                        status.oneOff !== null &&
                        setOutcome({
                            tone: 'success',
                            about: restartsOf(status),
                            message: t.schedule.planned(
                                t.schedule.dayTime(
                                    zoned.day(status.oneOff.at),
                                    zoned.clock(status.oneOff.at),
                                ),
                            ),
                        })
                    }
                />
            )}
        </Card>
    );
}

function Upcoming({
    schedule,
    server,
    now,
}: {
    schedule: ScheduleStatus;
    server: ServerStatus | null;
    now: number;
}) {
    const { t } = useI18n();
    const zoned = useZoned(schedule.zone);
    const offsetNow = zoned.offset(now);
    // A browser without the zone shows UTC times, which tell nothing of a clock change there.
    const known = knownZone(schedule.zone) === schedule.zone;
    const waiting =
        schedule.settings.enabled &&
        schedule.settings.mode === 'interval' &&
        !(server !== null && isRunning(server.state));
    const empty = schedule.next === null ? t.schedule.upcomingEmpty : t.schedule.upcomingNoOther;

    return (
        <Card id="schedule-upcoming" icon={History} title={t.schedule.upcomingTitle}>
            {schedule.upcoming.length === 0 ? (
                <p className="text-center text-ui text-ink-3">
                    {waiting ? t.schedule.countsFromStart : empty}
                </p>
            ) : (
                <ul className="flex flex-col divide-y divide-line">
                    {schedule.upcoming.map((occurrence) => {
                        const clock = zoned.clock(occurrence.at);
                        const offset = zoned.offset(occurrence.at);
                        const moved = known && occurrence.time !== null && occurrence.time !== clock;
                        const replacedBy =
                            schedule.oneOff?.replaces === occurrence.at ? schedule.oneOff : null;
                        return (
                            <li
                                key={occurrence.at}
                                className="flex flex-wrap items-center gap-x-4 gap-y-1.5 py-2.5 first:pt-0 last:pb-0"
                            >
                                <span className="w-28 text-ui text-ink-2">{zoned.day(occurrence.at)}</span>
                                <span
                                    className={cn(
                                        'font-mono text-ui tabular-nums',
                                        occurrence.skipped === null && replacedBy === null
                                            ? 'text-ink'
                                            : 'text-ink-3 line-through',
                                    )}
                                >
                                    {clock}
                                    {offset !== offsetNow && (
                                        <span className="ml-1.5 text-ink-3">{offset}</span>
                                    )}
                                </span>
                                <span className="flex flex-wrap gap-1.5">
                                    {replacedBy !== null && (
                                        <Chip>{t.schedule.replacedBy(zoned.moment(replacedBy.at, now))}</Chip>
                                    )}
                                    {replacedBy === null && occurrence.skipped?.kind === 'manual' && (
                                        <Chip>{t.schedule.skippedBy(occurrence.skipped.by)}</Chip>
                                    )}
                                    {occurrence.skipped?.kind === 'recentStart' && (
                                        <Chip>
                                            {t.schedule.skippedStart(
                                                zoned.clock(occurrence.skipped.startedAt),
                                            )}
                                        </Chip>
                                    )}
                                    {occurrence.delayed !== null && (
                                        <Chip>
                                            {t.schedule.delayedTo(zoned.clock(occurrence.delayed.to))}
                                        </Chip>
                                    )}
                                    {moved && <Chip>{t.schedule.moved}</Chip>}
                                </span>
                            </li>
                        );
                    })}
                </ul>
            )}
        </Card>
    );
}
