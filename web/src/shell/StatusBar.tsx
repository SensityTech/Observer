import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { useLinkState } from '../live/context';
import type { LinkState } from '../live/realtime';
import { cn } from '../lib/cn';
import { PHONE, useMedia } from '../lib/useMedia';
import { secondsSince, secondsUntil, useNow } from '../lib/useNow';
import { useArtifacts } from '../artifacts/context';
import { useSchedule } from '../schedule/context';
import { mayPlan } from '../schedule/plan';
import { useZoned } from '../schedule/useZoned';
import { PlannerButton } from '../schedule/Planner';
import { startTotal } from '../overview/StartCard';
import { useServerStatus } from '../server/context';
import { STATE_INK, STATE_LED, isRunning, waitedFor } from '../server/state';

export const LINK_LED = {
    connecting: 'led-pending',
    live: 'led-live',
    offline: 'led-down',
    refused: 'led-down',
} satisfies Record<LinkState, string>;

/**
 * FXServer's state and for how long, its build and its next restart, updated in place, with the
 * edition when it is FiveM Enhanced; on a phone, the state alone, the rest being in the actions'
 * menu. The live link shows only while it is not live: the figures above every page then stop moving.
 */
export function StatusBar() {
    const { t, format } = useI18n();
    const link = useLinkState();
    const { status } = useServerStatus();
    const phone = useMedia(PHONE);
    const now = useNow();
    const unknown = <span className="font-normal text-ink-3">{t.status.unknown}</span>;

    let lasted = null;
    if (status !== null && status.state === 'starting') {
        const started = status.start;
        lasted = [
            t.status.forTime(format.elapsed(Math.max(0, now - Date.parse(status.since)) / 1000)),
            ...(started === null ? [] : [t.status.resources(started.started, startTotal(started))]),
        ].join(' · ');
    } else if (status !== null && isRunning(status.state) && status.startedAt !== null) {
        lasted = t.status.upFor(format.duration(secondsSince(status.startedAt, now)));
    } else if (status !== null && !isRunning(status.state)) {
        const waiting = waitedFor(t, status);
        lasted = [
            t.status.forTime(format.duration(secondsSince(status.since, now))),
            ...(waiting === null ? [] : [waiting]),
        ].join(' · ');
    }

    return (
        <dl className="status">
            <div className="status-cell">
                <dt className="sr-only">{t.status.state}</dt>
                <dd>
                    {status === null ? (
                        <>
                            <span className="led led-off" aria-hidden="true" />
                            {unknown}
                        </>
                    ) : (
                        <>
                            <span className={cn('led', STATE_LED[status.state])} aria-hidden="true" />
                            <span className={cn('font-semibold', STATE_INK[status.state])}>
                                {t.server_state.states[status.state]}
                            </span>
                            {lasted !== null && (
                                <span className="status-lasted font-normal text-ink-3"> · {lasted}</span>
                            )}
                        </>
                    )}
                </dd>
            </div>
            {!phone && <StatusDetails planner />}
            {link !== 'live' && (
                <div className="status-cell">
                    <dt>{t.status.linkLabel}</dt>
                    <dd>
                        <span className={cn('led', LINK_LED[link])} aria-hidden="true" />
                        {t.status.link[link]}
                    </dd>
                </div>
            )}
        </dl>
    );
}

/**
 * The edition, the build and the next restart: beside the state, or in the phone's actions menu.
 * With `planner`, the next restart opens what plans and moves it, for the accounts that may.
 */
export function StatusDetails({ planner = false }: { planner?: boolean }) {
    const { t } = useI18n();
    const me = useMe();
    const { status } = useServerStatus();
    const { schedule, last, refused } = useSchedule();
    const { status: builds } = useArtifacts();
    const now = useNow();
    const complement =
        builds === null
            ? null
            : builds.running !== null &&
                builds.probation !== null &&
                builds.probation.build === builds.running
              ? t.status.probation
              : builds.selected !== null && builds.selected !== builds.running
                ? t.status.nextBuild(String(builds.selected))
                : null;
    const unknown = <span className="font-normal text-ink-3">{t.status.unknown}</span>;

    return (
        <>
            {builds?.program === 'cfxServer' && (
                <div className="status-cell">
                    <dt>{t.status.edition}</dt>
                    <dd>
                        <span className="font-medium text-ink-2">{t.status.enhanced}</span>
                    </dd>
                </div>
            )}
            <div className="status-cell">
                <dt>{t.status.build}</dt>
                <dd>
                    {status === null ? (
                        unknown
                    ) : status.build === null ? (
                        <span className="font-normal text-ink-3">{t.status.none}</span>
                    ) : (
                        <span className="font-mono text-[12.5px]">{String(status.build)}</span>
                    )}
                    {complement !== null && <span className="font-normal text-ink-3"> · {complement}</span>}
                </dd>
            </div>
            {!refused && (
                <NextRestartCell
                    schedule={schedule}
                    status={status}
                    now={now}
                    planner={planner && mayPlan(me) ? last : null}
                />
            )}
        </>
    );
}

/**
 * When FXServer restarts next, after a failure or on schedule, in the schedule's zone: the time
 * alone today there, with its day otherwise.
 */
function NextRestartCell({
    schedule,
    status,
    now,
    planner,
}: {
    schedule: ScheduleStatus | null;
    status: ServerStatus | null;
    now: number;
    /** What the planner opens on, for an account that has it. */
    planner: ScheduleStatus | null;
}) {
    const { t, format } = useI18n();
    const { moment } = useZoned(schedule?.zone ?? 'UTC');
    const running = status !== null && isRunning(status.state);
    const next = status?.restartAt ?? (running ? schedule?.next?.at : null) ?? null;
    let value;
    if (schedule === null) {
        value = <span className="font-normal text-ink-3">{t.status.unknown}</span>;
    } else if (next === null) {
        value = <span className="font-normal text-ink-3">{t.status.none}</span>;
    } else {
        const left = format.duration(secondsUntil(next, now));
        value = (
            <>
                <span className="font-mono text-[12.5px]">{moment(next, now)}</span>
                <span className="font-normal text-ink-3"> · {t.status.inTime(left)}</span>
            </>
        );
    }
    return (
        <div className="status-cell status-next">
            <dt>{t.status.nextRestart}</dt>
            <dd className="tabular-nums">
                {planner === null ? value : <PlannerButton schedule={planner}>{value}</PlannerButton>}
            </dd>
        </div>
    );
}
