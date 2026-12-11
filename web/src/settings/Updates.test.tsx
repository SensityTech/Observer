import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { UpdatesView } from '../api/generated/UpdatesView';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const words = en.settings.updates;

beforeAll(() => {
    // jsdom has the element but not its modal methods.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
});

/** The API, answering each `METHOD /path` from `routes`; anything else is not found. */
const serve = (routes: Record<string, (body: unknown) => Response>) => {
    const sent: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            const body: unknown = init.body === undefined ? undefined : JSON.parse(String(init.body));
            sent.push({ route, body });
            const answer = routes[route];
            return answer ? answer(body) : Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const VIEW: UpdatesView = {
    current: '1.0.0',
    checkedAt: '2026-12-11T09:00:00Z',
    checking: false,
    checkFailure: null,
    available: null,
    job: null,
    last: null,
    blocked: null,
    nextRestartAt: null,
    autoInstall: false,
    heldBack: null,
};

describe('Update settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should let new releases install by themselves once saved, and say a release waits for a restart', async () => {
        const sent = serve({
            'GET /updates': () => Response.json(VIEW),
            'PUT /updates/settings': (body) => Response.json({ ...VIEW, ...(body as object) }),
        });
        await openSettings('/settings/updates');

        fireEvent.click(screen.getByRole('switch', { name: en.settings.items.autoInstall.label }));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));
        const asked = await screen.findByRole('alertdialog', { name: words.confirmTitle });
        expect(sent.some(({ route }) => route === 'PUT /updates/settings')).toBe(false);
        fireEvent.click(within(asked).getByRole('button', { name: words.confirm }));

        await screen.findByText(words.saved);
        expect(sent.find(({ route }) => route === 'PUT /updates/settings')?.body).toEqual({
            autoInstall: true,
        });
        expect(screen.getByText(words.noRestart)).not.toBeNull();
    });

    it('should say which release it installs and when, and which one it leaves to the owner', async () => {
        serve({
            'GET /updates': () =>
                Response.json({
                    ...VIEW,
                    autoInstall: true,
                    job: {
                        version: '1.1.0',
                        when: 'scheduledRestart',
                        step: 'verify',
                        state: 'running',
                        startedBy: '',
                        automatic: true,
                        startedAt: '2026-12-11T09:00:00Z',
                        finishedAt: null,
                        download: null,
                        restartAt: null,
                        failure: null,
                    },
                } satisfies UpdatesView),
        });
        await openSettings('/settings/updates');

        expect(await screen.findByText(words.underWay('1.1.0'), { exact: false })).not.toBeNull();
        expect(screen.getByRole('link', { name: words.seeIt })).not.toBeNull();
        cleanup();

        serve({
            'GET /updates': () =>
                Response.json({
                    ...VIEW,
                    autoInstall: true,
                    available: {
                        version: '1.1.0',
                        name: 'Observer 1.1.0',
                        publishedAt: null,
                        notes: '',
                        notesCut: false,
                        url: 'https://github.com/SensityTech/Observer/releases/tag/v1.1.0',
                        asset: null,
                        signed: true,
                    },
                    heldBack: { version: '1.1.0', reason: 'rolledBack' },
                } satisfies UpdatesView),
        });
        await openSettings('/settings/updates');

        expect(
            await screen.findByText(en.updates.auto.heldBack.rolledBack('1.1.0'), { exact: false }),
        ).not.toBeNull();
    });

    it('should say the checks are off rather than offer the switch', async () => {
        serve({
            'GET /updates': () =>
                Response.json({ code: 'feature_disabled', params: { feature: 'updates' } }, { status: 409 }),
        });
        await openSettings('/settings/updates');

        expect(await screen.findByText(words.off, { exact: false })).not.toBeNull();
        expect(screen.queryByRole('switch', { name: en.settings.items.autoInstall.label })).toBeNull();
    });
});
