import { useEffect, useId, useLayoutEffect, useRef, type FormEvent, type ReactNode } from 'react';

import { cn } from '../lib/cn';

// Of a group of radio buttons, the checked one: the convention, and what Space would otherwise change.
const FIELD =
    'input:not([type="hidden"]):not([type="radio"]):enabled, input[type="radio"]:checked:enabled, select:enabled';

type DialogProps = {
    title: ReactNode;
    onClose: () => void;
    children: ReactNode;
    footer: ReactNode;
    /** Makes the dialog a form: Enter in a field submits it. */
    onSubmit?: () => void;
    /** A click on the backdrop closes the dialog, except while it holds something typed. */
    closeOnBackdrop?: boolean;
    role?: 'dialog' | 'alertdialog';
    className?: string;
    /**
     * Escape and the browser's own close leave it open: for what is shown once, such as a private
     * key, only a button of the footer closes it.
     */
    dismissible?: boolean;
    /**
     * Starts on the first field. Off for a dialog read from its top, whose field comes below what it
     * says: the browser then starts on the first thing to focus, and the text stays in view.
     */
    focusField?: boolean;
};

/**
 * A modal dialog on the native element: the browser traps the focus, makes the page inert and
 * closes it on Escape. Mount it to open it; it closes when its owner unmounts it.
 */
export function Dialog({
    title,
    onClose,
    children,
    footer,
    onSubmit,
    closeOnBackdrop = true,
    role,
    className,
    dismissible = true,
    focusField = true,
}: DialogProps) {
    const ref = useRef<HTMLDialogElement>(null);
    const titleId = useId();

    // A layout effect's cleanup runs while the element is still in the page, so close() can hand the
    // focus back to the trigger; removed open, the dialog would drop it on the body.
    useLayoutEffect(() => {
        const dialog = ref.current;
        if (dialog === null) {
            return;
        }
        dialog.showModal();
        if (!focusField) {
            return () => dialog.close();
        }
        // Chrome counts a body that scrolls as the first thing to focus: start on the first field.
        const field = () => dialog.querySelector<HTMLElement>(FIELD);
        const first = field();
        if (first !== null) {
            first.focus();
            return () => dialog.close();
        }
        // Still loading, so the browser focused a footer button, which Enter would press. The field
        // takes the focus once it arrives, unless the user has moved it in the meantime.
        const opened = document.activeElement;
        const arrival = new MutationObserver(() => {
            const arrived = field();
            if (arrived !== null) {
                arrival.disconnect();
                if (document.activeElement === opened) {
                    arrived.focus();
                }
            }
        });
        arrival.observe(dialog, { childList: true, subtree: true });
        return () => {
            arrival.disconnect();
            dialog.close();
        };
    }, [focusField]);

    useEffect(() => {
        const dialog = ref.current;
        if (dialog === null || dismissible) {
            return;
        }
        // A browser may close a modal dialog without a cancel the page can stop, on a second Escape:
        // open it again while it is still mounted.
        let mounted = true;
        const reopen = () => {
            if (mounted && !dialog.open) {
                dialog.showModal();
            }
        };
        dialog.addEventListener('close', reopen);
        return () => {
            mounted = false;
            dialog.removeEventListener('close', reopen);
        };
    }, [dismissible]);

    useEffect(() => {
        const dialog = ref.current;
        if (dialog === null || !closeOnBackdrop) {
            return;
        }
        // The dialog box fills its element, so a press on the element itself hit the backdrop. Both
        // ends of the click count: a text selection dragged out of a field must not close it.
        let pressedOutside = false;
        const press = (event: PointerEvent) => {
            pressedOutside = event.target === dialog;
        };
        const release = (event: MouseEvent) => {
            if (pressedOutside && event.target === dialog) {
                onClose();
            }
        };
        dialog.addEventListener('pointerdown', press);
        dialog.addEventListener('click', release);
        return () => {
            dialog.removeEventListener('pointerdown', press);
            dialog.removeEventListener('click', release);
        };
    }, [closeOnBackdrop, onClose]);

    const submit = (event: FormEvent) => {
        event.preventDefault();
        // A dialog opened from a form, as a settings category, submits itself alone.
        event.stopPropagation();
        onSubmit?.();
    };

    const content = (
        <>
            <div className="flex items-start gap-3.5 px-5 pt-5">
                <h2 id={titleId} className="text-[17px] leading-snug font-semibold tracking-snug text-ink">
                    {title}
                </h2>
            </div>
            <div className="flex min-h-0 flex-col gap-4 overflow-y-auto px-5 pt-2.5 pb-5 text-body text-ink-2">
                {children}
            </div>
            <div className="flex flex-wrap justify-end gap-2 rounded-b-dialog border-t border-line bg-bg-subtle px-5 py-3.5 max-md:[&>button]:flex-1">
                {footer}
            </div>
        </>
    );

    return (
        <dialog
            ref={ref}
            role={role}
            aria-labelledby={titleId}
            className={cn(
                'mx-auto mt-24 mb-auto max-h-[calc(100dvh-8rem)] w-[calc(100%-2rem)] max-w-dialog flex-col overflow-clip rounded-dialog border border-line bg-surface p-0 text-ink shadow-lg open:flex open:animate-rise max-md:mt-16',
                'backdrop:bg-overlay backdrop:animate-fade',
                className,
            )}
            onCancel={(event) => {
                event.preventDefault();
                if (dismissible) {
                    onClose();
                }
            }}
        >
            {onSubmit ? (
                <form className="flex min-h-0 flex-col" onSubmit={submit} noValidate>
                    {content}
                </form>
            ) : (
                content
            )}
        </dialog>
    );
}
