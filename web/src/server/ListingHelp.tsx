import { ChevronRight } from 'lucide-react';
import { useId, useState } from 'react';

import { useArtifacts } from '../artifacts/context';
import { CopyField } from '../components/CopyField';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useServerStatus } from './context';

/**
 * Whether a server list finding says the list could not reach the server, as cfx-server words it:
 * its other errors, such as a name it could not resolve, are this host's own way out.
 */
export const unreached = (detail: string | null) =>
    detail?.startsWith('Cfx failed to reach the server') ?? false;

/** The rules that let `port` in through Windows' firewall, one for TCP and one for UDP. */
export const firewallRules = (port: number) =>
    (['TCP', 'UDP'] as const)
        .map(
            (protocol) =>
                `New-NetFirewallRule -DisplayName "Game server ${port} ${protocol}" -Direction Inbound -Protocol ${protocol} -LocalPort ${port} -Action Allow`,
        )
        .join('; ');

/**
 * What keeps Cfx.re's server list from reaching the server, folded under its alert: the firewall,
 * the router, then the address the list is given. On Windows, the rules to copy into an
 * administrator's PowerShell: Observer never changes the firewall itself.
 */
export function ListingHelp() {
    const { t } = useI18n();
    const words = t.alerts.listing;
    const id = useId();
    const [open, setOpen] = useState(false);
    const { status } = useServerStatus();
    const { status: builds } = useArtifacts();
    const port = status?.port ?? null;
    const shown = port === null ? null : String(port);
    return (
        <div className="mt-1.5 flex flex-col items-start gap-2">
            <button
                type="button"
                aria-expanded={open}
                aria-controls={id}
                className="flex items-center gap-1 rounded-xs text-meta font-medium text-ink-2 hover:text-ink max-md:min-h-11"
                onClick={() => setOpen((was) => !was)}
            >
                <ChevronRight
                    size={12}
                    strokeWidth={2}
                    className={cn('transition-transform motion-reduce:transition-none', open && 'rotate-90')}
                    aria-hidden="true"
                />
                {words.show}
            </button>
            {open && (
                <div id={id} className="flex w-full flex-col gap-3">
                    <ol className="flex list-decimal flex-col gap-1.5 pl-5 text-small text-pretty text-ink-2">
                        <li>{words.firewall(shown)}</li>
                        <li>{words.router(shown)}</li>
                        <li>{words.override}</li>
                    </ol>
                    {port !== null && builds?.platform === 'windows' && (
                        <div className="flex flex-col gap-1.5">
                            <p className="text-small text-ink-2">{words.windows}</p>
                            <CopyField label={words.rule} value={firewallRules(port)} wrapped />
                        </div>
                    )}
                </div>
            )}
        </div>
    );
}
