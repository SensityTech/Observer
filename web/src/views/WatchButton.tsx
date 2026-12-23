import { useQuery } from '@tanstack/react-query';
import { MonitorPlay } from 'lucide-react';
import { useState } from 'react';
import { createPortal } from 'react-dom';

import { Permission } from '../api/generated/Permission';
import { viewsStatusQuery } from '../api/views';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { useOnNode } from '../servers/current';
import { ViewerDialog, type Watched } from './ViewerDialog';
import '../i18n/en/views';

/**
 * Whether the user may watch players now: their permission, the feature running and the owner's
 * LiveKit server set up. Never on a node's server: a view is a socket of its own, which the hub
 * does not pass on.
 */
export function useCanWatch() {
    const onNode = useOnNode();
    const allowed = allows(useMe(), Permission.PlayersWatch) && !onNode;
    const status = useQuery({ ...viewsStatusQuery, enabled: allowed });
    return allowed && status.data?.running === true && status.data.livekit;
}

type WatchButtonProps = {
    watched: Watched;
    size?: 'sm' | 'md';
    className?: string;
    /** Only the icon, named for assistive technology: for a row of a table. */
    iconOnly?: boolean;
};

/** Opens the view of a connected player. Nothing while the user may not watch, unless a view is open. */
export function WatchButton({ watched, size, className, iconOnly = false }: WatchButtonProps) {
    const { t } = useI18n();
    const canWatch = useCanWatch();
    const [open, setOpen] = useState(false);
    if (!canWatch && !open) {
        return null;
    }
    return (
        <>
            {iconOnly ? (
                <Button
                    tone="ghost"
                    size="icon-sm"
                    className={className}
                    aria-label={t.views.watchName(watched.name)}
                    title={t.views.watchName(watched.name)}
                    onClick={() => setOpen(true)}
                >
                    <MonitorPlay size={14} strokeWidth={1.5} aria-hidden="true" />
                </Button>
            ) : (
                <Button icon={MonitorPlay} size={size} className={className} onClick={() => setOpen(true)}>
                    {t.views.watch}
                </Button>
            )}
            {/* Under the page rather than the button: a table cell or a card would pass its text
                alignment and sizes on to the dialog. */}
            {open &&
                createPortal(
                    <ViewerDialog watched={watched} onClose={() => setOpen(false)} />,
                    document.body,
                )}
        </>
    );
}
