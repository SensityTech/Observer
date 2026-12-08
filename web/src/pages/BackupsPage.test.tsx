import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, within } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { BackupDestination } from '../api/generated/BackupDestination';
import type { BackupRun } from '../api/generated/BackupRun';
import type { BackupsView } from '../api/generated/BackupsView';
import type { DatabaseRestore } from '../api/generated/DatabaseRestore';
import type { Me } from '../api/generated/Me';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { BackupsPage } from './BackupsPage';

vi.mock('@tanstack/react-router', async (original) => ({
    ...(await original<typeof import('@tanstack/react-router')>()),
    Link: ({ className, children }: { className?: string; children: ReactNode }) => (
        <a href="/settings/features" className={className}>
            {children}
        </a>
    ),
}));

const words = en.backups;
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const OWNER: Me = {
    id: 1,
    username: 'ada',
    isOwner: true,
    permissions: '3fffff',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
/** BACKUPS_VIEW alone. */
const VIEWER: Me = {
    id: 2,
    username: 'kenji',
    isOwner: false,
    permissions: '80000',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

/** The owner of an Observer whose catalog reaches bit 40, `BACKUPS_RESTORE`. */
const RESTORER: Me = { ...OWNER, permissions: '1ffffffffff' };

const RESTORE: DatabaseRestore = {
    run: 41,
    backedUpAt: '2026-11-02T13:47:00Z',
    copy: 101,
    destination: 'This machine',
    database: 'sensity_main',
    by: 'ada',
    startedAt: '2026-11-02T15:00:00Z',
    phase: 'restoring',
    safetyRun: 42,
    fetchedBytes: 432_013_312,
    fileBytes: 432_013_312,
    restoredBytes: 1_073_741_824,
    sqlBytes: 4_294_967_296,
    finishedAt: null,
    outcome: null,
    error: null,
    errorDetail: null,
};

const destination = (id: number, name: string, change: Partial<BackupDestination>): BackupDestination => ({
    id,
    name,
    enabled: true,
    target: { kind: 'local', folder: 'D:\\Backups\\sensity' },
    retention: { keepLast: 7, keepDays: null },
    publicKey: null,
    hasSecret: false,
    version: 1,
    createdAt: '2026-11-01T10:00:00Z',
    updatedAt: '2026-11-01T10:00:00Z',
    stored: 1,
    storedBytes: 412_000,
    last: { run: 41, state: 'stored', at: '2026-11-02T13:48:00Z', error: null, errorDetail: null },
    ...change,
});

const RUN: BackupRun = {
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
    error: null,
    errorDetail: null,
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

const VIEW: BackupsView = {
    settings: {
        beforeRestarts: 'scheduled',
        times: ['03:00'],
        restartWaitSeconds: 300,
        engine: 'mariaDb',
        source: 'cfg',
        manual: null,
        clientFolder: null,
    },
    version: 3,
    hasPassword: false,
    zone: 'UTC',
    nextAt: '2026-11-03T03:00:00Z',
    nextRestartAt: '2026-11-02T18:00:00Z',
    runsLast30Days: 41,
    source: {
        kind: 'cfg',
        host: '127.0.0.1',
        port: 3306,
        socket: null,
        user: 'fivem',
        database: 'sensity_main',
        problem: null,
    },
    client: {
        path: 'C:\\Program Files\\MariaDB 11.7\\bin\\mariadb-dump.exe',
        flavour: 'mariaDb',
        version: '11.7.2-MariaDB',
        problem: null,
    },
    destinations: [
        destination(1, 'This machine', {}),
        destination(2, 'Backblaze B2', {
            target: {
                kind: 's3',
                endpoint: 'https://s3.eu-central-003.backblazeb2.com',
                region: 'eu-central-003',
                bucket: 'sensity-backups',
                prefix: 'main/',
                accessKeyId: '003a9f1c2e7b0d40000000012',
                pathStyle: true,
            },
            retention: { keepLast: null, keepDays: 30 },
            hasSecret: true,
        }),
        destination(3, 'Storage box', {
            target: {
                kind: 'sftp',
                host: 'u412.your-storagebox.de',
                port: 23,
                user: 'u412',
                folder: 'sensity',
                auth: 'key',
                hostKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKey',
            },
            publicKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIObserver observer-backups',
            retention: { keepLast: 14, keepDays: null },
            last: {
                run: 41,
                state: 'failed',
                at: '2026-11-02T13:48:01Z',
                error: 'authentication',
                errorDetail: 'the server refused the key for u412',
            },
        }),
    ],
    running: null,
    recent: [RUN],
    restores: false,
};

const answer = (status: number, body?: unknown) =>
    new Response(body === undefined ? null : JSON.stringify(body), {
        status: body === undefined && status === 200 ? 204 : status,
        headers: { 'content-type': 'application/json' },
    });

/** Observer's answers by method and route; every request made is kept, with its body. */
const serve = (replies: Record<string, unknown>) => {
    const asked: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const url = new URL(input, 'http://localhost');
            const route = `${init.method ?? 'GET'} ${url.pathname.replace(/^\/api/, '')}`;
            asked.push({ route, body: init.body === undefined ? undefined : JSON.parse(String(init.body)) });
            const reply = replies[route];
            return reply === undefined ? answer(404, { code: 'not_found' }) : answer(200, reply);
        }),
    );
    return asked;
};

const SERVED = {
    'GET /servers/default/backups': VIEW,
    'GET /servers/default/backups/runs': { runs: [RUN], nextBefore: null },
};

/** The same Observer with restores on. */
const ON = { ...SERVED, 'GET /servers/default/backups': { ...VIEW, restores: true } };

const page = async (me: Me) => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const view = render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <MeContext value={me}>
                    <BackupsPage />
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    await settle();
    await settle();
    return view;
};

describe('BackupsPage', () => {
    beforeAll(() => {
        // jsdom has the element but not its modal methods.
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should say how the last backup went, what comes next and how each destination fares', async () => {
        serve(SERVED);
        const { getByText, getAllByText, getAllByRole, findByText, container } = await page(OWNER);

        expect(container.textContent).toMatch(/Last backup .*13:47, 412 MB, copied to 2 of 3 destinations\./);
        expect(container.textContent).toMatch(/Next one before the .*18:00 restart\./);
        expect(getByText(words.when.scheduled)).toBeTruthy();
        expect(getByText(words.when.waits('5 min'))).toBeTruthy();
        expect(getByText('03:00')).toBeTruthy();
        expect(getByText('sensity_main')).toBeTruthy();
        expect(getByText('· with mariadb-dump 11.7.2-MariaDB')).toBeTruthy();
        expect(getByText('Keeps 30 days')).toBeTruthy();
        expect(getAllByText(/^OK · .*13:48$/)).toHaveLength(2);
        expect(getByText('Failed · login refused')).toBeTruthy();
        expect(getAllByRole('button', { name: words.destinations.fix })).toHaveLength(1);
        const row = (await findByText('Before restart')).closest('tr');
        expect(row).not.toBeNull();
        expect(within(row as HTMLElement).getByText('2 of 3')).toBeTruthy();
        expect(
            within(row as HTMLElement).getByRole('button', { name: /Download the backup of/ }),
        ).toBeTruthy();
        expect(getByText(words.history.meta(41))).toBeTruthy();
    });

    it('should leave out what the account may not do', async () => {
        serve(SERVED);
        const { queryByRole } = await page(VIEWER);

        expect(queryByRole('button', { name: words.backUpNow })).toBeNull();
        expect(queryByRole('button', { name: words.when.edit })).toBeNull();
        expect(queryByRole('button', { name: words.destinations.add })).toBeNull();
        expect(queryByRole('button', { name: words.destinations.fix })).toBeNull();
        expect(queryByRole('button', { name: /Download the backup of/ })).toBeNull();
    });

    it('should start a backup when asked', async () => {
        const asked = serve({ ...SERVED, 'POST /servers/default/backups/run': RUN });
        const { getByRole } = await page(OWNER);

        fireEvent.click(getByRole('button', { name: words.backUpNow }));
        await settle();

        expect(asked.map((request) => request.route)).toContain('POST /servers/default/backups/run');
    });

    it('should add an S3 destination with the region and addressing its endpoint implies', async () => {
        const asked = serve({
            ...SERVED,
            'POST /servers/default/backups/destinations': VIEW.destinations[1],
        });
        const { getByRole, getByLabelText } = await page(OWNER);

        fireEvent.click(getByRole('button', { name: words.destinations.add }));
        fireEvent.click(getByLabelText(new RegExp(words.destinations.kinds.s3)));
        const dialog = within(getByRole('dialog'));
        fireEvent.change(dialog.getByLabelText(words.dialog.name), { target: { value: 'Backblaze B2' } });
        fireEvent.change(dialog.getByLabelText(words.dialog.endpoint), {
            target: { value: 'https://s3.eu-central-003.backblazeb2.com' },
        });
        fireEvent.change(dialog.getByLabelText(words.dialog.bucket), {
            target: { value: 'sensity-backups' },
        });
        fireEvent.change(dialog.getByLabelText(words.dialog.prefix), { target: { value: 'main' } });
        fireEvent.change(dialog.getByLabelText(words.dialog.accessKey), { target: { value: '003a9f1c' } });
        fireEvent.change(dialog.getByLabelText(words.dialog.secretKey), { target: { value: 'k3y' } });
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.add }));
        await settle();

        const sent = asked.find((request) => request.route === 'POST /servers/default/backups/destinations');
        expect(sent?.body).toEqual({
            name: 'Backblaze B2',
            enabled: true,
            target: {
                kind: 's3',
                endpoint: 'https://s3.eu-central-003.backblazeb2.com',
                region: 'eu-central-003',
                bucket: 'sensity-backups',
                prefix: 'main/',
                accessKeyId: '003a9f1c',
                pathStyle: true,
            },
            retention: { keepLast: 14, keepDays: null },
            secret: 'k3y',
        });
    });

    it("should show Observer's key once an SFTP destination that logs in with it is added", async () => {
        const added = destination(4, 'Offsite', {
            target: {
                kind: 'sftp',
                host: 'backup.example.net',
                port: 22,
                user: 'fivem',
                folder: '',
                auth: 'key',
                hostKey: null,
            },
            publicKey: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAINew observer-backups',
            last: null,
        });
        serve({ ...SERVED, 'POST /servers/default/backups/destinations': added });
        const { getByRole, getByLabelText } = await page(OWNER);

        fireEvent.click(getByRole('button', { name: words.destinations.add }));
        fireEvent.click(getByLabelText(new RegExp(words.destinations.kinds.sftp)));
        const dialog = within(getByRole('dialog'));
        expect(dialog.getByRole('button', { name: words.dialog.test })).toHaveProperty('disabled', true);
        fireEvent.change(dialog.getByLabelText(words.dialog.name), { target: { value: 'Offsite' } });
        fireEvent.change(dialog.getByLabelText(words.dialog.host), {
            target: { value: 'backup.example.net' },
        });
        fireEvent.change(dialog.getByLabelText(words.dialog.user), { target: { value: 'fivem' } });
        fireEvent.click(dialog.getByRole('button', { name: words.dialog.add }));
        await settle();

        const after = within(getByRole('dialog'));
        expect(after.getByText(words.dialog.added)).toBeTruthy();
        expect(after.getByLabelText(words.dialog.publicKey)).toHaveProperty('value', added.publicKey);
        expect(after.getByRole('button', { name: words.dialog.test })).toHaveProperty('disabled', false);
    });

    it("should restore a backup only once the database's name is typed, then show it under way", async () => {
        const asked = serve({
            ...ON,
            'GET /servers/default/backups/restore': { restore: null },
            'POST /servers/default/backups/restore': { restore: RESTORE },
        });
        const { getByRole, findByRole } = await page(RESTORER);

        fireEvent.click(await findByRole('button', { name: /Restore the backup of/ }));
        const dialog = within(getByRole('alertdialog'));
        const submit = dialog.getByRole('button', { name: words.restore.submit });
        expect(dialog.getByLabelText(words.restore.from)).toHaveProperty('value', '101');
        expect(submit).toHaveProperty('disabled', true);
        fireEvent.change(dialog.getByLabelText(words.restore.confirm('sensity_main')), {
            target: { value: 'Sensity_Main' },
        });
        expect(submit).toHaveProperty('disabled', true);
        fireEvent.change(dialog.getByLabelText(words.restore.from), { target: { value: '102' } });
        fireEvent.change(dialog.getByLabelText(words.restore.confirm('sensity_main')), {
            target: { value: 'sensity_main' },
        });
        fireEvent.click(submit);
        await settle();

        const sent = asked.find((request) => request.route === 'POST /servers/default/backups/restore');
        expect(sent?.body).toEqual({ copy: 102, confirm: 'sensity_main' });
    });

    it('should show a restore under way to whoever reads the backups, with how far it got', async () => {
        serve({ ...ON, 'GET /servers/default/backups/restore': { restore: RESTORE } });
        const { container, queryByRole, findByText } = await page(VIEWER);

        await findByText(/Restoring the backup of/);
        expect(container.textContent).toMatch(
            /Restoring the backup of .*:47 into sensity_main: writing into the database\. 1 GB of 4 GB\./,
        );
        expect(queryByRole('button', { name: words.restore.cancel })).toBeNull();
        expect(queryByRole('button', { name: /Restore the backup of/ })).toBeNull();
    });

    it('should leave only the restore its stop while it backs the database up first', async () => {
        const first: DatabaseRestore = { ...RESTORE, phase: 'safetyBackup', safetyRun: null };
        serve({ ...ON, 'GET /servers/default/backups/restore': { restore: first } });
        const { findByRole, queryByRole } = await page(RESTORER);

        expect(await findByRole('button', { name: words.restore.cancel })).toBeTruthy();
        expect(queryByRole('button', { name: words.backUpNow })).toBeNull();
        expect(queryByRole('button', { name: words.cancel })).toBeNull();
    });

    it('should say a failed restore left the database partly restored, until it is dismissed', async () => {
        const failed: DatabaseRestore = {
            ...RESTORE,
            finishedAt: '2026-11-02T15:02:00Z',
            outcome: 'failed',
            error: 'restoreFailed',
            errorDetail: 'ERROR 1064 (42000) at line 3',
        };
        serve({ ...ON, 'GET /servers/default/backups/restore': { restore: failed } });
        const { getByText, getByRole, queryByText, findByText } = await page(RESTORER);

        expect(await findByText(words.restore.partial)).toBeTruthy();
        expect(getByText('ERROR 1064 (42000) at line 3')).toBeTruthy();
        fireEvent.click(getByRole('button', { name: words.restore.dismiss }));

        expect(queryByText(words.restore.partial)).toBeNull();
        localStorage.clear();
    });

    it('should tell the owner restores are off, and where to turn them on', async () => {
        const asked = serve(SERVED);
        const { findByText, queryByRole } = await page(RESTORER);

        expect(await findByText(words.history.restoreOff)).toBeTruthy();
        expect(queryByRole('button', { name: /Restore the backup of/ })).toBeNull();
        expect(asked.map((request) => request.route)).not.toContain('GET /servers/default/backups/restore');
    });
});
