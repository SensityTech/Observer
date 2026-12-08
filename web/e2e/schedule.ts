// The schedule's two rules on the fake. A restart whose time comes while no one is online is
// skipped. The memory limit reads FXServer's private memory, the figure the Overview shows, which the
// fake holds at `fake_memory_mb` megabytes from its start; the global setup has a run settled after
// seconds rather than an hour, and the restart planned seconds ahead rather than ten minutes.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/en';
import { fromRail, localMinute, passwordIfAsked, restart } from './panel';

const words = en.schedule;
const items = en.settings.items;
const MEGABYTES = { KB: 1 / 1024, MB: 1, GB: 1024 } as const;

/** `HH:MM`, local time, about three minutes from now: the host's zone is the schedule's. */
const soon = () => {
    const at = new Date(Date.now() + 180_000);
    return { time: localMinute(at).time, at: at.setSeconds(0, 0) };
};

/** Saves the restart settings shown, giving the password if the panel asks for it. */
const save = async (page: Page) => {
    await page.getByRole('button', { name: en.settings.bar.save, exact: true }).click();
    await passwordIfAsked(page, page.getByText(words.saved));
};

export const scheduleFlows = (page: () => Page, env: (name: string) => string) => {
    test('a scheduled restart whose time comes while no one is online is skipped', async () => {
        test.setTimeout(300_000);
        const at = page();
        await at.goto('/settings/restarts');
        const restarts = at.getByRole('main');
        await restarts.getByLabel(items.scheduleEnabled.label, { exact: true }).check();
        const { time, at: due } = soon();
        const times = restarts.getByRole('group', { name: items.scheduleTimes.label });
        await times.getByLabel(words.addTime, { exact: true }).fill(time);
        await times.getByRole('button', { name: words.add, exact: true }).click();
        // The flows before restarted FXServer by hand: no skip for that.
        await restarts.getByLabel(items.skipAfterStart.label, { exact: true }).fill('0');
        await restarts.getByLabel(items.skipWhenEmpty.label, { exact: true }).check();
        await save(at);

        await fromRail(at, en.nav.schedule);
        const next = at.getByRole('region', { name: words.nextTitle });
        await expect(next).toContainText(time);
        await expect(next).toContainText(words.skipsWhenEmpty);

        // The time comes and goes by, the server still up.
        await fromRail(at, en.nav.audit);
        const log = at.getByRole('table', { name: en.audit.caption });
        await expect(async () => {
            await at.reload();
            await expect(log.getByText(en.audit.actions.scheduled_restart_skipped).first()).toBeVisible({
                timeout: 2_000,
            });
        }).toPass({ timeout: Math.max(0, due - Date.now()) + 60_000, intervals: [5_000] });
        await expect(log).toContainText(en.audit.dropReasons.serverEmpty);
        await expect(at.locator('dl.status')).toContainText(en.server_state.states.online);

        await at.goto('/settings/restarts');
        await restarts.getByLabel(items.skipWhenEmpty.label, { exact: true }).uncheck();
        await restarts.getByRole('button', { name: words.removeTime(time) }).click();
        await restarts.getByLabel(items.skipAfterStart.label, { exact: true }).fill('120');
        await restarts.getByLabel(items.scheduleEnabled.label, { exact: true }).uncheck();
        await save(at);
    });

    test('past its memory limit for a minute, a settled run is restarted as Observer planned', async () => {
        test.setTimeout(300_000);
        const at = page();
        const cfg = join(env('E2E_SERVER_DATA'), 'server.cfg');
        const before = readFileSync(cfg, 'utf8');
        writeFileSync(cfg, `${before}set fake_memory_mb 600\n`);

        await at.goto('/settings/restarts');
        const restarts = at.getByRole('main');
        await restarts.getByLabel(items.memoryLimit.label, { exact: true }).check();
        await restarts.getByLabel(en.settings.restarts.memoryGigabytes, { exact: true }).fill('0.5');
        await save(at);

        await restart(at);
        await fromRail(at, en.nav.overview);
        await at.getByRole('button', { name: new RegExp(`^${en.overview.details}`) }).click();
        const memory = at
            .getByRole('region', { name: en.overview.details, exact: true })
            .getByRole('region', { name: en.tiles.memory.label, exact: true });
        await expect
            .poll(
                async () => {
                    const shown = /([\d.,]+)\s*([KMG]B)/.exec(await memory.innerText());
                    return shown === null
                        ? 0
                        : Number(shown[1].replaceAll(',', '')) *
                              MEGABYTES[shown[2] as keyof typeof MEGABYTES];
                },
                { timeout: 60_000 },
            )
            .toBeGreaterThan(512);

        // Settled, then past the limit for a minute: the restart comes a few seconds ahead.
        const settled = Number(env('E2E_MEMORY_SETTLED'));
        const lead = Number(env('E2E_MEMORY_LEAD'));
        await fromRail(at, en.nav.schedule);
        const next = at.getByRole('region', { name: words.nextTitle });
        await expect(async () => {
            await at.reload();
            await expect(next).toContainText('Planned by Observer', { timeout: 2_000 });
        }).toPass({ timeout: (settled + 60 + 30) * 1000, intervals: [2_000] });
        // The next run starts at its usual memory, past no limit.
        writeFileSync(cfg, before);
        await fromRail(at, en.nav.overview);
        await expect(at.getByText(en.server_state.restartedOnSchedule)).toBeVisible({
            timeout: (lead + 60) * 1000,
        });

        await at.goto('/settings/restarts');
        await restarts.getByLabel(items.memoryLimit.label, { exact: true }).uncheck();
        await save(at);
        // Left on the Overview: a settings page links its own entries under the rail's names.
        await fromRail(at, en.nav.overview);
    });
};
