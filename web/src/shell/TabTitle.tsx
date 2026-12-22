import { useRouterState } from '@tanstack/react-router';
import { useEffect } from 'react';

import { useAlerts } from '../diagnostics/alerts';
import { crashNow } from '../diagnostics/crash';
import { useI18n } from '../i18n/I18nProvider';
import { useServerStatus } from '../server/context';
import { pageName } from './nav';

/**
 * Names the browser's tab after the page and the server, or after what happened to the server until
 * it runs again: it shows from another tab.
 */
export function TabTitle() {
    const { t } = useI18n();
    const { status, name } = useServerStatus();
    const crash = crashNow(useAlerts(), status);
    const path = useRouterState({ select: ({ location }) => location.pathname });
    const down = status?.state === 'crashed' || status?.state === 'crashLoop';
    let first = pageName(t, path);
    if (status?.state === 'hung' || crash?.kind === 'hang' || (down && status.cause?.kind === 'hang')) {
        first = t.alerts.hang;
    } else if (down || crash !== null) {
        first = t.alerts.crash;
    }
    const server = name ?? t.app.name;
    const title = first === undefined ? server : `${first} · ${server}`;

    useEffect(() => {
        document.title = title;
        // The pages outside the shell, as the sign-in page, go by the panel's name.
        return () => {
            document.title = t.app.name;
        };
    }, [title, t]);
    return null;
}
