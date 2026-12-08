// The Enhanced readiness report on the e2e server's folder, once a resource holds what FiveM for
// GTAV Enhanced takes otherwise: Gen8 assets in `stream/`, a Mumble native, a NUI callback.
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';

const words = en.tools.readiness;

export const readinessFlows = (page: () => Page, env: (name: string) => string) => {
    test('the Enhanced readiness report reads the folder again and says what each resource has to change', async () => {
        const at = page();
        await at.getByRole('link', { name: en.nav.tools, exact: true }).click();
        await at.getByRole('link', { name: en.tools.hub.readiness.open }).click();
        await expect(at.getByRole('heading', { level: 1 })).toHaveText(words.title);
        const resources = at.getByRole('region', { name: words.resources, exact: true });
        await expect(resources.getByText(words.none)).toBeVisible();

        const hello = join(env('E2E_SERVER_DATA'), 'resources', '[local]', 'hello');
        mkdirSync(join(hello, 'stream'), { recursive: true });
        writeFileSync(join(hello, 'stream', 'e2e_prop.ydr'), 'RSC7');
        writeFileSync(
            join(hello, 'client.lua'),
            "MumbleSetVolumeOverride(PlayerId(), 1.0)\nRegisterNUICallback('close', function(_, cb) cb('ok') end)\n",
        );
        appendFileSync(join(hello, 'fxmanifest.lua'), "client_script 'client.lua'\n");
        await at.getByRole('button', { name: words.readAgain }).click();

        // A finding's title, not the rule filter's option of the same words.
        const finding = (title: string) => resources.locator('p').filter({ hasText: title });
        await expect(finding(words.rules.streamFolder.title)).toBeVisible();
        await expect(finding(words.rules.mumbleNative.title)).toContainText('MumbleSetVolumeOverride');
        await expect(finding(words.rules.nuiCallbacks.title)).toBeVisible();
        await expect(resources).toContainText('hello');
        // The tile of what has to be converted: its name, its count, what it means.
        const convert = at.locator('.card', { hasText: words.severityHints.convert });
        await expect(convert).toHaveText(`${words.severities.convert}1${words.severityHints.convert}`);
    });
};
