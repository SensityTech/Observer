// The Logs page: lines a resource writes through the bridge, as the fake's `fake_log` has its
// bridge report them, shown live, then narrowed to a channel, a search, a player and a period.
import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';
import { channelName } from '../src/logs/words';
import { localMinute, serverId, typeIn } from './panel';

const words = en.logs;

/** `YYYY-MM-DDTHH:MM` in local time, as a `datetime-local` field takes it. */
const local = (at: Date) => {
    const { date, time } = localMinute(at);
    return `${date}T${time}`;
};

export const logFlows = (page: () => Page) => {
    test("a resource's lines show live on the Logs page, and narrow to a channel, a search, a player and a period", async () => {
        const at = page();
        await at.getByRole('link', { name: en.nav.logs, exact: true }).click();
        await expect(at.getByRole('heading', { level: 1 })).toContainText(words.title);
        const all = at.getByRole('region', { name: words.allChannels, exact: true });
        await expect(all.getByText(words.live, { exact: true })).toBeVisible();
        // By its own text: the Console channel shows each command typed, which holds the line's.
        const line = (region: typeof all, text: string) =>
            region.locator('ol > li').filter({ has: at.getByText(text, { exact: true }) });

        await typeIn(at, 'fake_join Cy');
        const cy = await serverId(at, 'Cy');
        await typeIn(at, 'fake_log bank - Vault opened for the night');
        await typeIn(at, `fake_log bank ${String(cy)} Deposit at Fleeca`);
        await typeIn(at, 'fake_log garage - Vehicle stored');
        // The commands come up to a second after the lines they write, when the audit log is read.
        await expect(line(all, 'fake_log garage - Vehicle stored')).toContainText(
            channelName(en, 'observer.console'),
        );
        // Followed live: the page is not read again.
        const deposit = line(all, 'Deposit at Fleeca');
        await expect(deposit).toContainText(words.resource('fake'));
        await expect(deposit).toContainText('amount');
        await expect(line(all, 'Vehicle stored')).toBeVisible();
        await expect(line(all, 'Vault opened for the night')).toBeVisible();

        await at
            .getByRole('navigation', { name: words.channels })
            .getByRole('button', { name: /^bank\b/ })
            .click();
        const bank = at.getByRole('region', { name: channelName(en, 'bank'), exact: true });
        await expect(line(bank, 'Deposit at Fleeca')).toBeVisible();
        await expect(line(bank, 'Vault opened for the night')).toBeVisible();
        await expect(line(bank, 'Vehicle stored')).toHaveCount(0);

        const search = at.getByRole('searchbox', { name: words.search });
        await search.fill('Fleeca');
        await search.press('Enter');
        await expect(bank.getByText(words.notLive, { exact: true })).toBeVisible();
        await expect(line(bank, 'Deposit at Fleeca')).toBeVisible();
        await expect(line(bank, 'Vault opened for the night')).toHaveCount(0);
        await search.fill('');
        await search.press('Enter');
        await expect(line(bank, 'Vault opened for the night')).toBeVisible();

        await line(bank, 'Deposit at Fleeca')
            .getByRole('button', { name: words.playerMenu('Cy') })
            .click();
        await at.getByRole('menuitem', { name: words.playerPick }).click();
        const clear = at.getByRole('button', { name: words.clearPlayer('Cy') });
        await expect(clear).toBeVisible();
        await expect(line(bank, 'Deposit at Fleeca')).toBeVisible();
        await expect(line(bank, 'Vault opened for the night')).toHaveCount(0);
        await clear.click();
        await expect(line(bank, 'Vault opened for the night')).toBeVisible();

        await at
            .getByRole('group', { name: words.period })
            .getByRole('button', { name: words.periods.custom })
            .click();
        const now = Date.now();
        await at.getByLabel(words.from, { exact: true }).fill(local(new Date(now - 48 * 3_600_000)));
        await at.getByLabel(words.to, { exact: true }).fill(local(new Date(now - 24 * 3_600_000)));
        await at.getByRole('button', { name: words.apply, exact: true }).click();
        await expect(bank.getByText(words.noMatch)).toBeVisible();

        await typeIn(at, `fake_drop ${String(cy)} 2 - Exiting`);
    });
};
