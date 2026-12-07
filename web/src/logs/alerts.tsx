import { useNavigate, useRouterState } from '@tanstack/react-router';
import { createContext, use, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';

import type { LogAlert } from '../api/generated/LogAlert';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { useTopic } from '../live/context';
import type { LogsSearch } from './search';
import { channelName } from './words';

/** Alerts kept for the Logs page while the panel is open, newest first. */
const KEPT = 20;
/** Where this browser keeps whether it shows the alerts as notifications. */
const NOTIFY_KEY = 'observer.logAlerts.notify';

type LogAlertsState = {
    recent: LogAlert[];
    /** Come since the Logs page last showed them. */
    unseen: number;
    seen: () => void;
    dismiss: () => void;
    /** This browser shows each alert as a notification, while the panel is open. */
    notifies: boolean;
    setNotifies: (on: boolean) => void;
};

const LogAlertsContext = createContext<LogAlertsState>({
    recent: [],
    unseen: 0,
    seen: () => {},
    dismiss: () => {},
    notifies: false,
    setNotifies: () => {},
});

/** Whether the browser can show notifications at all. */
export const canNotify = () => typeof window !== 'undefined' && 'Notification' in window;

const notifiesNow = () => {
    try {
        return (
            canNotify() && Notification.permission === 'granted' && localStorage.getItem(NOTIFY_KEY) === 'on'
        );
    } catch {
        return false;
    }
};

/** The Logs page's address that shows what an alert matched. */
export const alertSearch = (alert: LogAlert): LogsSearch => ({
    channel: alert.line.channel,
    search: alert.search === '' ? undefined : alert.search,
    level:
        alert.level === null || alert.level === 'info' || alert.level === 'success' ? undefined : alert.level,
});

/**
 * Follows the alerts of the log channels once for the whole shell: the rail counts them, the Logs
 * page lists them, and a browser that asked for it shows each as a notification.
 */
export function LogAlertsProvider({ children }: { children: ReactNode }) {
    const { t } = useI18n();
    const me = useMe();
    const navigate = useNavigate();
    const onLogs = useRouterState({ select: (state) => state.location.pathname === '/logs' });
    const [recent, setRecent] = useState<LogAlert[]>([]);
    const [unseen, setUnseen] = useState(0);
    const [notifies, setNotifiesState] = useState(notifiesNow);

    useTopic(
        'server.logs.alerts',
        {
            event: ({ alerts }) => {
                setRecent((current) => [...alerts.toReversed(), ...current].slice(0, KEPT));
                if (!onLogs || document.hidden) {
                    setUnseen((current) => current + alerts.length);
                }
                if (!notifiesNow() || (onLogs && !document.hidden)) {
                    return;
                }
                for (const alert of alerts) {
                    const notice = new Notification(t.logs.alerts.notification(alert.name, alert.count), {
                        body: `${channelName(t, alert.line.channel)} · ${alert.line.text}`.slice(0, 180),
                        tag: `observer-log-alert-${String(alert.rule)}`,
                    });
                    notice.addEventListener('click', () => {
                        window.focus();
                        void navigate({ to: '/logs', search: alertSearch(alert) });
                        notice.close();
                    });
                }
            },
            cleared: () => setRecent([]),
        },
        allows(me, Permission.LogsView),
    );

    const seen = useCallback(() => setUnseen(0), []);
    // Back on a tab that shows the Logs page, the alerts it lists are seen.
    useEffect(() => {
        if (!onLogs) {
            return;
        }
        const shown = () => {
            if (!document.hidden) {
                setUnseen(0);
            }
        };
        document.addEventListener('visibilitychange', shown);
        return () => document.removeEventListener('visibilitychange', shown);
    }, [onLogs]);
    const dismiss = useCallback(() => {
        setRecent([]);
        setUnseen(0);
    }, []);
    const setNotifies = useCallback((on: boolean) => {
        const keep = (value: boolean) => {
            try {
                localStorage.setItem(NOTIFY_KEY, value ? 'on' : 'off');
            } catch {
                // A browser that keeps nothing still notifies for as long as the page is open.
            }
            setNotifiesState(value);
        };
        if (!on || !canNotify()) {
            keep(false);
            return;
        }
        if (Notification.permission === 'granted') {
            keep(true);
            return;
        }
        void Notification.requestPermission().then((answer) => keep(answer === 'granted'));
    }, []);

    const state = useMemo(
        () => ({ recent, unseen, seen, dismiss, notifies, setNotifies }),
        [recent, unseen, seen, dismiss, notifies, setNotifies],
    );
    return <LogAlertsContext value={state}>{children}</LogAlertsContext>;
}

export const useLogAlerts = () => use(LogAlertsContext);
