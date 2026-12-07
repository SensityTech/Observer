import { useRouterState } from '@tanstack/react-router';
import { createContext, use, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';

import type { LogAlert } from '../api/generated/LogAlert';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { useTopic } from '../live/context';
import { showNotification, useNotifyChoice } from '../notify/notify';
import type { LogsSearch } from './search';
import { channelName } from './words';

/** Alerts kept for the Logs page while the panel is open, newest first. */
const KEPT = 20;

type LogAlertsState = {
    recent: LogAlert[];
    /** Come since the Logs page last showed them. */
    unseen: number;
    seen: () => void;
    dismiss: () => void;
};

const LogAlertsContext = createContext<LogAlertsState>({
    recent: [],
    unseen: 0,
    seen: () => {},
    dismiss: () => {},
});

/** The Logs page's address that shows what an alert matched. */
export const alertSearch = (alert: LogAlert): LogsSearch => ({
    channel: alert.line.channel,
    search: alert.search === '' ? undefined : alert.search,
    level: alert.level === 'warning' || alert.level === 'error' ? alert.level : undefined,
});

/**
 * Follows the alerts of the log channels once for the whole shell: the rail counts them, the Logs
 * page lists them, and the browser notifications the account turned on tell them while the panel
 * is not in front.
 */
export function LogAlertsProvider({ children }: { children: ReactNode }) {
    const { t } = useI18n();
    const me = useMe();
    const notifies = useNotifyChoice(me.id);
    const onLogs = useRouterState({ select: (state) => state.location.pathname === '/logs' });
    const [recent, setRecent] = useState<LogAlert[]>([]);
    const [unseen, setUnseen] = useState(0);

    useTopic(
        'server.logs.alerts',
        {
            event: ({ alerts }) => {
                setRecent((current) => [...alerts.toReversed(), ...current].slice(0, KEPT));
                if (!onLogs || document.hidden) {
                    setUnseen((current) => current + alerts.length);
                }
                if (!notifies) {
                    return;
                }
                for (const alert of alerts) {
                    void showNotification(t.logs.alerts.notification(alert.name, alert.count), {
                        body: `${channelName(t, alert.line.channel)} · ${alert.line.text}`.slice(0, 180),
                        tag: `observer-log-alert-${String(alert.rule)}`,
                        icon: '/icon-192.png',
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

    const state = useMemo(() => ({ recent, unseen, seen, dismiss }), [recent, unseen, seen, dismiss]);
    return <LogAlertsContext value={state}>{children}</LogAlertsContext>;
}

export const useLogAlerts = () => use(LogAlertsContext);
