import { useBlocker } from '@tanstack/react-router';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { createPortal } from 'react-dom';

import { useI18n } from '../i18n/I18nProvider';
import { askBeforeLeaving, asksForAll, leavePage } from '../lib/leaving';
import { Button } from './Button';
import { Dialog } from './Dialog';

type Place = { pathname: string };

type Move = { current: Place; next: Place };

type Leaving = { leave: () => void };

const savePressed = (event: KeyboardEvent) =>
    (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 's';

/**
 * Keeps what a page holds unsaved: going elsewhere in the panel asks first, closing the tab asks as
 * the browser does, and Ctrl S, or ⌘ S on a Mac, saves. `onSave` is called with nothing changed too,
 * but not while `of` is hidden, as what lies behind the settings search is.
 */
export function UnsavedGuard({
    dirty,
    onSave,
    of,
}: {
    dirty: boolean;
    onSave: () => void;
    /** What holds it. */
    of?: RefObject<HTMLElement | null>;
}) {
    const { t } = useI18n();
    const words = t.common.unsaved;
    const [other, setOther] = useState<Leaving | null>(null);
    const ask = useCallback((leave: () => void) => setOther({ leave }), []);
    useEffect(() => (dirty ? askBeforeLeaving(ask) : undefined), [dirty, ask]);
    const elsewhere = useCallback(
        ({ current, next }: Move) => current.pathname !== next.pathname && asksForAll(ask),
        [ask],
    );
    const link = useBlocker({ shouldBlockFn: elsewhere, disabled: !dirty, withResolver: true });

    const save = useRef(onSave);
    useLayoutEffect(() => {
        save.current = onSave;
    });
    useEffect(() => {
        const press = (event: KeyboardEvent) => {
            if (!savePressed(event)) {
                return;
            }
            event.preventDefault();
            // A dialog over the page has its own buttons, the question below among them.
            const covered =
                document.querySelector('dialog[open]') !== null ||
                of?.current?.closest('[hidden]') instanceof Element;
            if (!event.repeat && !covered) {
                save.current();
            }
        };
        window.addEventListener('keydown', press);
        return () => window.removeEventListener('keydown', press);
    }, [of]);

    const proceed = link.proceed;
    // Saved while the question was up: nothing of this form is lost by going on, and another asks
    // for what it holds.
    const [goingOn, setGoingOn] = useState<Leaving | null>(null);
    if (!dirty && other !== null) {
        setOther(null);
        setGoingOn(other);
    }
    useEffect(() => {
        if (goingOn !== null) {
            leavePage(goingOn.leave);
        }
    }, [goingOn]);
    useEffect(() => {
        if (!dirty) {
            proceed?.();
        }
    }, [dirty, proceed]);

    if (!dirty || (proceed === undefined && other === null)) {
        return null;
    }
    const leave = () => {
        setOther(null);
        proceed?.();
        other?.leave();
    };
    const stay = () => {
        setOther(null);
        link.reset?.();
    };
    // Out of the page, which may be hidden behind a search as the question comes up.
    return createPortal(
        <Dialog
            role="alertdialog"
            title={words.title}
            onClose={stay}
            footer={
                <>
                    <Button tone="ghost" onClick={stay}>
                        {words.stay}
                    </Button>
                    <Button tone="danger" onClick={leave}>
                        {words.leave}
                    </Button>
                </>
            }
        >
            <p>{words.body}</p>
        </Dialog>,
        document.body,
    );
}

/** The shortcut that saves, on the button that does. */
export function SaveKeys() {
    return (
        <kbd className="font-mono text-micro opacity-65 max-md:hidden" aria-hidden="true">
            Ctrl S
        </kbd>
    );
}
