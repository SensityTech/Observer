import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, screen } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import type { Recording } from '../api/generated/Recording';
import { MeContext } from '../auth/me';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime } from '../live/realtime';
import { record } from '../views/fixtures';
import { RecordingPage } from './RecordingPage';

vi.mock('@tanstack/react-router', () => ({
    useParams: () => ({ id: 'r1' }),
    useNavigate: () => () => {},
    Link: ({ to, children, className }: { to: string; children: ReactNode; className?: string }) => (
        <a href={to} className={className}>
            {children}
        </a>
    ),
}));

const VIEWER: Me = {
    id: 2,
    username: 'grace',
    isOwner: false,
    permissions: Permission.RecordingsView.toString(16),
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

const RECORDING: Recording = {
    id: 'r1',
    at: '2026-12-11T21:42:07Z',
    victim: { license: 'license:aa', name: 'Mara Voss', player: 4 },
    killer: { license: 'license:bb', name: 'Dex Holloway', player: null },
    cause: 'WEAPON_PISTOL',
    seconds: 2,
    bytes: 100,
    parts: ['victim'],
    kept: false,
    complete: true,
};

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

/** The page of `RECORDING`, in a browser without WebCodecs, and what it asked the server for. */
const open = async () => {
    const asked: string[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string) => {
            const path = String(input).replace(/^\/api\/servers\/default/, '');
            asked.push(path);
            if (path === '/recordings/r1') {
                return Response.json(RECORDING);
            }
            return new Response(record(1, 0, new Uint8Array([1])));
        }),
    );
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: () => ({ send: () => {}, close: () => {} }),
        refetch: () => {},
    });
    render(
        <I18nProvider>
            <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
                <MeContext value={VIEWER}>
                    <LiveContext value={live}>
                        <RecordingPage />
                    </LiveContext>
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    await settle();
    await settle();
    await settle();
    await settle();
    return asked;
};

describe('RecordingPage', () => {
    beforeEach(() => {
        Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true });
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should read each view the recording holds once, and no other, as each read is in the audit log', async () => {
        const asked = await open();

        expect(asked).toEqual(['/recordings/r1', '/recordings/r1/victim']);
        expect(
            screen.getByRole('heading', { name: en.recordings.killedBy('Mara Voss', 'Dex Holloway') }),
        ).not.toBeNull();
        expect(screen.queryByRole('button', { name: en.recordings.keep })).toBeNull();
        expect(screen.getByText(en.recordings.player.browser)).not.toBeNull();
    });

    it('should blame the address, not the browser, when the panel is reached over plain HTTP', async () => {
        Object.defineProperty(window, 'isSecureContext', { value: false, configurable: true });
        await open();

        expect(screen.getByText(en.recordings.player.insecure)).not.toBeNull();
        expect(screen.queryByText(en.recordings.player.browser)).toBeNull();
    });
});
