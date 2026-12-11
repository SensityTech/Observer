import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { MapTiles } from '../api/generated/MapTiles';
import type { MapView } from '../api/generated/MapView';
import { en } from '../i18n/english';
import { LiveContext } from '../live/context';
import { Realtime } from '../live/realtime';
import { openSettings, settle } from './fixtures';

const words = en.settings.map;
const VERSION = '9f3c';

/** The largest image Observer takes, cut into 256 px tiles down to zoom 6, where it is at its own size. */
const viewWith = (tiles: MapTiles): MapView => ({
    settings: { imagery: 'image', bounds: null, newHours: 10, veteranHours: 100, everySeconds: 2 },
    image: {
        width: 16_384,
        height: 16_384,
        bytes: 29_294_110,
        addedAt: '2026-12-11T19:00:00Z',
        addedBy: 'ada',
        version: VERSION,
    },
    tiles,
});

/** jsdom lays nothing out: the placement's box is 512 by 512 inside its border. */
class FixedSize {
    constructor(private readonly report: ResizeObserverCallback) {}
    observe() {
        this.report([{ contentRect: { width: 512, height: 512 } } as ResizeObserverEntry], this as never);
    }
    disconnect() {}
}

/** The Live map category over a server that answers `view`, every request it gets kept in the list returned. */
const open = async (view: MapView) => {
    const asked: string[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string) => {
            const path = String(input).replace(/^\/api/, '');
            asked.push(path);
            if (path === '/servers/default/players/map') {
                return Response.json(view);
            }
            if (path.startsWith('/servers/default/players/map/')) {
                return new Response(new Blob(['png'], { type: 'image/png' }));
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    let made = 0;
    vi.stubGlobal(
        'URL',
        class extends URL {
            static override createObjectURL() {
                made += 1;
                return `blob:map-${made}`;
            }
            static override revokeObjectURL() {}
        },
    );
    vi.stubGlobal('ResizeObserver', FixedSize);
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: () => ({ send: () => {}, close: () => {} }),
        refetch: () => {},
    });
    await openSettings('/settings/map', {
        around: (page: ReactNode) => <LiveContext value={live}>{page}</LiveContext>,
    });
    await settle();
    return asked;
};

describe('Live map settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should draw the image to place from the tiles as fine as its box, never the image whole', async () => {
        const asked = await open(viewWith({ state: 'ready', deepest: 6, size: 256 }));
        await waitFor(() => expect(asked.some((path) => path.includes('/tiles/1/'))).toBe(true));

        // 512 px across for 16 384: a thirty-second of the image, which zoom 1 holds in 2 by 2 tiles.
        expect(
            asked.filter((path) => path.includes('/players/map/') && path !== '/servers/default/players/map'),
        ).toEqual(
            ['0/0/0', '1/0/0', '1/1/0', '1/0/1', '1/1/1'].map(
                (tile) => `/servers/default/players/map/tiles/${tile}?v=${VERSION}`,
            ),
        );
        expect(asked.some((path) => path.includes('/players/map/image'))).toBe(false);
    });

    it('should read a click in the pixels of the image at its own size, though tiles 32 times smaller draw it', async () => {
        await open(viewWith({ state: 'ready', deepest: 6, size: 256 }));
        const box = screen.getByRole('button', { name: words.clickWhere });
        box.getBoundingClientRect = () => DOMRect.fromRect({ x: 10, y: 20, width: 512, height: 512 });

        fireEvent.click(box, { clientX: 10 + 256, clientY: 20 + 128.5 });

        expect(screen.getByText(words.onImage('8192', '4112'))).toBeTruthy();
    });

    it('should load the image whole only when it is too large to cut', async () => {
        const asked = await open(viewWith({ state: 'tooLarge' }));
        await waitFor(() => expect(screen.getByRole('button', { name: words.clickWhere })).toBeTruthy());

        expect(asked).toContain(`/servers/default/players/map/image?v=${VERSION}`);
        expect(asked.some((path) => path.includes('/tiles/'))).toBe(false);
    });

    it('should wait for the tiles while the image is being cut, fetching neither them nor the image', async () => {
        const asked = await open(viewWith({ state: 'cutting' }));

        expect(screen.getByText(en.map.cutting)).toBeTruthy();
        expect(screen.queryByRole('button', { name: words.clickWhere })).toBeNull();
        expect(asked.some((path) => path.includes('/players/map/image') || path.includes('/tiles/'))).toBe(
            false,
        );
    });
});
