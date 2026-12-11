import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Timeline } from '../api/generated/Timeline';
import { I18nProvider } from '../i18n/I18nProvider';
import { BASE_LANES } from './lanes';
import TimelineChart, { type TimelineChartProps } from './TimelineChart';

/** The price scale's width, left of the plot. */
const SCALE = 64;
const PLOT = 800;
const BUCKETS = 100;
const FROM = 1_765_400_400;
const STEP = 120;
/** Where the chart's box starts on the page. */
const PAGE_LEFT = 100;

// The library draws on canvases, which the test DOM does not have. This one lays its cells out as
// the library does, the scale's then each pane's canvas, and places the buckets as `fitContent`
// does: bucket `i` in the middle of the `i`th of as many bars as the plot holds.
const library = vi.hoisted(() => {
    const scale = 64;
    const plot = 800;
    const bars = 100;
    const spacing = plot / bars;
    const geometry = { from: 0, step: 1 };
    const createChart = (element: HTMLElement) => {
        const axis = document.createElement('canvas');
        const pane = document.createElement('canvas');
        pane.dataset.pane = '';
        element.append(axis, pane);
        return {
            addSeries: () => ({
                setData: () => {},
                applyOptions: () => {},
                attachPrimitive: () => {},
                createPriceLine: () => ({ applyOptions: () => {} }),
            }),
            applyOptions: () => {},
            priceScale: () => ({ width: () => scale, applyOptions: () => {} }),
            panes: () => [0, 1, 2, 3].map(() => ({ setStretchFactor: () => {}, getHeight: () => 120 })),
            timeScale: () => ({
                fitContent: () => {},
                width: () => plot,
                timeToCoordinate: (time: number) => ((time - geometry.from) / geometry.step + 0.5) * spacing,
                // The bar under the pointer, as the library gives it: a whole one.
                coordinateToLogical: (x: number) => Math.min(bars - 1, Math.ceil(x / spacing - 1)),
                subscribeVisibleLogicalRangeChange: () => {},
                unsubscribeVisibleLogicalRangeChange: () => {},
            }),
            subscribeCrosshairMove: () => {},
            unsubscribeCrosshairMove: () => {},
            clearCrosshairPosition: () => {},
            setCrosshairPosition: () => {},
            remove: () => {},
        };
    };
    return { createChart, geometry };
});

vi.mock('lightweight-charts', async (importOriginal) => ({
    ...(await importOriginal<typeof import('lightweight-charts')>()),
    createChart: library.createChart,
}));

class TestCanvas {
    getContext() {
        return {
            fillStyle: '',
            clearRect: () => {},
            fillRect: () => {},
            getImageData: () => ({ data: [37, 99, 235, 255] }),
        };
    }
}

class TestResizeObserver {
    observe() {}
    disconnect() {}
}

const timeline: Timeline = {
    from: FROM,
    step: STEP,
    buckets: BUCKETS,
    last: null,
    series: [{ series: 'players', values: Array.from({ length: BUCKETS }, () => 12) }],
    observed: Array.from({ length: BUCKETS }, () => 24),
    online: Array.from({ length: BUCKETS }, () => 24),
    frames: null,
    usual: null,
};

const legend = { title: '', keys: [] };

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const drawChart = async () => {
    const onZoom = vi.fn();
    const props: TimelineChartProps = {
        timeline,
        compare: null,
        lanes: BASE_LANES,
        events: [],
        forecast: null,
        periods: [],
        now: null,
        cursor: null,
        onCursor: () => {},
        onZoom,
        onReset: () => {},
        onEvent: () => {},
        labelledBy: 'title',
        describedBy: 'summary',
        valueText: '',
        legends: {
            players: legend,
            frames: legend,
            cpu: legend,
            memory: legend,
            ping: legend,
            network: legend,
            heap: legend,
            disk: legend,
        },
    };
    const { container } = render(
        <I18nProvider>
            <TimelineChart {...props} />
        </I18nProvider>,
    );
    await settle();
    const surface = container.querySelector<HTMLElement>('input[type=range] + div');
    const pane = container.querySelector<HTMLElement>('canvas[data-pane]');
    if (surface === null || pane === null) {
        throw new Error('the chart was not drawn');
    }
    surface.getBoundingClientRect = () => new DOMRect(PAGE_LEFT, 0, SCALE + PLOT, 600);
    return { surface, pane, onZoom };
};

/**
 * A pointer event at `x`, the plot's own pixels, on `target`, which starts `offset` pixels into the
 * chart's box: the browser counts `offsetX` from the element under the pointer.
 */
const pointer = (type: string, target: HTMLElement, x: number, offset = SCALE) => {
    const event = new PointerEvent(type, {
        bubbles: true,
        button: 0,
        pointerId: 1,
        pointerType: 'mouse',
        clientX: PAGE_LEFT + SCALE + x,
    });
    Object.defineProperty(event, 'offsetX', { value: SCALE + x - offset });
    act(() => {
        target.dispatchEvent(event);
    });
};

/** The instant the chart draws at `x` of the plot: its buckets' starts in the middle of their bars. */
const instantAt = (x: number) => FROM + (x / (PLOT / BUCKETS) - 0.5) * STEP;

describe('TimelineChart', () => {
    beforeEach(() => {
        library.geometry.from = FROM;
        library.geometry.step = STEP;
        vi.stubGlobal('OffscreenCanvas', TestCanvas);
        vi.stubGlobal('ResizeObserver', TestResizeObserver);
        Element.prototype.setPointerCapture ??= () => {};
        Element.prototype.releasePointerCapture ??= () => {};
        Element.prototype.hasPointerCapture ??= () => false;
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should zoom on the instants under the pointer where the drag starts and ends', async () => {
        const { pane, onZoom } = await drawChart();

        pointer('pointerdown', pane, 303);
        pointer('pointermove', pane, 505);
        pointer('pointerup', pane, 505);

        expect(onZoom).toHaveBeenCalledOnce();
        expect(onZoom).toHaveBeenCalledWith(instantAt(303), instantAt(505));
    });

    it('should zoom on the same instants whatever element the pointer is over', async () => {
        const { surface, pane, onZoom } = await drawChart();

        pointer('pointerdown', pane, 300);
        pointer('pointermove', surface, 500, 0);
        pointer('pointerup', surface, 500, 0);

        expect(onZoom).toHaveBeenCalledWith(instantAt(300), instantAt(500));
    });

    it('should zoom to the end of the window when the drag runs past the plot', async () => {
        const { pane, onZoom } = await drawChart();

        pointer('pointerdown', pane, 600);
        pointer('pointermove', pane, PLOT + 140);
        pointer('pointerup', pane, PLOT + 140);

        expect(onZoom).toHaveBeenCalledWith(instantAt(600), FROM + BUCKETS * STEP);
    });

    it('should zoom from the start of the window when the drag starts over the price scale', async () => {
        const { pane, onZoom } = await drawChart();

        pointer('pointerdown', pane, -30);
        pointer('pointermove', pane, 200);
        pointer('pointerup', pane, 200);

        expect(onZoom).toHaveBeenCalledWith(FROM, instantAt(200));
    });

    it('should leave a click alone', async () => {
        const { pane, onZoom } = await drawChart();

        pointer('pointerdown', pane, 300);
        pointer('pointerup', pane, 303);

        expect(onZoom).not.toHaveBeenCalled();
    });
});
