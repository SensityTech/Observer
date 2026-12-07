import { useEffect, useRef } from 'react';

import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { useArtifacts } from '../artifacts/context';
import { useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { useServerStatus } from '../server/context';
import { buildEvent, serverEvent, type NotifyEvent } from './events';
import { showNotification, useNotifyChoice } from './notify';

/**
 * Tells staff who asked for it, in this browser, what went wrong with FXServer while the panel was
 * not in front. Each event is weighed against the last status seen, not against nothing: a reload,
 * or a live link back after a cut, is not news.
 */
export function Notifier() {
    const me = useMe();
    const { t } = useI18n();
    const on = useNotifyChoice(me.id);
    const { status } = useServerStatus();
    const { status: builds } = useArtifacts();
    const server = useRef<ServerStatus | null>(null);
    const notice = useRef<ArtifactNotice | null | undefined>(undefined);

    useEffect(() => {
        const tell = (event: NotifyEvent | null) => {
            if (event !== null && on) {
                void showNotification(t.notify.titles[event.kind], {
                    body: t.notify.bodies[event.kind](event),
                    tag: event.tag,
                    icon: '/icon-192.png',
                });
            }
        };
        if (status !== null) {
            tell(serverEvent(server.current, status));
            server.current = status;
        }
        if (builds !== null) {
            tell(buildEvent(notice.current, builds.notice));
            notice.current = builds.notice;
        }
    }, [status, builds, on, t]);

    return null;
}
