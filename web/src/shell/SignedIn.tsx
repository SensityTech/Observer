import { Fragment, useEffect, type ReactNode } from 'react';

import { AdmissionProvider } from '../admission/context';
import { MeContext, useShownAccount } from '../auth/me';
import { AlertsProvider } from '../diagnostics/alerts';
import { useRealtime } from '../live/context';
import { LogAlertsProvider } from '../logs/alerts';
import { ArtifactsProvider } from '../artifacts/context';
import { Notifier } from '../notify/Notifier';
import { ScheduleProvider } from '../schedule/context';
import { ServerStatusProvider } from '../server/context';
import { placeKey, useCurrentPlace } from '../servers/current';
import { NodesFeed } from '../servers/NodesFeed';
import { TabTitle } from './TabTitle';

/**
 * What every signed-in screen stands on, the panel's shell or a full-screen flow: the account, the
 * live socket, and FXServer's state, schedule, builds, alerts and admission as they change.
 */
export function SignedIn({ children }: { children: ReactNode }) {
    const me = useShownAccount();
    const live = useRealtime();
    const place = useCurrentPlace();

    // The socket lives as long as a signed-in screen: signing out unmounts it, and closes it.
    useEffect(() => {
        live.start();
        return () => live.stop();
    }, [live]);

    // Signed out: the route guard is already on its way to the sign-in page.
    if (!me) {
        return null;
    }
    return (
        <MeContext value={me}>
            <NodesFeed />
            {/* Mounted again for another place: nothing below keeps what the previous one showed. */}
            <Fragment key={placeKey(place)}>
                <ServerStatusProvider>
                    <ScheduleProvider>
                        <ArtifactsProvider>
                            <AlertsProvider>
                                <AdmissionProvider>
                                    <Notifier />
                                    <TabTitle />
                                    <LogAlertsProvider>{children}</LogAlertsProvider>
                                </AdmissionProvider>
                            </AlertsProvider>
                        </ArtifactsProvider>
                    </ScheduleProvider>
                </ServerStatusProvider>
            </Fragment>
        </MeContext>
    );
}
