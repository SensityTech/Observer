import { describe, expect, it } from 'vitest';

import { en } from '../i18n/english';
import { fr } from '../i18n/fr';
import { completed } from '../i18n/translation';
import { formatBytes, formatNumber, formatTimestamp } from '../i18n/format';
import { auditDetails } from './details';

const format = {
    number: (value: number) => formatNumber('en', value),
    bytes: (bytes: number) => formatBytes('en', bytes),
    timestamp: (rfc3339: string) => formatTimestamp(new Date(rfc3339)),
};

describe('auditDetails', () => {
    it('should name permissions rather than show their mask', () => {
        expect(auditDetails(en, format, { userId: 2, added: '2', removed: '0', permissions: '103' })).toBe(
            'Account id: 2 · Added: View the console · Removed: none · ' +
                'Permissions: View the dashboard, View the console, View the audit log',
        );
    });

    it('should word a player view, a crash note and a language change rather than show their keys', () => {
        expect(auditDetails(en, format, { seconds: 95, reason: 'closed' })).toBe(
            'Watched for: 95 s · Reason: closed by the staff',
        );
        expect(auditDetails(en, format, { reason: 'no_answer' })).toBe(
            "Reason: the player's game did not answer",
        );
        expect(auditDetails(en, format, { title: 'Pool full', version: 2 })).toBe(
            'Title: Pool full · Version: 2',
        );
        expect(auditDetails(en, format, { language: 'fr' })).toBe('Language: Français');
    });

    it('should word how long the password entered again lasts, before and after', () => {
        const change = { window: { before: 'tenMinutes', after: 'signIn' } };
        expect(auditDetails(en, format, change, 'reauth_window_changed')).toBe(
            'Ask for the password again: After 10 minutes → Only at sign-in',
        );
        expect(auditDetails(completed(en, fr), format, change, 'reauth_window_changed')).toBe(
            'Redemander le mot de passe\u00a0: Après 10 minutes → Seulement à la connexion',
        );
    });

    it('should name the servers a role or an account holds on, every server when it names none', () => {
        const named = { ...format, server: (id: string) => ({ default: 'Main', test: 'Test' })[id] ?? id };
        expect(auditDetails(en, named, { roleId: 4, servers: ['test', 'gone'], previousServers: null })).toBe(
            'Role id: 4 · Servers: Test, gone · Servers before: every server',
        );
        expect(auditDetails(en, format, { servers: ['test'] })).toBe('Servers: test');
        expect(auditDetails(en, named, { ids: ['test', 'default'] })).toBe('Order: Test, Main');
    });

    it("should word a backup destination's retention and a clothing project's import rather than show their keys", () => {
        expect(
            auditDetails(en, format, { destination: 'Disk', retention: { keepLast: 14, keepDays: null } }),
        ).toBe('Destination: Disk · Retention: (Copies kept: 14, Kept for: not set)');
        expect(auditDetails(en, format, { project: 'a1', garments: 3, category: '[clothes]' })).toBe(
            'Project: a1 · Garments: 3 · Category: [clothes]',
        );
    });

    it('should word the details older actions wrote by their keys', () => {
        expect(auditDetails(en, format, { method: 'discord', sessionId: 12 })).toBe(
            'Signed in with: Discord · Session id: 12',
        );
        expect(auditDetails(en, format, { enabled: true, lock: 'host' })).toBe(
            'On: yes · Locked by: the host',
        );
        expect(auditDetails(en, format, { holders: [3, 1042], signedOut: ['ada', 'kenji'] })).toBe(
            'Holders: 3, 1042 · Accounts signed out: ada, kenji',
        );
        expect(
            auditDetails(en, format, {
                rules: [{ effect: 'allow' }, { effect: 'deny' }],
                reach: 'assets',
                groupsAdded: ['Maps', 'Cars'],
            }),
        ).toBe('Rules: 2 rules · Reach: write assets · Groups added: Maps, Cars');
        expect(auditDetails(en, format, { run: 1234, trigger: 'cli', count: 3, port: 30120 })).toBe(
            'Run: 1234 · Started by: The command line · Count: 3 · Port: 30120',
        );
        expect(
            auditDetails(en, format, { program: 'cfxServer', kind: 'copy', budgetGib: 20, gender: 'female' }),
        ).toBe(
            'Program: cfx-server · Kind: copied from an installed build · Archive size limit: 20 GiB · Ped: Female',
        );
        expect(auditDetails(en, format, { name: 'Test server' }, 'server_added')).toBe('Name: Test server');
        expect(auditDetails(en, format, { name: 'Nightly', retention: { keepLast: 7, keepDays: 30 } })).toBe(
            'Name: Nightly · Retention: (Copies kept: 7, Kept for: 30 days)',
        );
        expect(auditDetails(en, format, { pid: 4120, name: 'FXServer.exe' }, 'tree_process_started')).toBe(
            'Pid: 4120 · Program: FXServer.exe',
        );
    });

    it('should set a French label apart from its value with a no-break space before the colon', () => {
        expect(auditDetails(completed(en, fr), format, { project: 'a1', garments: 3 })).toBe(
            'Projet : a1 · Vêtements : 3',
        );
    });

    it('should give the size of a build as the panel shows sizes', () => {
        expect(auditDetails(en, format, { build: 38004, bytes: 196_642_542 })).toBe(
            'Build: 38004 · Size: 188 MB',
        );
    });

    it('should write builds as they are numbered and word what happened to them', () => {
        expect(auditDetails(en, format, { from: 37900, to: 35245, reason: 'crashed' })).toBe(
            'From build: 37900 · To build: 35245 · Reason: crashed',
        );
        expect(auditDetails(en, format, { build: 37900, from: 35245, apply: 'nextStart' })).toBe(
            'Build: 37900 · From build: 35245 · Applied: At the next start',
        );
        expect(
            auditDetails(en, format, {
                build: 37872,
                kind: 'install',
                step: 'validate',
                reason: 'signature',
            }),
        ).toBe('Build: 37872 · Kind: Install · Step: Validating · Reason: not signed by Rockstar Games');
        expect(
            auditDetails(en, format, { branches: { before: [], after: ['feature/a', 'feature/b'] } }),
        ).toBe('Test branches: not set → feature/a, feature/b');
    });

    it("should say what an edit changed on a ban, a permanent ban's end as never", () => {
        const before = '2026-11-12T20:04:00.000Z';
        expect(
            auditDetails(en, format, {
                reason: { before: 'Aimbot', after: 'Aimbot, two clips' },
                endsAt: { before, after: null },
            }),
        ).toBe(`Reason: Aimbot → Aimbot, two clips · Ends: ${formatTimestamp(new Date(before))} → never`);
    });

    it('should say where a ban holds, every server when it names none', () => {
        expect(auditDetails(en, format, { minutes: null, holdsOn: null })).toBe(
            'Length: Permanent · Holds on: every server',
        );
        expect(auditDetails(en, format, { holdsOn: 'test' })).toBe('Holds on: test');
    });

    it('should list the ban templates before and after, each with its length', () => {
        expect(
            auditDetails(en, format, {
                refusalLanguage: { before: 'en', after: 'fr' },
                refusalMessage: { before: 'Banned.', after: 'Banned: {reason}' },
                tokenMatches: { before: 1, after: 2 },
                templates: {
                    before: [],
                    after: [
                        { reason: 'Cheating', minutes: null },
                        { reason: 'Insults', minutes: 4320 },
                    ],
                },
            }),
        ).toBe(
            'Language of the refusal: English → Français · Refusal message: Banned. → Banned: {reason} · Hardware tokens to match: 1 → 2 · Ban templates: none → Cheating (Permanent), Insults (3 days)',
        );
    });

    it('should say where garments came from, never as a time', () => {
        expect(auditDetails(en, format, { from: 'upload', garments: 32 }, 'clothing_imported')).toBe(
            'Taken from: files sent from the panel · Garments: 32',
        );
        expect(auditDetails(en, format, { from: 'drop' })).toBe('Taken from: the drop folder');
    });

    it('should show times in local time and counts as numbers', () => {
        const first = '2026-10-28T08:01:27.884Z';
        expect(auditDetails(en, format, { network: '203.0.113.7', failures: 1200, firstAt: first })).toBe(
            `Network: 203.0.113.7 · Failures: 1,200 · First: ${formatTimestamp(new Date(first))}`,
        );
    });

    it('should word what the schedule did and why', () => {
        const at = '2026-10-29T03:00:00.000Z';
        expect(
            auditDetails(en, format, {
                at,
                source: 'oneOff',
                reason: 'serverBusy',
                state: 'stopping',
                lateBySeconds: 420,
            }),
        ).toBe(
            `At: ${formatTimestamp(new Date(at))} · From: a single restart · ` +
                'Reason: FXServer was busy · State: Stopping · Late by: 420 s',
        );
        expect(
            auditDetails(en, format, {
                times: { before: [], after: ['04:00', '16:00'] },
                mode: { before: 'fixedTimes', after: 'interval' },
                scheduled: { source: 'schedule', plannedBy: 'ada' },
            }),
        ).toBe(
            'Times: not set → 04:00, 16:00 · Mode: Fixed times → Interval · ' +
                'On schedule: (From: the schedule, Planned by: ada)',
        );
    });

    it('should give the time of the restart a single one took the place of, and of the one brought back', () => {
        const at = '2026-10-29T03:00:00.000Z';
        const time = formatTimestamp(new Date(at));
        expect(auditDetails(en, format, { replaces: at })).toBe(`In place of: ${time}`);
        expect(auditDetails(en, format, { restored: at })).toBe(`Brought back: ${time}`);
        expect(auditDetails(en, format, { at, message: 'Garage update' })).toContain('Garage update');
    });

    it('should word the schedule settings in minutes, a zone left unset as the host one, and what a change dropped', () => {
        expect(
            auditDetails(en, format, {
                intervalMinutes: { before: 360, after: 420 },
                skipAfterStart: { before: 120, after: 60 },
                warnings: { before: [30, 15], after: [15, 5, 1] },
                timeZone: { before: null, after: 'America/New_York' },
                dropped: [{ kind: 'skip', by: 'ada' }],
            }),
        ).toBe(
            'Interval: 360 min → 420 min · Skip after a start: 120 min → 60 min · ' +
                'Warnings: 30 min, 15 min → 15 min, 5 min, 1 min · ' +
                "Time zone: the host's zone → America/New_York · Dropped: (Kind: a skip, By: ada)",
        );
    });

    it('should word refused attempts from the catalog', () => {
        expect(
            auditDetails(en, format, {
                attempted: 'user_deleted',
                refusal: 'hierarchy',
                permission: 'usersManage',
                repeated: 3,
            }),
        ).toBe(
            'Attempted: User deleted · Reason: An account holding more than they do · ' +
                'Permission: Manage users · Repeated: 3',
        );
    });

    it('should show a changed setting as its value before and after', () => {
        expect(
            auditDetails(en, format, {
                onesync: { before: 'on', after: 'legacy' },
                autoStart: { before: null, after: true },
            }),
        ).toBe('OneSync: on → legacy · Start with Observer: not set → yes');
        expect(auditDetails(en, format, { ownerOnly: true })).toBe('Owner only: yes');
        expect(
            auditDetails(en, format, {
                hangDetection: { before: true, after: false },
                hangTimeoutSeconds: { before: 360, after: 900 },
            }),
        ).toBe('Hang detection: yes → no · Restart a hung server after: 6 min → 15 min');
        expect(auditDetails(en, format, { stopHoldSeconds: { before: 60, after: 120 } })).toBe(
            'Wait for resources at a stop: 60 s → 120 s',
        );
        expect(auditDetails(en, format, { edition: { before: 'fivemLegacy', after: 'fivemEnhanced' } })).toBe(
            'Edition: FiveM Legacy → FiveM Enhanced',
        );
    });

    it('should name the resources a stop went on without, why, and after how long', () => {
        expect(
            auditDetails(
                en,
                format,
                { resources: ['esx_vehicleshop', 'qb-inventory'], reason: 'limit', waitedSeconds: 60 },
                'server_stop_hold_expired',
            ),
        ).toBe('Resources: esx_vehicleshop, qb-inventory · Reason: their limit passed · Waited: 60 s');
        expect(
            auditDetails(en, format, {
                resources: ['qb-inventory'],
                reason: 'consoleClosed',
                waitedSeconds: 0,
            }),
        ).toBe("Resources: qb-inventory · Reason: Windows was closing Observer's console · Waited: 0 s");
        expect(auditDetails(en, format, { resources: ['qb-inventory'] }, 'server_stop_hold_skipped')).toBe(
            'Resources: qb-inventory',
        );
    });

    it('should name the step a failed launch stopped at', () => {
        expect(auditDetails(en, format, { reason: 'missingData' })).toBe('Reason: No server data folder');
        expect(auditDetails(en, format, { failures: 5 })).toBe('Failures: 5');
    });

    it('should say a hidden launch setting changed, and name the arguments set or removed', () => {
        expect(
            auditDetails(en, format, {
                buildPath: true,
                cfgFile: true,
                extraArguments: { set: ['sv_hostname', 'sv_enforceGameBuild'], removed: ['sv_projectName'] },
            }),
        ).toBe(
            'Build folder: changed · Config file: changed · ' +
                'Extra arguments: set sv_hostname, sv_enforceGameBuild; removed sv_projectName',
        );
        expect(auditDetails(en, format, { extraArguments: { set: [], removed: ['sv_hostname'] } })).toBe(
            'Extra arguments: removed sv_hostname',
        );
        expect(auditDetails(en, format, { extraArguments: { set: [], removed: [] } })).toBe(
            'Extra arguments: reordered',
        );
    });

    it('should say where a stop of Observer came from', () => {
        expect(auditDetails(en, format, { from: 'window' })).toBe('From: the host window');
        expect(auditDetails(en, format, { from: 'signal' })).toBe('From: a signal');
    });

    it('should name the resources an order stopped along, and whether a restart started them again', () => {
        expect(auditDetails(en, format, { command: 'start taxi' })).toBe('Command: start taxi');
        expect(
            auditDetails(en, format, {
                command: 'restart ox_lib',
                dependants: ['ox_target', 'ox_inventory'],
                startedAgain: true,
            }),
        ).toBe('Command: restart ox_lib · Stopped with it: ox_target, ox_inventory · Started again: yes');
    });

    it('should show what it does not know as the log stores it', () => {
        expect(auditDetails(en, format, { whatever: 'manual', refusal: 'unheard_of', extra: { a: 1 } })).toBe(
            'whatever: manual · Reason: unheard_of · extra: {"a":1}',
        );
        expect(auditDetails(en, format, { reason: 'gremlins' })).toBe('Reason: gremlins');
    });

    it('should word what the diagnostics audit', () => {
        expect(
            auditDetails(en, format, {
                kind: 'shell',
                name: 'powershell.exe',
                commandLine: 'powershell -NoProfile -Command exit',
                pid: 4120,
                parent: { pid: 3312, name: 'FXServer.exe' },
                generation: 4,
                repeated: 3,
            }),
        ).toBe(
            'Kind: Security alert · Program: powershell.exe · Command line: powershell -NoProfile -Command exit · ' +
                'Pid: 4120 · Parent: FXServer.exe 3312 · Run: #4 · Repeated: 3',
        );
        expect(auditDetails(en, format, { generation: 4, unrecorded: 1_234 })).toBe(
            'Run: #4 · Command lines not kept: 1,234',
        );
        expect(
            auditDetails(en, format, { file: 'hang-4.dmp', bytes: 48_666, tookMs: 120, kind: 'dump' }),
        ).toBe('File: hang-4.dmp · Size: 47.5 KB · Took: 120 ms · Kind: a stack dump');
        expect(auditDetails(en, format, { reason: 'lowDisk', tookMs: 3 })).toBe(
            'Reason: less than 1 GB free · Took: 3 ms',
        );
        expect(auditDetails(en, format, { crash: 1, file: '5aed9068.dmp', bytes: 2_867 })).toBe(
            'Crash: 1 · File: 5aed9068.dmp · Size: 2.8 KB',
        );
        expect(auditDetails(en, format, { crash: 2, names: ['a.dmp', 'a-full.dmp'], bytes: 500 })).toBe(
            'Crash: 2 · Files: a.dmp, a-full.dmp · Size: 500 bytes',
        );
    });

    it('should word the players retentions as they were and became, and an import by its counts', () => {
        const kept = { linkDays: 365, addressDays: 90, dayDays: 400, profileDays: 730 };
        expect(
            auditDetails(en, format, { from: kept, to: { ...kept, linkDays: 1, profileDays: null } }),
        ).toBe(
            'Before: (Identifiers and names: 365 days, Address fingerprints: 90 days, Play time per day: 400 days, Profiles: 730 days) · ' +
                'After: (Identifiers and names: 1 day, Address fingerprints: 90 days, Play time per day: 400 days, Profiles: kept for good)',
        );
        expect(
            auditDetails(en, format, {
                bytes: 3_145_728,
                read: 1_204,
                written: 1_200,
                imported: 1_150,
                updated: 50,
                forgotten: 3,
                invalid: 1,
            }),
        ).toBe(
            'Size: 3 MB · Read: 1,204 · Written: 1,200 · New: 1,150 · Updated: 50 · Skipped as forgotten: 3 · Invalid: 1',
        );
    });

    it('should word what a deletion of entities took and left, and how often they are listed', () => {
        expect(
            auditDetails(en, format, {
                asked: 15,
                deleted: 12,
                outcomes: { occupied: 2, gone: 1 },
                entities: [
                    { model: '0xB779A091', kind: 'vehicle', resource: 'qb-garages', count: 8 },
                    { model: '0x705E61F2', kind: 'ped', resource: null, count: 1 },
                ],
                more: 3,
            }),
        ).toBe(
            'Asked for: 15 · Deleted: 12 · Not deleted: 2 had a player inside, 1 was already gone · ' +
                'Entities: 8 × 0xB779A091 vehicle (qb-garages), 1 × 0x705E61F2 ped · In smaller groups: 3',
        );
        expect(auditDetails(en, format, { from: { everySeconds: 15 }, to: { everySeconds: 30 } })).toBe(
            'Before: (Every: 15 s) · After: (Every: 30 s)',
        );
    });

    it('should name the two snapshots a read of changed contents compared, either one a check of the disk, and how it showed them', () => {
        expect(
            auditDetails(
                en,
                format,
                { from: 41, to: 42, resource: 'resources/[qb]/qb-core', view: 'diff' },
                'change_contents_viewed',
            ),
        ).toBe('From snapshot: 41 · To snapshot: 42 · Resource: resources/[qb]/qb-core · Read: the diff');
        expect(auditDetails(en, format, { versions: 3, bytes: 12_288 })).toBe(
            'Versions cleared: 3 · Size: 12 KB',
        );
    });

    it('should word the change tracking settings saved whole as the ones that changed, in the units the owner typed', () => {
        const before = {
            enabled: true,
            extensions: ['lua', 'js'],
            excluded: [],
            hidden: [],
            maxText: 1_048_576,
            budget: 2_000_000_000,
            retentionDays: 180,
            hashRate: 64_000_000,
            verifyDays: 7,
            startEvent: true,
        };
        const after = {
            ...before,
            hidden: ['*.secret'],
            maxText: 2_621_440,
            budget: 4_000_000_000,
            verifyDays: 1,
            hashRate: 32_000_000,
        };

        expect(auditDetails(en, format, { before, after }, 'change_settings_changed')).toBe(
            'Contents never kept: not set → *.secret · Largest text kept: 1 MB → 2.5 MB · ' +
                'Contents kept at most: 2 GB → 4 GB · Hashing rate: 64 MB/s → 32 MB/s · ' +
                'Full verification every: 7 days → 1 day',
        );
    });

    it('should read a kick and a message with the server ID as it is written and the licence named', () => {
        const license = 'license:00000000000000000000000000000000000000aa';

        expect(auditDetails(en, format, { serverId: 1204, license, reason: 'RDM' }, 'player_kicked')).toBe(
            `Server ID: 1204 · Licence: ${license} · Reason: RDM`,
        );
        expect(auditDetails(en, format, { reason: 'Maintenance', players: 1204 }, 'everyone_kicked')).toBe(
            'Reason: Maintenance · Players connected: 1,204',
        );
        expect(
            auditDetails(en, format, { serverId: 3, license: null, message: 'Hello' }, 'direct_message_sent'),
        ).toBe('Server ID: 3 · Licence: not set · Message: Hello');
    });

    it('should word what a ban holds, its length, and when a switch applies, never by the keys they are kept under', () => {
        const license = 'license:00000000000000000000000000000000000000aa';

        expect(
            auditDetails(
                en,
                format,
                { player: 7, license, minutes: 1440, identifiers: 2, tokens: 9, dropped: 1 },
                'player_banned',
            ),
        ).toBe(
            `Profile: 7 · Licence: ${license} · Length: 1 day · Identifiers: 2 · Hardware tokens: 9 · Dropped: 1`,
        );
        expect(auditDetails(en, format, { minutes: null }, 'player_banned')).toBe('Length: Permanent');
        expect(
            auditDetails(en, format, { enabled: true, applies: 'nextServerStart' }, 'feature_changed'),
        ).toBe('On: yes · Applies: At the next start of FXServer');
        expect(auditDetails(en, format, { applies: 'scheduledRestart' }, 'observer_update_started')).toBe(
            'Applies: At the next scheduled restart',
        );
    });

    it("should word why a node did not run the hub's version, what blocked it included", () => {
        const refusal = { updateRefusal: 'blocked', block: 'developmentBuild' };

        expect(auditDetails(en, format, refusal, 'node_update_refused')).toBe(
            'Not run because: updates are blocked on the node · Blocked by: a build from source',
        );
        expect(auditDetails(completed(en, fr), format, refusal, 'node_update_refused')).toBe(
            'Pas fait parce que : les mises à jour sont bloquées sur le nœud · Bloqué par : un build compilé depuis les sources',
        );
    });

    it('should leave a file group changed as the log stores it, not as changed settings', () => {
        const before = { name: 'scripts', rules: [], reach: 'read' };
        const after = { name: 'assets', rules: [], reach: 'assets' };

        expect(auditDetails(en, format, { before, after }, 'file_group_changed')).toBe(
            `Before: ${JSON.stringify(before)} · After: ${JSON.stringify(after)}`,
        );
    });
});
