import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { MapCanvas, type Dot } from './MapCanvas';

const DOTS: Dot[] = [
    { id: 3, x: 412, y: -1208, tier: 'regular', name: 'Ruby Vex', label: 'Ruby Vex, Regular, 23h 40m' },
    { id: 7, x: -500, y: 2000, tier: 'new', name: 'kaito', label: 'kaito, New, 2h 5m' },
];

/** jsdom lays nothing out: every map is 800 by 600. */
class FixedSize {
    constructor(private readonly report: ResizeObserverCallback) {}
    observe() {
        this.report([{ contentRect: { width: 800, height: 600 } } as ResizeObserverEntry], this as never);
    }
    disconnect() {}
}

/** Whether a mark placed there lies out of the 800 by 600 map. */
const outside = (style: CSSStyleDeclaration) =>
    parseFloat(style.left) < 0 ||
    parseFloat(style.left) > 800 ||
    parseFloat(style.top) < 0 ||
    parseFloat(style.top) > 600;

/** Where the first player's mark stands in the box. */
const markAt = () => {
    const style = screen.getByRole('button', { name: DOTS[0]!.label }).parentElement!.style;
    return { left: parseFloat(style.left), top: parseFloat(style.top) };
};

const draw = (props: Partial<Parameters<typeof MapCanvas>[0]> = {}) => {
    const onSelect = vi.fn();
    render(
        <I18nProvider>
            <MapCanvas
                image={null}
                bounds={null}
                dots={DOTS}
                selected={null}
                names={false}
                focus={null}
                onSelect={onSelect}
                {...props}
            />
        </I18nProvider>,
    );
    return onSelect;
};

describe('MapCanvas', () => {
    beforeEach(() => {
        vi.stubGlobal('ResizeObserver', FixedSize);
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should give each player a button named by their name, colour and play time', async () => {
        const onSelect = draw();
        await act(async () => {});

        fireEvent.click(screen.getByRole('button', { name: DOTS[0]!.label }));

        expect(screen.getByRole('button', { name: DOTS[1]!.label })).not.toBeNull();
        expect(onSelect).toHaveBeenCalledWith(3);
        expect(screen.queryByText('Ruby Vex')).toBeNull();
    });

    it('should draw each trail of two places or more under the marks, ending where its player stands', async () => {
        draw({
            selected: 3,
            trails: [
                {
                    id: 3,
                    points: [
                        { x: 300, y: -1300 },
                        { x: 360, y: -1250 },
                        { x: 412, y: -1208 },
                    ],
                },
                { id: 7, points: [{ x: -500, y: 2000 }] },
            ],
        });
        await act(async () => {});

        const lines = [...document.querySelectorAll('polyline')];
        expect(lines).toHaveLength(1);
        const places = lines[0]!.getAttribute('points')!.split(' ');
        expect(places).toHaveLength(3);
        const mark = screen.getByRole('button', { name: DOTS[0]!.label }).parentElement!.style;
        const [left, top] = places[2]!.split(',').map(Number);
        expect([left, top]).toEqual([
            Math.round(parseFloat(mark.left) * 10) / 10,
            Math.round(parseFloat(mark.top) * 10) / 10,
        ]);
        expect(lines[0]!.getAttribute('stroke-width')).toBe('2.5');
    });

    it('should name the selected player, or every player when asked', async () => {
        draw({ selected: 7 });
        await act(async () => {});

        expect(screen.getByText('kaito')).not.toBeNull();
        expect(screen.queryByText('Ruby Vex')).toBeNull();
        expect(screen.getByRole('button', { name: DOTS[1]!.label }).getAttribute('aria-pressed')).toBe(
            'true',
        );
        cleanup();

        draw({ names: true });
        await act(async () => {});
        expect(screen.getByText('Ruby Vex')).not.toBeNull();
        expect(screen.getByText('kaito')).not.toBeNull();
    });

    it('should draw Rockstar’s map as tiles in place of the grid, and tell when its servers do not send it', async () => {
        const onTilesFailed = vi.fn();
        draw({ tiles: 'atlas', onTilesFailed });
        await act(async () => {});
        const tiles = [...document.querySelectorAll('img')];

        expect(tiles.length).toBeGreaterThan(1);
        expect(tiles[0]!.src).toBe('https://s.rsg.sc/sc/images/games/GTAV/map/game/0/0/0.jpg');
        for (const tile of tiles) {
            expect(tile.src).toMatch(
                /^https:\/\/s\.rsg\.sc\/sc\/images\/games\/GTAV\/map\/game\/\d\/\d+\/\d+\.jpg$/,
            );
            expect(tile.getAttribute('referrerpolicy')).toBe('no-referrer');
        }
        expect(screen.queryAllByText('0')).toHaveLength(0);
        expect(screen.getByRole('button', { name: DOTS[0]!.label })).not.toBeNull();

        // A tile that does not come leaves the whole map under it; the whole map missing is told.
        fireEvent.error(tiles[1]!);
        expect(tiles[1]!.style.visibility).toBe('hidden');
        expect(onTilesFailed).not.toHaveBeenCalled();
        fireEvent.error(tiles[0]!);
        expect(onTilesFailed).toHaveBeenCalledTimes(1);
    });

    it('should bring a mark out of view into it when the keyboard reaches it', async () => {
        draw({ tiles: 'atlas' });
        await act(async () => {});
        const mark = screen.getByRole('button', { name: DOTS[0]!.label });
        for (let click = 0; click < 8; click += 1) {
            fireEvent.click(screen.getByRole('button', { name: en.map.zoomIn }));
        }
        expect(outside(mark.parentElement!.style)).toBe(true);

        fireEvent.focus(mark);

        expect(parseFloat(mark.parentElement!.style.left)).toBeCloseTo(400, 0);
        expect(parseFloat(mark.parentElement!.style.top)).toBeCloseTo(300, 0);
    });

    it('should zoom from its buttons and draw a grid of game coordinates without an image', async () => {
        draw();
        await act(async () => {});
        const scaleBefore = screen.getByText(/ m$/).textContent;

        fireEvent.click(screen.getByRole('button', { name: en.map.zoomIn }));
        fireEvent.click(screen.getByRole('button', { name: en.map.zoomIn }));
        fireEvent.click(screen.getByRole('button', { name: en.map.zoomIn }));

        expect(screen.getByText(/ m$/).textContent).not.toBe(scaleBefore);
        expect(screen.getAllByText('0').length).toBeGreaterThan(0);
    });

    it('should move from the keyboard once focused, farther with Shift, and zoom and show the whole map', async () => {
        draw({ tiles: 'atlas' });
        await act(async () => {});
        const map = screen.getByRole('application', { name: en.map.area });
        const start = markAt();

        expect(map.tabIndex).toBe(0);
        expect(map.getAttribute('aria-describedby')).toBe(screen.getByText(en.map.keys).id);
        fireEvent.keyDown(map, { key: 'ArrowRight' });
        expect(markAt().left).toBeCloseTo(start.left - 80, 5);
        fireEvent.keyDown(map, { key: 'ArrowUp', shiftKey: true });
        expect(markAt().top).toBeCloseTo(start.top + 320, 5);

        const scale = screen.getByText(/ m$/).textContent;
        fireEvent.keyDown(map, { key: '+' });
        expect(screen.getByText(/ m$/).textContent).not.toBe(scale);
        fireEvent.keyDown(map, { key: '-' });
        fireEvent.keyDown(map, { key: '-' });
        fireEvent.keyDown(map, { key: 'Home' });
        // The whole map, 2048 by 3072 at its base zoom, framed in the 800 by 600 box.
        const whole = markAt();
        fireEvent.keyDown(map, { key: '0' });
        expect(markAt()).toEqual(whole);
        fireEvent.keyDown(map, { key: 'ArrowLeft' });
        expect(markAt().left).toBeCloseTo(whole.left + 80, 5);

        // From a player's mark too: the keyboard reaches the marks inside the map.
        fireEvent.keyDown(screen.getByRole('button', { name: DOTS[0]!.label }), { key: 'ArrowDown' });
        expect(markAt().top).toBeCloseTo(whole.top - 80, 5);
    });

    it('should leave the keys of a field over the map, and those with Ctrl, to them', async () => {
        draw({ children: <input aria-label="Find" /> });
        await act(async () => {});
        const start = markAt();

        const typed = fireEvent.keyDown(screen.getByRole('textbox', { name: 'Find' }), { key: 'ArrowLeft' });
        const pageZoom = fireEvent.keyDown(screen.getByRole('application'), { key: '-', ctrlKey: true });
        fireEvent.keyDown(screen.getByRole('button', { name: en.map.zoomIn }), { key: 'ArrowLeft' });

        expect(markAt()).toEqual(start);
        expect(typed).toBe(true);
        expect(pageZoom).toBe(true);
    });

    it('should draw the owner’s image from its tiles when it was cut, the coarse ones under', async () => {
        const fetched: string[] = [];
        vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
            fetched.push(String(input));
            return new Response(new Blob(['tile'], { type: 'image/jpeg' }));
        });
        let made = 0;
        vi.stubGlobal(
            'URL',
            class extends URL {
                static override createObjectURL() {
                    made += 1;
                    return `blob:tile-${made}`;
                }
                static override revokeObjectURL() {}
            },
        );
        draw({
            image: {
                width: 2000,
                height: 1000,
                version: '1a2b',
                url: null,
                tiles: {
                    width: 2000,
                    height: 1000,
                    base: 3,
                    deepest: 3,
                    tile: 256,
                    cut: true,
                    url: (zoom, x, y) => `/tiles/${zoom}/${x}/${y}`,
                },
            },
            bounds: { west: -1000, east: 1000, south: -500, north: 500 },
            dots: [],
        });
        await waitFor(() => expect(document.querySelectorAll('img').length).toBeGreaterThan(1));

        // The whole image framed in 800 by 600 is about a third of its size: zoom 2 of 3.
        expect(fetched[0]).toContain('/tiles/0/0/0');
        expect(fetched.some((path) => path.includes('/tiles/2/'))).toBe(true);
        expect(fetched.some((path) => path.includes('/tiles/3/'))).toBe(false);
        expect(document.querySelector('img')!.getAttribute('src')).toMatch(/^blob:tile-/);
        vi.restoreAllMocks();
    });
});
