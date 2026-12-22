import { useEffect, useRef } from 'react';

/**
 * The button a dialog keeps once what it sent is done: it takes the keyboard from the one that sent
 * it, which is gone.
 */
export function useDoneButton(done: boolean) {
    const button = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        if (done) {
            button.current?.focus();
        }
    }, [done]);
    return button;
}
