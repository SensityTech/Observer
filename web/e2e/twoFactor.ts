// Two-factor authentication from end to end: the owner sets it up from My account with the key the
// dialog shows, signs in with a code from it, is refused the same code a second time, signs in once
// with a recovery code and is refused it after, then turns it off and signs in with the password
// alone.
import { createHmac } from 'node:crypto';

import { expect, test, type Page } from '@playwright/test';

import { en } from '../src/i18n/english';
import { fromRail, PASSWORD } from './panel';

const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const STEP = 30_000;

/** The RFC 6238 code an authenticator app shows for `key`, in base32, at `at`. */
const totp = (key: string, at: number) => {
    const bits = [...key.replace(/\s/g, '').toUpperCase()]
        .map((symbol) => BASE32.indexOf(symbol).toString(2).padStart(5, '0'))
        .join('');
    const secret = Buffer.from(
        Array.from({ length: Math.floor(bits.length / 8) }, (_, index) =>
            parseInt(bits.slice(index * 8, index * 8 + 8), 2),
        ),
    );
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(Math.floor(at / STEP)));
    const mac = createHmac('sha1', secret).update(counter).digest();
    const offset = (mac.at(-1) ?? 0) & 0xf;
    return String((mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, '0');
};

const words = en.myAccount.twoFactor;
const setup = en.twoFactorSetup;
const second = en.login.second;

/** The account menu closes when the account reads anew: opened again until its item is there. */
const signOut = async (page: Page) => {
    await expect(async () => {
        await page.getByRole('button', { name: en.account.menu('ada') }).click();
        await page.getByRole('menuitem', { name: en.account.signOut }).click({ timeout: 2_000 });
    }).toPass();
    await expect(page.getByRole('button', { name: en.login.submit, exact: true })).toBeVisible();
};

/** The password step of the sign-in, after which the account asks for its code. */
const password = async (page: Page) => {
    await page.getByLabel(en.login.username).fill('ada');
    await page.getByLabel(en.login.password, { exact: true }).fill(PASSWORD);
    await page.getByRole('button', { name: en.login.submit, exact: true }).click();
};

const code = async (page: Page, value: string) => {
    await expect(page.getByRole('heading', { level: 1 })).toContainText(second.title);
    await page.getByLabel(second.code, { exact: true }).fill(value);
    await page.getByRole('button', { name: second.submit, exact: true }).click();
};

/** A refused code has the network wait a second before its next attempt. */
const afterRefusal = (page: Page) => page.waitForTimeout(1_500);

const overview = (page: Page) =>
    expect(page.getByRole('heading', { level: 1 })).toContainText(en.overview.title);

export const twoFactorFlows = (page: () => Page) => {
    let key = '';
    let recovery: string[] = [];

    test('the owner turns on two-factor authentication from My account', async () => {
        const at = page();
        await at.goto('/settings/account');
        await at.getByRole('button', { name: words.setUp, exact: true }).click();
        const dialog = at.locator('dialog[open]');
        await dialog.getByLabel(setup.password, { exact: true }).fill(PASSWORD);
        await dialog.getByRole('button', { name: setup.continue, exact: true }).click();
        await expect(dialog.getByRole('img', { name: setup.qr })).toBeVisible();
        key = await dialog.getByLabel(setup.key, { exact: true }).inputValue();
        await dialog.getByLabel(setup.code, { exact: true }).fill(totp(key, Date.now()));
        await dialog.getByRole('button', { name: setup.verify, exact: true }).click();

        await expect(dialog).toContainText(setup.codesTitle);
        recovery = await dialog
            .getByRole('list', { name: setup.codesLabel })
            .getByRole('listitem')
            .allTextContents();
        expect(recovery).toHaveLength(10);
        await dialog.getByRole('button', { name: setup.saved, exact: true }).click();
        await expect(at.getByText(words.turnedOn)).toBeVisible();
        await expect(at.getByText(words.codesLeft(10))).toBeVisible();
    });

    test('signing in asks for a code after the password, and the same code works once', async () => {
        const at = page();
        await signOut(at);
        await password(at);
        // The code that turned it on took the current step: the app's next one is taken.
        const next = totp(key, Date.now() + STEP);
        await code(at, next);
        await overview(at);

        await signOut(at);
        await password(at);
        await code(at, next);
        await expect(at.getByText(en.errors.invalid_two_factor_code)).toBeVisible();
        await afterRefusal(at);
    });

    test('a recovery code signs in once, then the owner turns it off and signs in with the password', async () => {
        const at = page();
        await code(at, recovery[0] ?? '');
        await overview(at);

        await signOut(at);
        await password(at);
        await code(at, recovery[0] ?? '');
        await expect(at.getByText(en.errors.invalid_two_factor_code)).toBeVisible();
        await afterRefusal(at);
        await code(at, (recovery[1] ?? '').toUpperCase());
        await overview(at);

        await at.goto('/settings/account');
        await expect(at.getByText(words.codesLeft(8))).toBeVisible();
        await at.getByRole('button', { name: words.turnOff, exact: true }).click();
        const dialog = at.locator('dialog[open]');
        await dialog.getByLabel(words.password, { exact: true }).fill(PASSWORD);
        // The password alone never turns it off: a recovery code not used yet stands for the phone.
        await dialog.getByLabel(en.reauth.code, { exact: true }).fill(recovery[2] ?? '');
        await dialog.getByRole('button', { name: words.turnOff, exact: true }).click();
        await expect(at.getByText(words.turnedOff)).toBeVisible();
        await expect(at.getByText(words.aboutOff)).toBeVisible();

        await fromRail(at, en.nav.overview);
        await signOut(at);
        await password(at);
        await overview(at);
    });
};
