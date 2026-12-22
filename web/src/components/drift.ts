/** How far an anchor may move before what is fixed beside it looks left behind. */
const SLACK = 8;

/**
 * Calls `close` once `anchor` moved away from what was placed by it, a menu or a tip, or once the
 * window is narrower or wider. A scroll that leaves the anchor where it is closes nothing, as the
 * console follows its output all the time, nor does a keyboard that comes up on a phone.
 */
export const watchDrift = (anchor: Element, close: () => void) => {
    const placed = anchor.getBoundingClientRect();
    const { innerWidth: width } = window;
    const check = () => {
        const { top, left } = anchor.getBoundingClientRect();
        if (Math.abs(top - placed.top) > SLACK || Math.abs(left - placed.left) > SLACK) {
            close();
        }
    };
    const resized = () => (window.innerWidth === width ? check() : close());
    window.addEventListener('scroll', check, true);
    window.addEventListener('resize', resized);
    return () => {
        window.removeEventListener('scroll', check, true);
        window.removeEventListener('resize', resized);
    };
};
