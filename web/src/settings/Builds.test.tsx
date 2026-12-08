import { act, cleanup, fireEvent, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ArtifactsStatus } from '../api/generated/ArtifactsStatus';
import { ArtifactsProvider } from '../artifacts/context';
import { ARCHIVE, ARTIFACTS } from '../artifacts/fixtures';
import { en } from '../i18n/english';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { openSettings, settle } from './fixtures';

const items = en.settings.items;
const bar = en.settings.bar;

const STATUS = { ...(structuredClone(ARTIFACTS) as unknown as ArtifactsStatus), job: null };

/** Answers the build archive's read with the archive, and the builds' requests with `answer`. */
const answering = (answer: () => Response) =>
    vi.fn(async (path: string) => (path === '/api/build-archive' ? Response.json(ARCHIVE) : answer()));

/** The requests of the builds' settings, the archive's read left out. */
const sent = (fetch: ReturnType<typeof answering>) =>
    fetch.mock.calls.filter(([path]) => path !== '/api/build-archive') as unknown as [string, RequestInit][];

/** The FXServer builds category for an account holding `permissions`, the builds as the topic says. */
const page = async (permissions: string, isOwner = false) => {
    let socket: SocketEvents | undefined;
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    const view = await openSettings('/settings/builds', {
        me: {
            id: 2,
            username: 'kenji',
            isOwner,
            permissions,
            mustChangePassword: false,
            twoFactor: false,
            mustSetUpTwoFactor: false,
            discord: false,
        },
        around: (content: ReactNode) => (
            <LiveContext value={live}>
                <ArtifactsProvider>{content}</ArtifactsProvider>
            </LiveContext>
        ),
    });
    live.start();
    await settle();
    const say = (message: unknown) => act(() => socket?.message(JSON.stringify(message)));
    say({ type: 'hello', connectionId: 1, contract: 1 });
    say({ type: 'snapshot', topic: 'server.artifacts', data: STATUS });
    return { ...view, live };
};

describe('FXServer builds settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should keep a count of builds whole before sending the settings', async () => {
        const fetch = answering(() => Response.json(STATUS));
        vi.stubGlobal('fetch', fetch);
        const { getByLabelText, getByRole, getByText, live } = await page('60');

        fireEvent.change(getByLabelText(items.keepBuilds.label), { target: { value: '2.5' } });
        fireEvent.click(getByRole('button', { name: bar.save }));

        expect(getByText(en.artifacts.settings.problems.outOfRange)).toBeTruthy();
        expect(sent(fetch)).toEqual([]);
        live.stop();
    });

    it('should say the count of builds is only for a cleanup, and save the settings over their version', async () => {
        const fetch = answering(() =>
            Response.json({ settings: { ...STATUS.settings, keepBuilds: 5 }, version: 2 }),
        );
        vi.stubGlobal('fetch', fetch);
        const { getByLabelText, getByRole, getByText, live } = await page('60');

        fireEvent.change(getByLabelText(items.keepBuilds.label), { target: { value: '5' } });
        getByText(`· ${bar.applies([en.settings.appliesWhen.cleanup])}`);
        fireEvent.click(getByRole('button', { name: bar.save }));

        await waitFor(() => getByText(en.artifacts.settings.saved));
        const [path, init] = sent(fetch)[0]!;
        expect(path).toBe('/api/servers/default/artifacts/settings');
        expect(JSON.parse(String(init.body))).toEqual({
            settings: { ...STATUS.settings, keepBuilds: 5 },
            version: STATUS.version,
        });
        live.stop();
    });

    it('should send the choice to follow the latest build, which applies at once', async () => {
        const fetch = answering(() =>
            Response.json({ settings: { ...STATUS.settings, followLatest: true }, version: 2 }),
        );
        vi.stubGlobal('fetch', fetch);
        const { getByRole, getByText, live } = await page('60');

        fireEvent.click(getByRole('switch', { name: items.followLatest.label }));
        getByText(`· ${bar.applies([en.settings.appliesWhen.now])}`);
        fireEvent.click(getByRole('button', { name: bar.save }));

        await waitFor(() => getByText(en.artifacts.settings.saved));
        const [, init] = sent(fetch)[0]!;
        expect(JSON.parse(String(init.body))).toEqual({
            settings: { ...STATUS.settings, followLatest: true },
            version: STATUS.version,
        });
        live.stop();
    });

    it('should show the settings to an account that sees builds, without letting it change them', async () => {
        const { getByLabelText, getByText, queryByText, live } = await page('20');

        expect(getByText(en.artifacts.settings.readOnly)).toBeTruthy();
        expect(getByLabelText(items.keepBuilds.label).matches(':disabled')).toBe(true);
        expect(queryByText(bar.save)).toBeNull();
        live.stop();
    });

    it('should let the owner choose which builds the archive keeps, saved over its version', async () => {
        const fetch = answering(() => Response.json({}));
        fetch.mockImplementation(async (path: string) =>
            path === '/api/build-archive'
                ? Response.json(ARCHIVE)
                : Response.json({ ...ARCHIVE, settings: { ...ARCHIVE.settings, mode: 'every' }, version: 1 }),
        );
        vi.stubGlobal('fetch', fetch);
        const { findByRole, getByRole, getByText, live } = await page('fff', true);

        const every = await findByRole('button', { name: en.buildArchive.modes.every });
        fireEvent.click(every);
        getByText(`· ${bar.applies([en.settings.appliesWhen.now])}`);
        fireEvent.click(getByRole('button', { name: bar.save }));

        await waitFor(() => getByText(en.buildArchive.saved));
        const [path, init] = sent(fetch).find(([each]) => each === '/api/build-archive/settings')!;
        expect(path).toBe('/api/build-archive/settings');
        expect(JSON.parse(String(init.body))).toEqual({
            settings: { ...ARCHIVE.settings, mode: 'every' },
            version: null,
        });
        live.stop();
    });

    it('should show the archive settings to an account that is not the owner, without letting it change them', async () => {
        vi.stubGlobal(
            'fetch',
            answering(() => Response.json(STATUS)),
        );
        const { findByText, getByLabelText, live } = await page('60');

        await findByText(en.buildArchive.ownerOnly);
        expect(getByLabelText(items.archiveBudget.label).matches(':disabled')).toBe(true);
        live.stop();
    });
});
