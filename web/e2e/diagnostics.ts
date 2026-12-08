// What Observer reads of FXServer to find a fault: the Debug pages off, then on from a start of the
// fake, whose hook reports what its busy `garage` resource counts; a capture of its profiler; the
// times of its starts; and the findings of its console.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';
import { fromRail, inTurn, passwordIfAsked, restart, typeIn } from './panel';

const debug = en.debug;

/** Opens a Debug page from the rail, unfolding its group first when it is folded. */
const openDebug = async (page: Page, name: string) => {
    const nav = page.getByRole('navigation', { name: en.nav.sections });
    const fold = nav.getByRole('button', { name: en.nav.groupDebug });
    if ((await fold.getAttribute('aria-expanded')) === 'false') {
        await fold.click();
    }
    await nav.getByRole('link', { name, exact: true }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
};

export const diagnosticsFlows = (page: () => Page, env: (name: string) => string) => {
    test('the Debug pages say Debug is off, and the owner turns it on for the next start', async () => {
        const at = page();
        await inTurn(
            [en.nav.debugEvents, en.nav.debugBags, en.nav.debugHttp, en.nav.debugThreads],
            async (name) => {
                await openDebug(at, name);
                await expect(at.getByRole('heading', { name: debug.off.title })).toBeVisible();
            },
        );
        await openDebug(at, en.nav.debugProfiler);
        await expect(at.getByText(debug.profiler.off.about)).toBeVisible();
        await expect(at.getByRole('button', { name: debug.profiler.off.turnOn, exact: true })).toBeVisible();

        await openDebug(at, en.nav.debugThreads);
        await at.getByRole('button', { name: debug.off.turnOn }).click();
        await passwordIfAsked(at, at.getByRole('heading', { name: debug.waiting.title }));
        await expect(at.getByText(debug.waiting.running)).toBeVisible();
    });

    test('from the next start, the Threads page totals the runs of each resource, where they waited and the hitches', async () => {
        test.setTimeout(150_000);
        const at = page();
        const words = debug.threads;
        await restart(at);
        // Every started resource's Lua runtime loads the hook at its start and reports once.
        await expect(at.getByText(/^counting since .* resources? reports?$/)).toBeVisible({
            timeout: 60_000,
        });

        // `garage` is one of the fake's busy resources: each second it counts its runs, and every
        // twenty it runs a thread for a quarter of a second while the main thread hitches.
        const garage = join(env('E2E_SERVER_DATA'), 'resources', '[local]', 'garage');
        mkdirSync(garage, { recursive: true });
        writeFileSync(join(garage, 'fxmanifest.lua'), "fx_version 'cerulean'\ngame 'gta5'\n");
        await typeIn(at, 'refresh');
        await typeIn(at, 'ensure garage');
        await typeIn(at, 'fake_debug_demo 1');
        const resources = at.getByRole('table', { name: words.views.resources });
        await expect(resources.getByRole('row', { name: /garage/ })).toBeVisible({ timeout: 30_000 });

        await at
            .getByRole('group', { name: words.view })
            .getByRole('button', { name: new RegExp(`^${words.views.places}`) })
            .click();
        await expect(
            at.getByRole('list', { name: words.views.places }).getByText('garage/server/main.lua:88'),
        ).toBeVisible({ timeout: 45_000 });
        await expect(at.getByRole('region', { name: words.hitches, exact: true })).toContainText(
            words.verdicts.explained,
        );
    });

    test('with Debug on, the Events, State bags and HTTP pages show what a resource counted', async () => {
        const at = page();
        // What the fake's `garage` counts: an event every twenty seconds, a state bag each second,
        // and one request, thirty seconds after the hook started.
        const counted: [string, string][] = [
            [en.nav.debugEvents, 'garage:giveVehicle'],
            [en.nav.debugBags, 'fuel'],
            [en.nav.debugHttp, 'paste.example'],
        ];
        await inTurn(counted, async ([name, row]) => {
            await openDebug(at, name);
            await expect(at.getByRole('main')).toContainText('garage', { timeout: 45_000 });
            await expect(at.getByRole('main')).toContainText(row, { timeout: 45_000 });
        });
    });

    test("a capture of FXServer's profiler records the ticks asked for and is read on the Profiler page", async () => {
        test.setTimeout(120_000);
        const at = page();
        const words = debug.profiler;
        await openDebug(at, en.nav.debugProfiler);
        const capture = at.getByRole('region', { name: words.capture.title, exact: true });
        await capture
            .getByRole('group', { name: words.capture.length })
            .getByRole('button', { name: words.capture.lengths['100'] })
            .click();
        await capture.getByRole('button', { name: words.capture.start }).click();
        await expect(capture.getByText(words.capture.recording(100))).toBeVisible();

        const captures = at.getByRole('table', { name: words.captures });
        await expect(captures.getByRole('row')).toHaveCount(2, { timeout: 60_000 });
        await expect(captures).toContainText('ada');
        await expect(at.getByRole('heading', { name: /^Capture of / })).toBeVisible();

        await at.getByRole('link', { name: en.nav.audit, exact: true }).click();
        const log = at.getByRole('table', { name: en.audit.caption });
        await expect(
            log.getByRole('row', { name: new RegExp(en.audit.actions.profiler_recorded) }),
        ).toContainText('Ticks: 100');
    });

    test('the Starts page times each start of FXServer and what each resource took of it', async () => {
        const at = page();
        const words = en.starts;
        await at.getByRole('link', { name: en.nav.starts, exact: true }).click();
        await expect(at.getByRole('heading', { level: 1 })).toHaveText(words.title);
        await expect(at.getByText(words.tiles.last, { exact: true })).toBeVisible();
        const latest = at.getByRole('button', { name: /^Show the start of / }).first();
        await latest.click();
        await expect(at.getByRole('heading', { name: /^Start of / })).toBeVisible();
        const resources = at.getByRole('region', { name: words.cols.resource });
        await expect(resources).toContainText('hello');
        await expect(resources).toContainText('greeter');
    });

    test('a script error in the console shows among the console findings, under its resource', async () => {
        const at = page();
        const words = en.findings;
        await typeIn(at, 'fake_print SCRIPT ERROR: @fake/server.lua:12: attempt to index a nil value');
        await at.getByRole('link', { name: en.nav.findings, exact: true }).click();
        await expect(at.getByRole('heading', { level: 1 })).toHaveText(words.title);
        // Owned by the resource whose channel printed it, as FXServer prints a thread's error there:
        // `fake_print` prints as the resource `fake`.
        const byResource = at.getByRole('region', { name: words.byResource });
        await expect(byResource.getByRole('button', { name: 'fake', exact: true })).toBeVisible();
        const list = at.getByRole('region', { name: words.list, exact: true });
        await expect(list).toContainText(words.rules.scriptError.name);
        await expect(list).toContainText('server.lua:12');

        // Off again, from the settings: the next start leaves the build as it was.
        await at.goto('/settings/features');
        const debugSwitch = (checked?: boolean) =>
            at.getByRole('switch', { name: en.settings.items.switchDebug.label, exact: true, checked });
        if (await debugSwitch().isChecked()) {
            await debugSwitch().click();
        }
        await passwordIfAsked(at, debugSwitch(false));
        // Left on the Overview: a settings page links its own entries under the rail's names.
        await fromRail(at, en.nav.overview);
    });
};
