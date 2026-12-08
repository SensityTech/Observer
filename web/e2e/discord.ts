// Signing the staff in with Discord, against the fake Discord Observer starts in place of
// discord.com when the global setup sets `OBSERVER_TEST_DISCORD`: the owner sets the application
// up, links a role of Observer to the community's Moderator role, and `e2e-mod`, a Moderator there,
// signs in through the consent page and holds that role here.
import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';
import { fromRail, PASSWORD, passwordIfAsked } from './panel';

/** What the fake Discord checks: `observer_app::discord::fake`. */
const APPLICATION = '1100000000000000001';
const SECRET = 'fake-client-secret';
const BOT = 'fake.bot.token';
const GUILD = '1200000000000000002';
const MEMBER = 'e2e-mod';
const ROLE = 'Moderators';

const words = en.settings.discord;
const items = en.settings.items;

const signOut = async (page: Page, username: string) => {
    await page.getByRole('button', { name: en.account.menu(username) }).click();
    await page.getByRole('menuitem', { name: en.account.signOut }).click();
    await expect(page.getByRole('button', { name: en.login.submit, exact: true })).toBeVisible();
};

export const discordFlows = (page: () => Page) => {
    test('the owner sets up Discord sign-in, Discord seeing the bot on the server', async () => {
        const at = page();
        await at.goto('/settings/discord');
        const redirect = `${new URL(at.url()).origin}/api/auth/discord/callback`;
        await expect(at.getByRole('main')).toContainText(words.steps.redirect);
        await expect(at.getByRole('main')).toContainText(redirect);
        await at.getByLabel(items.discordApplication.label, { exact: true }).fill(APPLICATION);
        await at.getByLabel(items.discordSecret.label, { exact: true }).fill(SECRET);
        await at.getByLabel(items.discordBot.label, { exact: true }).fill(BOT);
        await at.getByLabel(items.discordGuild.label, { exact: true }).fill(GUILD);
        await at.getByRole('button', { name: en.settings.bar.save, exact: true }).click();
        await passwordIfAsked(at, at.getByText(words.turnedOn));
        await expect(at.getByText(words.noStaff)).toBeVisible();
    });

    test("a role of Observer is given by a role of the community's Discord server", async () => {
        const at = page();
        const dialogWords = en.users.roles.dialog;
        await at.goto('/settings/users');
        await at.getByRole('button', { name: en.users.roles.add }).click();
        const dialog = at.getByRole('dialog', { name: dialogWords.createTitle });
        await dialog.getByLabel(dialogWords.name, { exact: true }).fill(ROLE);
        // Listed from the server through the bot.
        await dialog.getByLabel(dialogWords.links).selectOption({ label: 'Moderator' });
        await expect(dialog.getByRole('button', { name: dialogWords.removeLink('Moderator') })).toBeVisible();
        await dialog.getByRole('button', { name: dialogWords.create, exact: true }).click();
        await passwordIfAsked(at, at.getByText(en.users.roles.created(ROLE)));
        await expect(at.getByRole('table', { name: en.users.roles.caption })).toContainText('Moderator');
    });

    test('a Moderator on Discord signs in through Discord and holds the linked role', async () => {
        const at = page();
        await signOut(at, 'ada');
        const consent = at.waitForRequest((request) => request.url().includes('/oauth2/authorize'));
        await at.getByRole('button', { name: en.login.discord }).click();
        const asked = new URL((await consent).url());
        expect(asked.searchParams.get('client_id')).toBe(APPLICATION);
        expect(asked.searchParams.get('response_type')).toBe('code');
        expect(asked.searchParams.get('code_challenge_method')).toBe('S256');
        expect(asked.searchParams.get('redirect_uri')).toMatch(/\/auth\/discord\/callback$/);

        // The fake's consent page lets its member in at once, and sends the browser back.
        await expect(at.getByRole('button', { name: en.account.menu(MEMBER) })).toBeVisible();
        await signOut(at, MEMBER);
        await at.getByLabel(en.login.username).fill('ada');
        await at.getByLabel(en.login.password, { exact: true }).fill(PASSWORD);
        await at.getByRole('button', { name: en.login.submit, exact: true }).click();
        await expect(at.getByRole('heading', { level: 1 })).toContainText(en.overview.title);

        await at.goto('/settings/discord');
        const staff = at.getByRole('region', { name: words.staff });
        await expect(staff).toContainText(MEMBER);
        await expect(staff).toContainText(ROLE);

        await at.getByRole('button', { name: words.turnOff.button }).click();
        const confirm = at.locator('dialog[open]');
        await expect(confirm).toContainText(words.turnOff.confirmTitle);
        await confirm.getByRole('button', { name: words.turnOff.submit, exact: true }).click();
        await passwordIfAsked(at, at.getByText(words.steps.title));
        // Left on the Overview: a settings page links its own entries under the rail's names.
        await fromRail(at, en.nav.overview);
    });
};
