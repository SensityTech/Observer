import { backupRunsQuery } from '../api/backups';
import type { BackupRun } from '../api/generated/BackupRun';
import { REFETCH_EVERY } from '../api/metrics';

/** A failure older than this, with no backup since, is left to the Backups page. */
const KEPT_MS = 7 * 86_400_000;

/** The latest runs, read again in a hidden tab as well: its notifications come from them. */
export const latestBackupsQuery = {
    ...backupRunsQuery(5),
    refetchInterval: REFETCH_EVERY,
    refetchIntervalInBackground: true,
};

/** The last backup that ended, when a destination went without its copy; null once one reaches them all. */
export const backupTrouble = (runs: readonly BackupRun[], now: number): BackupRun | null => {
    const last = runs.find((run) => run.outcome !== null && run.outcome !== 'cancelled');
    return last === undefined ||
        last.outcome === 'succeeded' ||
        now - Date.parse(last.finishedAt ?? last.startedAt) > KEPT_MS
        ? null
        : last;
};
