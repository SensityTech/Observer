import { useEffect, useId, useRef, useState, type ReactNode, type RefObject } from 'react';

import { watchDrift } from './drift';

const GAP = 6;

/**
 * A panel of controls under its button, in the browser's top layer, so that no card clips it. The
 * browser closes it on Escape and on a click outside; what it holds is there only while it shows.
 */
export function Popover({
    panel,
    label,
    width,
    buttonClassName,
    trigger,
    children,
}: {
    /** The panel, for what it holds to close it. */
    panel: RefObject<HTMLDialogElement | null>;
    /** The panel's accessible name. */
    label: string;
    /** In pixels; less in a window too narrow for it. */
    width: number;
    buttonClassName: string;
    /** What the button shows: its accessible name. */
    trigger: ReactNode;
    children: ReactNode;
}) {
    const id = useId();
    const button = useRef<HTMLButtonElement>(null);
    /** Where it shows; null while it is closed. */
    const [at, setAt] = useState<{ top: number; left: number } | null>(null);

    useEffect(() => {
        const anchor = button.current;
        return at === null || anchor === null
            ? undefined
            : watchDrift(anchor, () => panel.current?.hidePopover());
    }, [at, panel]);

    // What was pressed may go away with what it did: the keyboard stays in the panel.
    useEffect(() => {
        if (at !== null && document.activeElement === document.body) {
            panel.current?.focus();
        }
    });

    return (
        <>
            <button
                ref={button}
                type="button"
                className={buttonClassName}
                aria-haspopup="dialog"
                aria-expanded={at !== null}
                aria-controls={id}
                popoverTarget={id}
            >
                {trigger}
            </button>
            <dialog
                ref={panel}
                id={id}
                popover="auto"
                aria-label={label}
                tabIndex={-1}
                className="fixed inset-auto m-0 rounded-box border border-line-strong bg-surface p-4 text-left text-body font-normal whitespace-normal text-ink shadow-pop outline-none open:animate-pop"
                style={{
                    ...at,
                    width: `min(${width}px, calc(100vw - ${2 * GAP}px))`,
                    maxHeight: `calc(100dvh - ${(at?.top ?? 0) + GAP}px)`,
                }}
                // Placed before it shows, so it never paints a frame at the browser's default spot.
                onBeforeToggle={(event) => {
                    const box = button.current?.getBoundingClientRect();
                    if (event.newState === 'closed' || box === undefined) {
                        setAt(null);
                        return;
                    }
                    const room = document.documentElement.clientWidth - GAP - width;
                    setAt({ top: box.bottom + GAP, left: Math.max(GAP, Math.min(box.left, room)) });
                }}
                onToggle={(event) => {
                    if (event.newState === 'open') {
                        event.currentTarget.focus();
                    }
                }}
            >
                {at !== null && children}
            </dialog>
        </>
    );
}
