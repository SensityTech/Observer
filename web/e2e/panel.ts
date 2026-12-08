// What the flows share besides the page: requests to the API as the panel sends them, under the
// page's session, and the console lines the fake FXServer reads.
import { expect, type Locator, type Page } from '@playwright/test';

import type { OnlinePlayers } from '../src/api/generated/OnlinePlayers';
import { en } from '../src/i18n/english';

export const PASSWORD = 'e2e-owner-passphrase';

export type Answer = { status: number; body: unknown };

const patience = 120_000;

export const api = (
    page: Page,
    method: string,
    path: string,
    body?: unknown,
    bytes?: number[],
): Promise<Answer> =>
    page.evaluate(
        async (request) => {
            const headers: Record<string, string> = { accept: 'application/json' };
            const key = localStorage.getItem('observer.sessionKey');
            if (key !== null) {
                headers['x-observer-session-key'] = key;
            }
            if (request.method !== 'GET') {
                headers['content-type'] =
                    request.bytes === undefined ? 'application/json' : 'application/octet-stream';
            }
            let sent: BodyInit | undefined;
            if (request.bytes !== undefined) {
                sent = new Uint8Array(request.bytes);
            } else if (request.body !== undefined) {
                sent = JSON.stringify(request.body);
            }
            const response = await fetch(`/api${request.path}`, {
                method: request.method,
                headers,
                credentials: 'same-origin',
                body: sent,
            });
            const text = await response.text();
            return { status: response.status, body: text === '' ? null : (JSON.parse(text) as unknown) };
        },
        { method, path, body, bytes },
    );

/** The answer's body, once its status says it went through. */
export const ok = <T>(answer: Answer, what: string): T => {
    expect(answer.status, `${what}: ${JSON.stringify(answer.body)}`).toBeLessThan(300);
    return answer.body as T;
};

/** Types `line` into FXServer's console, as the Console page sends it, without leaving the page. */
export const typeIn = async (page: Page, line: string) => {
    ok(await api(page, 'POST', '/servers/default/console', { line }), line);
};

/** Restarts FXServer, asking again while a start or a stop before it is still under way. */
export const restart = async (page: Page) => {
    await expect
        .poll(async () => (await api(page, 'POST', '/servers/default/restart')).status, {
            timeout: patience,
            intervals: [1000],
        })
        .toBeLessThan(300);
};

/** The server id of `name` once Observer counts them online. */
export const serverId = async (page: Page, name: string) => {
    let id: number | undefined;
    await expect
        .poll(
            async () => {
                const online = ok<OnlinePlayers>(
                    await api(page, 'GET', '/servers/default/players/online'),
                    'the players online',
                );
                id = online.players.find((player) => player.name === name)?.netId;
                return id;
            },
            { timeout: 30_000, intervals: [500] },
        )
        .toBeDefined();
    return id ?? 0;
};

/** Waits for `next`, giving the password first when the panel asks for it again. */
export const passwordIfAsked = async (page: Page, next: Locator) => {
    const reauth = page.locator('dialog[open]').filter({ hasText: en.reauth.title });
    await expect(next.or(reauth)).toBeVisible();
    if (await reauth.isVisible()) {
        await reauth.getByLabel(en.reauth.password, { exact: true }).fill(PASSWORD);
        await reauth.getByRole('button', { name: en.reauth.submit }).click();
    }
    await expect(next).toBeVisible();
};

const twoDigits = (value: number) => String(value).padStart(2, '0');

/** `at` in local time, to the minute, as `date` and `time` fields take it: `YYYY-MM-DD` and `HH:MM`. */
export const localMinute = (at: Date) => ({
    date: `${String(at.getFullYear())}-${twoDigits(at.getMonth() + 1)}-${twoDigits(at.getDate())}`,
    time: `${twoDigits(at.getHours())}:${twoDigits(at.getMinutes())}`,
});

/** Runs `step` for each of `items`, one after the other. */
export const inTurn = <T>(items: T[], step: (item: T) => Promise<void>) =>
    items.reduce(async (previous, item) => {
        await previous;
        await step(item);
    }, Promise.resolve());

/** Opens a page from the rail, where a settings page also links its own entry of the same name. */
export const fromRail = async (page: Page, name: string) => {
    await page
        .getByRole('navigation', { name: en.nav.sections })
        .getByRole('link', { name, exact: true })
        .click();
};
