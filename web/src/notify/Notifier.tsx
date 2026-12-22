import { useQuery } from '@tanstack/react-query';
import { useCallback, useEffect, useRef } from 'react';

import type { ArtifactNotice } from '../api/generated/ArtifactNotice';
import type { BackupRunsPage } from '../api/generated/BackupRunsPage';
import type { LiveSample } from '../api/generated/LiveSample';
import { Permission } from '../api/generated/Permission';
import type { ServerStatus } from '../api/generated/ServerStatus';
import { useArtifacts } from '../artifacts/context';
import { allows, useMe } from '../auth/me';
import { latestBackupsQuery } from '../backups/trouble';
import { useI18n } from '../i18n/I18nProvider';
import { useTopic } from '../live/context';
import { useServerStatus } from '../server/context';
import { backupEvent, buildEvent, diskEvent, serverEvent, stateCopyEvent, type NotifyEvent } from './events';
import { showNotification, useNotifyChoice } from './notify';

/**
 * Tells staff who asked for it, in this browser, what went wrong with FXServer, its backups and the
 * disk while the panel was not in front. Each event is weighed against what was last seen, not
 * against nothing: a reload, or a live link back after a cut, is not news.
 */
export function Notifier() {
    const me = useMe();
    const { t } = useI18n();
    const on = useNotifyChoice(me.id);
    const { status } = useServerStatus();
    const { status: builds } = useArtifacts();
    const { data: backups } = useQuery({
        ...latestBackupsQuery,
        enabled: on && allows(me, Permission.BackupsView),
    });
    const server = useRef<ServerStatus | null>(null);
    const notice = useRef<ArtifactNotice | null | undefined>(undefined);
    const copies = useRef<BackupRunsPage | null>(null);
    const full = useRef<boolean | null>(null);

    const tell = useCallback(
        (event: NotifyEvent | null) => {
            if (event !== null && on) {
                const said = t.notify.bodies[event.kind](event);
                void showNotification(t.notify.titles[event.kind], {
                    body: event.problem === null ? said : `${said} ${t.backups.problems[event.problem]}`,
                    tag: event.tag,
                    icon: '/icon-192.png',
                });
            }
        },
        [on, t],
    );

    useEffect(() => {
        if (status !== null) {
            tell(serverEvent(server.current, status));
            server.current = status;
        }
        if (builds !== null) {
            tell(buildEvent(notice.current, builds.notice));
            notice.current = builds.notice;
        }
    }, [status, builds, tell]);

    useEffect(() => {
        if (backups !== undefined) {
            tell(backupEvent(copies.current, backups, Date.now()));
            tell(stateCopyEvent(copies.current, backups));
            copies.current = backups;
        }
    }, [backups, tell]);

    const weigh = (sample: LiveSample) => {
        const { event, full: now } = diskEvent(full.current, sample);
        full.current = now;
        tell(event);
    };
    useTopic(
        'metrics.live',
        {
            snapshot: ({ latest }) => {
                if (latest !== null) {
                    weigh(latest);
                }
            },
            event: weigh,
        },
        on && allows(me, Permission.DashboardView),
    );

    return null;
}
