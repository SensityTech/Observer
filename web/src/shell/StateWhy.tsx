import { useRouterState } from '@tanstack/react-router';

import { Chip } from '../components/Chip';
import { useAlerts } from '../diagnostics/alerts';
import { crashNow } from '../diagnostics/crash';
import { crashWords } from '../diagnostics/words';
import { useI18n } from '../i18n/I18nProvider';
import { useServerStatus } from '../server/context';
import { isTroubled } from '../server/state';
import { CrashLink, RestartIn, whyText } from '../server/Why';

/**
 * Under the state on every page, while the server is down, stuck or starting again after a failure:
 * why, when it starts again, and the way to the crash. The Overview tells a troubled state in a card
 * of its own.
 */
export function StateWhy() {
    const { t } = useI18n();
    const { status } = useServerStatus();
    const crash = crashNow(useAlerts(), status);
    const overview = useRouterState({ select: ({ location }) => location.pathname === '/' });
    const shown =
        status !== null &&
        ((isTroubled(status.state) && !overview) ||
            (status.state === 'starting' && status.cause?.kind === 'recovery'))
            ? status
            : null;
    const words = crash?.crash == null ? null : crashWords(t, crash.kind, crash.crash);

    return (
        <div
            className={
                shown === null
                    ? 'sr-only'
                    : 'flex min-w-0 basis-full flex-wrap items-center gap-x-4 gap-y-1 border-t border-line pt-2 pr-1.5 text-ui text-ink-2 max-md:pr-2'
            }
        >
            {/* Here before it has anything to say, so that a screen reader hears what it says. */}
            <output className="min-w-0 [overflow-wrap:anywhere]">
                {shown !== null && (
                    <>
                        {words !== null && (
                            <Chip tone={words.tone} icon={words.icon} className="mr-1.5">
                                {words.chip}
                            </Chip>
                        )}
                        {whyText(t, shown, crash)}
                    </>
                )}
            </output>
            {shown !== null && shown.restartAt !== null && <RestartIn at={shown.restartAt} />}
            {shown !== null && crash !== null && <CrashLink crash={crash} className="md:ml-auto" />}
        </div>
    );
}
