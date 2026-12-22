import type { Alert } from '../api/generated/Alert';
import type { RunMarker } from '../api/generated/RunMarker';
import type { ServerStatus } from '../api/generated/ServerStatus';

/** How long after a run's end its record may come. */
const RECORDED_MS = 60_000;
/** Clocks read a moment apart. */
const MOMENT_MS = 2_000;
/** Observer waits 5 minutes at most before it starts FXServer again. */
const RESTARTED_MS = 6 * 60_000;

/** The crash or the hang an alert tells, by its number on the Diagnostics page; null for the others. */
export const crashOf = ({ key }: Alert) => {
    const id = /^crash:(\d+)$/.exec(key)?.[1];
    return id === undefined ? null : Number(id);
};

/**
 * The crash or the hang FXServer is down for, or starts again after. Null once it runs, and for a
 * failure that leaves no record, as a port already in use.
 */
export const crashNow = (alerts: readonly Alert[], status: ServerStatus | null): Alert | null => {
    const down = status?.state === 'crashed' || status?.state === 'crashLoop';
    if (status === null || (!down && !(status.state === 'starting' && status.cause?.kind === 'recovery'))) {
        return null;
    }
    const since = Date.parse(status.since);
    const from = since - (down ? MOMENT_MS : RESTARTED_MS);
    return (
        alerts.find((alert) => {
            const at = Date.parse(alert.at);
            return crashOf(alert) !== null && at >= from && at <= since + RECORDED_MS;
        }) ?? null
    );
};

/** The crash a marker of the day's runs stands for, among the alerts, newest first; null when none is listed. */
export const crashAt = (
    alerts: readonly Alert[],
    markers: readonly RunMarker[],
    marker: RunMarker,
): number | null => {
    if (marker.kind !== 'crash') {
        return null;
    }
    const later = markers
        .filter(({ kind, at }) => kind === 'crash' && at > marker.at)
        .map(({ at }) => at * 1000);
    const from = marker.at * 1000 - MOMENT_MS;
    const before = Math.min(marker.at * 1000 + RECORDED_MS, ...later);
    const found = alerts.findLast((alert) => {
        const at = Date.parse(alert.at);
        return crashOf(alert) !== null && at >= from && at < before;
    });
    return found === undefined ? null : crashOf(found);
};
