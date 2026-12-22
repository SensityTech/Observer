import { Link } from '@tanstack/react-router';
import { ArrowRight } from 'lucide-react';
import type { ReactNode } from 'react';

import type { Alert } from '../api/generated/Alert';
import { Permission } from '../api/generated/Permission';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { allows, useMe } from '../auth/me';
import { crashOf } from '../diagnostics/crash';
import { crashWords } from '../diagnostics/words';
import type { Messages } from '../i18n/en';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { secondsUntil, useNow } from '../lib/useNow';
import { causeText } from './state';

/**
 * Why the server is in its state. What the record of `crash` tells comes first, as it says more than
 * how the process ended; a crash loop adds that nothing starts the server again.
 */
export const whyText = (t: Messages, status: ServerStatus, crash: Alert | null): ReactNode => {
    const cause = causeText(t, status);
    const record = crash?.crash ?? null;
    if (crash === null || record === null) {
        return cause;
    }
    const { sentence } = crashWords(t, crash.kind, record);
    if (status.state === 'starting') {
        return sentence;
    }
    if (crash.kind !== 'hang' && record.exception === null) {
        return cause;
    }
    return status.state === 'crashLoop' ? (
        <>
            {sentence}. {cause}
        </>
    ) : (
        sentence
    );
};

/** When Observer starts FXServer again after a failure, counted down. */
export function RestartIn({ at }: { at: string }) {
    const { t, format } = useI18n();
    const now = useNow();
    return (
        <span className="text-ink-3 tabular-nums">
            {t.server_state.restartIn(format.duration(secondsUntil(at, now)))}
        </span>
    );
}

/**
 * The way to a crash's record, open on what the console said just before for an account that sees
 * the console; nothing for one that may not open it.
 */
export function CrashLink({ crash, className }: { crash: Alert; className?: string }) {
    const { t } = useI18n();
    const me = useMe();
    const id = crashOf(crash);
    if (id === null || !allows(me, Permission.DiagnosticsView)) {
        return null;
    }
    return (
        <Link
            to="/diagnostics"
            search={{ crash: id }}
            className={cn(
                'inline-flex items-center gap-1.25 text-ui font-medium text-ink underline-offset-2 hover:underline max-md:min-h-11',
                className,
            )}
        >
            {t.alerts.see(crash.kind === 'hang' ? 'hang' : 'crash', allows(me, Permission.ConsoleView))}
            <ArrowRight size={14} strokeWidth={1.5} className="shrink-0" aria-hidden="true" />
        </Link>
    );
}
