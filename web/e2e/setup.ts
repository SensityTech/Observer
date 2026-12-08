// The server setup run again on a server set up as FiveM Legacy: each edition picked in turn, the
// build step listing what the test catalog has for its program, then Legacy saved and started
// again, with the licence key the cfg lacks written into it. The test catalog lists FXServer's
// build 99001 alone: none for cfx-server.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';
import { inTurn, passwordIfAsked } from './panel';

const words = en.serverSetup;
const heading = (page: Page) => page.getByRole('heading', { level: 1 });

/** From the edition step to the build step with `edition` picked, doing `atCfg` at the cfg step. */
const toBuild = async (
    page: Page,
    edition: string,
    atCfg: () => Promise<void> = () => Promise.resolve(),
    program = 'FXServer',
) => {
    await page.getByText(edition, { exact: true }).click();
    await expect(page.getByRole('radio', { name: edition })).toBeChecked();
    await page.getByRole('button', { name: words.continue, exact: true }).click();
    await expect(heading(page)).toContainText(words.headings.folder);
    await page.getByRole('button', { name: words.continue, exact: true }).click();
    await expect(heading(page)).toContainText(words.headings.cfg);
    await atCfg();
    await page.getByRole('button', { name: words.continue, exact: true }).click();
    // The panel names the server program of the edition picked.
    await expect(heading(page)).toHaveText(words.headings.build.replace('FXServer', program));
};

const backToEdition = (page: Page) =>
    inTurn([words.headings.cfg, words.headings.folder, words.headings.edition], async (step) => {
        await page.getByRole('button', { name: words.back, exact: true }).click();
        await expect(heading(page)).toContainText(step);
    });

export const setupFlows = (page: () => Page, env: (name: string) => string) => {
    test("the server setup lists each edition's builds, writes the licence key in the cfg, and saves the edition picked last", async () => {
        test.setTimeout(120_000);
        const at = page();
        const about = words.edition.about;
        const build = env('E2E_BUILD');
        // Another program's edition is saved only while FXServer is stopped.
        const controls = at.getByRole('group', { name: en.controls.label });
        await controls.getByRole('button', { name: en.controls.stop, exact: true }).click();
        const dialog = at.locator('dialog[open]');
        await expect(dialog).toContainText(en.controls.stopTitle);
        await dialog.getByRole('button', { name: en.controls.confirmStop, exact: true }).click();
        await expect(at.locator('dl.status')).toContainText(en.server_state.states.stopped);

        await at.goto('/server/setup');
        await expect(heading(at)).toContainText(words.headings.edition);
        await expect(at.getByRole('radio', { name: about.fivemLegacy })).toBeChecked();

        await at.getByText(about.fivemEnhanced, { exact: true }).click();
        await expect(at.getByRole('heading', { name: words.edition.changes })).toBeVisible();
        await toBuild(at, about.fivemEnhanced, undefined, 'cfx-server');
        await expect(at.getByText(words.build.leadLatest)).toBeVisible();
        await expect(at.getByText(words.build.none, { exact: true })).toBeVisible();
        await expect(at.getByText(words.build.noLatest)).toBeVisible();
        await expect(at.getByRole('heading', { name: words.build.before })).toBeVisible();
        await expect(at.getByText(words.build.writable, { exact: true })).toBeVisible();

        await backToEdition(at);
        await toBuild(at, about.redm);
        await expect(at.getByText(words.build.lead)).toBeVisible();
        const selected = at.getByRole('region', { name: words.build.selectedBuild });
        await expect(selected).toContainText(build);
        await expect(selected).toContainText(words.build.selected);
        await expect(at.getByRole('heading', { name: words.build.before })).toHaveCount(0);

        await backToEdition(at);
        const cfg = join(env('E2E_SERVER_DATA'), 'server.cfg');
        const licence = words.cfg.licenceForm;
        await toBuild(at, about.fivemLegacy, async () => {
            const key = at.getByLabel(licence.key, { exact: true });
            await key.fill('changeme');
            await at.getByRole('button', { name: licence.write, exact: true }).click();
            await expect(at.getByText(en.errors.invalid_licence_key)).toBeVisible();
            await key.fill(' cfxk_E2eFixtureKey_n3w ');
            await at.getByRole('button', { name: licence.write, exact: true }).click();
            await passwordIfAsked(at, at.getByText(licence.written('server.cfg')));
            expect(readFileSync(cfg, 'utf8')).toMatch(/^sv_licenseKey "?cfxk_E2eFixtureKey_n3w"?\r?$/m);
            await expect(at.getByText(words.cfg.kinds.licenceMissing())).toHaveCount(0);
        });
        await expect(at.getByRole('region', { name: words.build.selectedBuild })).toContainText(build);
        await at.getByRole('button', { name: words.continue, exact: true }).click();
        await expect(heading(at)).toContainText(words.headings.start);
        await at.getByRole('button', { name: words.start.saveAndStart }).click();
        await passwordIfAsked(at, at.getByRole('region', { name: words.launch.checked }));
        await expect(at.getByText(words.launch.ready)).toBeVisible({ timeout: 60_000 });
        await at.getByRole('link', { name: words.launch.overview }).click();
        await expect(at.locator('dl.status')).toContainText(en.server_state.states.online);

        await at.getByRole('link', { name: en.nav.audit, exact: true }).click();
        const log = at.getByRole('table', { name: en.audit.caption });
        await expect(log.getByText(en.audit.actions.launch_settings_changed).first()).toBeVisible();
    });
};
