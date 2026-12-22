import type { BackupRun } from '../api/generated/BackupRun';
import type { BackupRunsPage } from '../api/generated/BackupRunsPage';

/** A backup two of its three destinations hold. */
export const RUN: BackupRun = {
    id: 41,
    trigger: 'restart',
    actor: null,
    startedAt: '2026-11-02T13:47:00Z',
    finishedAt: '2026-11-02T13:47:38Z',
    outcome: 'partial',
    engine: 'mariaDb',
    database: 'sensity_main',
    host: '127.0.0.1:3306',
    client: 'mariadb-dump 11.7.2-MariaDB',
    fileName: 'sensity_main-20261102T134700Z-41.sql.gz',
    sqlBytes: 4_000_000_000,
    fileBytes: 432_013_312,
    fileSha256: 'a'.repeat(64),
    serverStarted: false,
    looseTables: [],
    looseTableCount: 0,
    error: 'authentication',
    errorDetail: 'the server refused the key for u412',
    copies: [
        {
            id: 101,
            destinationId: 1,
            destination: 'This machine',
            kind: 'local',
            state: 'stored',
            location: 'D:\\Backups\\sensity\\sensity_main-20261102T134700Z-41.sql.gz',
            bytes: 432_013_312,
            startedAt: '2026-11-02T13:47:39Z',
            storedAt: '2026-11-02T13:47:45Z',
            deletedAt: null,
            deleteReason: null,
            error: null,
            errorDetail: null,
        },
        {
            id: 102,
            destinationId: 2,
            destination: 'Backblaze B2',
            kind: 's3',
            state: 'stored',
            location: 'main/sensity_main-20261102T134700Z-41.sql.gz',
            bytes: 432_013_312,
            startedAt: '2026-11-02T13:47:46Z',
            storedAt: '2026-11-02T13:48:00Z',
            deletedAt: null,
            deleteReason: null,
            error: null,
            errorDetail: null,
        },
        {
            id: 103,
            destinationId: 3,
            destination: 'Storage box',
            kind: 'sftp',
            state: 'failed',
            location: 'sensity/sensity_main-20261102T134700Z-41.sql.gz',
            bytes: null,
            startedAt: '2026-11-02T13:48:01Z',
            storedAt: null,
            deletedAt: null,
            deleteReason: null,
            error: 'authentication',
            errorDetail: 'the server refused the key for u412',
        },
    ],
};

/** Every destination holds its copy. */
export const STORED: BackupRun = {
    ...RUN,
    id: 40,
    startedAt: '2026-11-02T12:47:00Z',
    finishedAt: '2026-11-02T12:47:38Z',
    outcome: 'succeeded',
    error: null,
    errorDetail: null,
    copies: RUN.copies.slice(0, 2),
};

/** The dump itself failed: no destination was tried. */
export const FAILED: BackupRun = {
    ...RUN,
    id: 42,
    startedAt: '2026-11-02T14:47:00Z',
    finishedAt: '2026-11-02T14:47:02Z',
    outcome: 'failed',
    fileName: null,
    sqlBytes: null,
    fileBytes: null,
    fileSha256: null,
    error: 'dumpFailed',
    errorDetail: 'mariadb-dump exited with code 2',
    copies: [],
};

export const runsPage = (runs: BackupRun[], stateCopy: Partial<BackupRunsPage['stateCopy']> = {}) =>
    ({
        runs,
        nextBefore: null,
        stateCopy: { at: '2026-11-02T04:00:00Z', late: false, ...stateCopy },
    }) satisfies BackupRunsPage;
