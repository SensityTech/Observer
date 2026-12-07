import { useLayoutEffect, useState, type RefObject } from 'react';

/** From how many garments a list draws only what is in view. */
export const DRAWN_FROM = 120;

/**
 * Where a list starts in what scrolls it, the page or an element: measured after each render and as
 * the page scrolls or resizes, since what sits above it can grow without the list drawing again.
 */
export function useListOffset(
    list: RefObject<HTMLElement | null>,
    scroller: RefObject<HTMLElement | null> | null,
    enabled: boolean,
) {
    const [offset, setOffset] = useState(0);
    useLayoutEffect(() => {
        if (!enabled) {
            return;
        }
        const measure = () => {
            const element = list.current;
            if (element === null) {
                return;
            }
            const top = element.getBoundingClientRect().top;
            const frame = scroller?.current ?? null;
            const next = Math.round(
                frame === null
                    ? top + window.scrollY
                    : top - frame.getBoundingClientRect().top + frame.scrollTop,
            );
            setOffset((was) => (was === next ? was : next));
        };
        measure();
        const target: EventTarget = scroller?.current ?? window;
        target.addEventListener('scroll', measure, { passive: true });
        window.addEventListener('resize', measure);
        return () => {
            target.removeEventListener('scroll', measure);
            window.removeEventListener('resize', measure);
        };
    });
    return offset;
}
