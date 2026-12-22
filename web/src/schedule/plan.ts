import type { Me } from '../api/generated/Me';
import type { Occurrence } from '../api/generated/Occurrence';
import type { OneOffRequest } from '../api/generated/OneOffRequest';
import { Permission } from '../api/generated/Permission';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { allows } from '../auth/me';
import type { Messages } from '../i18n/en';

/** Whether the account may plan a single restart, or skip and move the schedule's. */
export const mayPlan = (me: Me) =>
    allows(me, Permission.ServerControl) || allows(me, Permission.ScheduleManage);

/** Why no single restart can be planned now, or null when one can. */
export const onceBlocked = (t: Messages, server: ServerStatus | null, permitted: boolean) => {
    if (!permitted) {
        return t.schedule.notPermittedOnce;
    }
    if (server === null) {
        return t.controls.unknown;
    }
    if (server.state === 'stopped' || server.state === 'crashLoop') {
        return t.schedule.notRunning;
    }
    if (server.state === 'stopping') {
        return t.schedule.stoppingOnce;
    }
    return server.state === 'hung' ? t.schedule.hungOnce : null;
};

/** When a restart of the schedule is due: at its time, or at the one it was delayed to. */
export const dueAt = ({ at, delayed }: Occurrence) => delayed?.to ?? at;

/** The restart someone skipped, which can be brought back; one at a time. */
export const skippedByHand = ({ upcoming }: ScheduleStatus) =>
    upcoming.find((occurrence) => occurrence.skipped?.kind === 'manual');

/**
 * The schedule's restart a single one can take the place of: the next, unless it will not happen
 * anyway, or another is skipped already. The one the single restart planned now replaces counts as
 * not skipped, since planning again gives it back first.
 */
export const replaceable = ({ upcoming, oneOff }: ScheduleStatus) => {
    const kept = upcoming.filter(({ at, skipped }) => skipped !== null && at !== oneOff?.replaces);
    const next = upcoming[0];
    return next === undefined || kept.includes(next) || kept.some(({ skipped }) => skipped?.kind === 'manual')
        ? null
        : next;
};

/**
 * What a single restart asks for the schedule's next one, for an account that may change the
 * schedule: an interval counts from the single restart anyway, so there it always takes the place of
 * the next.
 */
export const replacing = (
    schedule: ScheduleStatus,
    instead: boolean,
    permitted: boolean,
): Pick<OneOffRequest, 'replaceNext'> => {
    if (!permitted || replaceable(schedule) === null) {
        return {};
    }
    return { replaceNext: instead || schedule.settings.mode === 'interval' };
};

/**
 * How the single restart planned stands with the schedule's: in place of the next, after it, which
 * drops it, before it, or before an interval that then counts from it.
 */
export type Standing = 'instead' | 'after' | 'before' | 'startsOver';

/** The standing of the single restart planned, and the restart of the schedule it is told of. */
export const standingOf = ({
    settings,
    next,
    upcoming,
    oneOff,
}: ScheduleStatus): { standing: Standing; other: Occurrence } | null => {
    if (oneOff === null) {
        return null;
    }
    const replaced = upcoming.find((occurrence) => occurrence.at === oneOff.replaces);
    if (replaced !== undefined) {
        return { standing: 'instead', other: replaced };
    }
    const other = upcoming.find((occurrence) => occurrence.skipped === null);
    if (other === undefined) {
        return null;
    }
    if (next?.source === 'schedule') {
        return { standing: 'after', other };
    }
    return { standing: settings.mode === 'interval' ? 'startsOver' : 'before', other };
};
