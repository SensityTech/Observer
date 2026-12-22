import { afterEach, describe, expect, it, vi } from 'vitest';

import { watchDrift } from './drift';

const anchored = () => {
    const anchor = document.createElement('button');
    let top = 100;
    anchor.getBoundingClientRect = () => new DOMRect(40, top, 80, 32);
    const close = vi.fn();
    const stop = watchDrift(anchor, close);
    return { close, stop, moveTo: (next: number) => (top = next) };
};

describe('watchDrift', () => {
    afterEach(() => vi.restoreAllMocks());

    it('should close nothing for a scroll that leaves the anchor where it is', () => {
        const { close, stop, moveTo } = anchored();
        const output = document.body.appendChild(document.createElement('div'));

        output.dispatchEvent(new Event('scroll'));
        moveTo(104);
        output.dispatchEvent(new Event('scroll'));

        expect(close).not.toHaveBeenCalled();
        stop();
        output.remove();
    });

    it('should close once the anchor moved away, or the window is wider or narrower', () => {
        const { close, stop, moveTo } = anchored();

        moveTo(60);
        window.dispatchEvent(new Event('scroll'));
        expect(close).toHaveBeenCalledTimes(1);

        moveTo(100);
        vi.stubGlobal('innerWidth', window.innerWidth - 200);
        window.dispatchEvent(new Event('resize'));
        expect(close).toHaveBeenCalledTimes(2);
        stop();
        vi.unstubAllGlobals();
    });

    it('should close nothing for a keyboard that takes some of the height, unless the anchor moves', () => {
        const { close, stop, moveTo } = anchored();

        window.dispatchEvent(new Event('resize'));
        expect(close).not.toHaveBeenCalled();

        moveTo(20);
        window.dispatchEvent(new Event('resize'));
        expect(close).toHaveBeenCalledOnce();
        stop();
    });

    it('should watch nothing any more once stopped', () => {
        const { close, stop, moveTo } = anchored();
        stop();

        moveTo(0);
        window.dispatchEvent(new Event('scroll'));
        window.dispatchEvent(new Event('resize'));

        expect(close).not.toHaveBeenCalled();
    });
});
