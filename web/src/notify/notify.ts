import { useSyncExternalStore } from 'react';

const WORKER = '/notify-worker.js';
const listeners = new Set<() => void>();

const key = (user: number) => `observer.notify.${user}`;

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    window.addEventListener('storage', listener);
    return () => {
        listeners.delete(listener);
        window.removeEventListener('storage', listener);
    };
};

const read = (user: number) => {
    try {
        return localStorage.getItem(key(user)) === 'on';
    } catch {
        return false;
    }
};

/** Whether the account asked for notifications in this browser; a change in another tab follows. */
export const useNotifyChoice = (user: number) => useSyncExternalStore(subscribe, () => read(user));

export const setNotifyChoice = (user: number, on: boolean) => {
    try {
        if (on) {
            localStorage.setItem(key(user), 'on');
        } else {
            localStorage.removeItem(key(user));
        }
    } catch {
        // A browser that keeps nothing keeps the choice for this page alone.
    }
    for (const listener of listeners) {
        listener();
    }
};

/** Why this browser shows no notification of the panel, whatever it is asked. */
export type Unavailable = 'unsupported' | 'insecure';

/** Browsers show notifications only to a page served over HTTPS, or from the machine itself. */
export const unavailable = (): Unavailable | null => {
    if (!window.isSecureContext) {
        return 'insecure';
    }
    return typeof Notification === 'undefined' ? 'unsupported' : null;
};

/**
 * The worker phones take notifications from, once it is active: a registration that is still
 * installing shows none.
 */
const worker = async () => {
    if (!('serviceWorker' in navigator)) {
        return null;
    }
    try {
        await navigator.serviceWorker.register(WORKER);
        return await navigator.serviceWorker.ready;
    } catch {
        return null;
    }
};

/**
 * Shows a notification while the panel is not in front, once the browser allows them: from the
 * page where the browser takes one, from the worker on a phone, which refuses the page's.
 */
export const showNotification = async (title: string, options: NotificationOptions) => {
    if (unavailable() !== null || Notification.permission !== 'granted') {
        return;
    }
    if (document.visibilityState === 'visible' && document.hasFocus()) {
        return;
    }
    try {
        const shown = new Notification(title, options);
        shown.addEventListener('click', () => {
            window.focus();
            shown.close();
        });
        return;
    } catch {
        // A phone: the worker shows it.
    }
    const registration = await worker();
    try {
        await registration?.showNotification(title, options);
    } catch {
        // Neither the page nor the worker may show one: nothing is lost but the notification.
    }
};

/** Asks the browser once someone turns notifications on; the worker is registered once allowed. */
export const askPermission = async (): Promise<NotificationPermission> => {
    if (Notification.permission !== 'default') {
        return Notification.permission;
    }
    const answer = await Notification.requestPermission();
    if (answer === 'granted') {
        await worker();
    }
    return answer;
};
