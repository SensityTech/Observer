import { Unplug } from 'lucide-react';

import { Notice } from '../components/Notice';
import { formatDateTime } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { useShownNode } from './places';

/**
 * Under the status card while the node shown cannot be reached through the hub: why, and that its
 * servers only show their last known state.
 */
export function NodeBanner() {
    const { t, locale } = useI18n();
    const words = t.shell.node;
    const node = useShownNode();
    if (node === null || node.state === 'online') {
        return null;
    }
    const [headline, about] =
        node.state === 'offline'
            ? [
                  words.offline(node.name),
                  node.since === null
                      ? words.offlineAbout
                      : `${words.lastSeen(formatDateTime(locale, new Date(node.since)))} ${words.offlineAbout}`,
              ]
            : node.state === 'outdated'
              ? [words.outdated(node.name), words.outdatedAbout(node.version)]
              : [words.unpaired(node.name), words.unpairedAbout];
    return (
        <div className="mt-3 max-md:mt-2">
            <Notice tone="warning" icon={Unplug} live={false}>
                <p>
                    <b className="font-semibold">{headline}</b> {about}
                </p>
            </Notice>
        </div>
    );
}
