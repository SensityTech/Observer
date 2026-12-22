import type { LucideIcon } from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from 'react';

import { cn } from '../lib/cn';
import { watchDrift } from './drift';

export type MenuItem = {
    label: string;
    icon: LucideIcon;
    onSelect: () => void;
    danger?: boolean;
};

type MenuProps = {
    /** The button's accessible name. */
    label: string;
    buttonClassName: string;
    /** What the button shows. */
    children: ReactNode;
    items: MenuItem[];
    /** below-end under a toolbar button; above-stretch over the rail's footer, at its width. */
    placement: 'below-end' | 'above-stretch';
    /** What the menu shows above its items, read but not picked. */
    header?: ReactNode;
};

const GAP = 6;

/**
 * A menu in the browser's top layer (the popover attribute), so no scrolling card clips it. The
 * browser closes it on Escape and on a click outside.
 */
export function Menu({ label, buttonClassName, children, items, placement, header }: MenuProps) {
    const id = useId();
    const menu = useRef<HTMLDivElement>(null);
    const button = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        const popover = menu.current;
        if (popover === null) {
            return;
        }
        const viewport = document.documentElement;
        let unwatch = () => {};
        // Placed before it shows, so it never paints a frame at the browser's default spot.
        const place = (event: Event) => {
            const anchor = button.current;
            if (!(event instanceof ToggleEvent) || event.newState !== 'open' || anchor === null) {
                return;
            }
            const box = anchor.getBoundingClientRect();
            if (placement === 'below-end') {
                popover.style.top = `${box.bottom + GAP}px`;
                popover.style.right = `${viewport.clientWidth - box.right}px`;
                popover.style.left = 'auto';
            } else {
                popover.style.bottom = `${viewport.clientHeight - box.top + GAP}px`;
                popover.style.left = `${box.left}px`;
                popover.style.width = `${box.width}px`;
            }
        };
        const follow = (event: Event) => {
            if (!(event instanceof ToggleEvent)) {
                return;
            }
            unwatch();
            const anchor = button.current;
            if (event.newState !== 'open' || anchor === null) {
                return;
            }
            const box = anchor.getBoundingClientRect();
            // Its own size, not its box on screen: the menu is still growing into place.
            const { offsetWidth: width, offsetHeight: height } = popover;
            if (
                placement === 'below-end' &&
                box.bottom + GAP + height > viewport.clientHeight - GAP &&
                box.top - GAP - height >= GAP
            ) {
                popover.style.top = `${box.top - GAP - height}px`;
            }
            // A button near the left edge has no room for the menu before its end.
            if (placement === 'below-end' && box.right - width < GAP) {
                const furthest = viewport.clientWidth - GAP - width;
                popover.style.right = 'auto';
                popover.style.left = `${Math.max(GAP, Math.min(box.left, furthest))}px`;
            }
            popover.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
            unwatch = watchDrift(anchor, () => popover.hidePopover());
        };
        popover.addEventListener('beforetoggle', place);
        popover.addEventListener('toggle', follow);
        return () => {
            popover.removeEventListener('beforetoggle', place);
            popover.removeEventListener('toggle', follow);
            unwatch();
        };
    }, [placement]);

    const select = (item: MenuItem) => {
        menu.current?.hidePopover();
        button.current?.focus();
        item.onSelect();
    };

    return (
        <>
            <button
                ref={button}
                type="button"
                className={buttonClassName}
                aria-label={label}
                aria-haspopup="menu"
                aria-controls={id}
                popoverTarget={id}
            >
                {children}
            </button>
            <MenuPopover ref={menu} id={id} label={label} items={items} header={header} onPick={select} />
        </>
    );
}

/** Where a menu opened by a right click, or by the keyboard's menu key, shows: in the viewport. */
export type MenuPoint = { x: number; y: number };

/**
 * A menu that opens where it is asked, as a right click opens one: `open` shows it at a point with
 * the items for what was clicked, and the focus goes back where it was once it closes.
 */
export function useContextMenu() {
    const id = useId();
    const menu = useRef<HTMLDivElement>(null);
    const back = useRef<HTMLElement | null>(null);
    const turns = useRef(0);
    const [shown, setShown] = useState<{ at: MenuPoint; items: MenuItem[]; turn: number } | null>(null);

    useEffect(() => {
        const popover = menu.current;
        if (popover === null || shown === null) {
            return;
        }
        const viewport = document.documentElement;
        if (popover.matches(':popover-open')) {
            popover.hidePopover();
        }
        popover.style.left = `${shown.at.x}px`;
        popover.style.top = `${shown.at.y}px`;
        popover.showPopover();
        const box = popover.getBoundingClientRect();
        if (box.right > viewport.clientWidth - GAP) {
            popover.style.left = `${Math.max(GAP, shown.at.x - box.width)}px`;
        }
        if (box.bottom > viewport.clientHeight - GAP) {
            popover.style.top = `${Math.max(GAP, shown.at.y - box.height)}px`;
        }
        popover.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
        const close = () => popover.hidePopover();
        // Light dismiss reports late, after the next menu may be asked for: only this turn clears it.
        const ended = (event: Event) => {
            if (!(event instanceof ToggleEvent) || event.newState !== 'closed') {
                return;
            }
            const focus = document.activeElement;
            if (focus === null || focus === document.body || popover.contains(focus)) {
                back.current?.focus();
            }
            setShown((was) => (was?.turn === shown.turn ? null : was));
        };
        popover.addEventListener('toggle', ended);
        // The wheel, not scroll: picking the row may scroll the page under a menu just shown.
        window.addEventListener('wheel', close, { capture: true, passive: true });
        window.addEventListener('resize', close);
        return () => {
            popover.removeEventListener('toggle', ended);
            window.removeEventListener('wheel', close, { capture: true });
            window.removeEventListener('resize', close);
        };
    }, [shown]);

    const open = (at: MenuPoint, items: MenuItem[]) => {
        if (items.length === 0) {
            return;
        }
        back.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        turns.current += 1;
        setShown({ at, items, turn: turns.current });
    };

    const pick = (item: MenuItem) => {
        menu.current?.hidePopover();
        back.current?.focus();
        item.onSelect();
    };

    return {
        open,
        menu: <MenuPopover ref={menu} id={id} items={shown?.items ?? []} onPick={pick} />,
    };
}

const moveFocus = (event: KeyboardEvent<HTMLDivElement>) => {
    const entries = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const current = entries.indexOf(document.activeElement as HTMLElement);
    const target = {
        ArrowDown: entries[(current + 1) % entries.length],
        ArrowUp: entries[(current - 1 + entries.length) % entries.length],
        Home: entries[0],
        End: entries.at(-1),
    }[event.key];
    if (target !== undefined) {
        event.preventDefault();
        target.focus();
    }
};

function MenuPopover({
    ref,
    id,
    label,
    items,
    header,
    onPick,
}: {
    ref: Ref<HTMLDivElement>;
    id: string;
    label?: string;
    items: MenuItem[];
    header?: ReactNode;
    onPick: (item: MenuItem) => void;
}) {
    return (
        <div
            ref={ref}
            id={id}
            popover="auto"
            className="fixed inset-auto m-0 min-w-60 rounded-box border border-line-strong bg-surface p-1.5 text-ink shadow-pop open:animate-pop"
        >
            {header !== undefined && <div className="mb-1.5 border-b border-line">{header}</div>}
            <div role="menu" aria-label={label} tabIndex={-1} onKeyDown={moveFocus}>
                {items.map((item) => (
                    <button
                        key={item.label}
                        type="button"
                        role="menuitem"
                        className={cn(
                            'flex min-h-8.5 w-full items-center gap-2.5 rounded-sm px-2.5 text-left text-nav hover:bg-hover focus-visible:bg-hover focus-visible:outline-none max-md:min-h-11',
                            item.danger
                                ? 'text-danger-ink'
                                : 'text-ink-2 hover:text-ink focus-visible:text-ink [&>svg]:text-ink-3',
                        )}
                        onClick={() => onPick(item)}
                    >
                        <item.icon size={16} strokeWidth={1.5} aria-hidden="true" />
                        {item.label}
                    </button>
                ))}
            </div>
        </div>
    );
}
