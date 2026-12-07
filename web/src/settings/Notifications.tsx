import { useState } from 'react';

import { useMe } from '../auth/me';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { useI18n } from '../i18n/I18nProvider';
import { askPermission, setNotifyChoice, unavailable, useNotifyChoice } from '../notify/notify';
import { SettingRow, SettingsGroup } from './Row';

/** The account's notifications in this browser: the choice, and the browser's own prompt behind it. */
export function NotificationsSetting() {
    const { t } = useI18n();
    const words = t.settings.notifications;
    const me = useMe();
    const chosen = useNotifyChoice(me.id);
    const [asking, setAsking] = useState(false);
    // Read again at each render: the owner may allow the site in the browser's settings meanwhile.
    const missing = unavailable();
    const blocked = missing ?? (Notification.permission === 'denied' ? 'denied' : null);
    const [refused, setRefused] = useState(false);

    return (
        <SettingsGroup title={words.group}>
            <SettingRow id="notifications" field>
                {(ids) => (
                    <>
                        <Switch
                            id={ids.control}
                            aria-describedby={ids.about}
                            checked={chosen && blocked === null}
                            disabled={missing !== null || asking}
                            onChange={(event) => {
                                const on = event.target.checked;
                                if (!on) {
                                    setNotifyChoice(me.id, false);
                                    return;
                                }
                                setAsking(true);
                                void askPermission()
                                    .then((answer) => {
                                        setNotifyChoice(me.id, answer === 'granted');
                                        setRefused(answer !== 'granted');
                                    })
                                    .finally(() => setAsking(false));
                            }}
                        />
                        {blocked !== null && (refused || missing !== null || chosen) && (
                            <Notice tone="warning">{words.blocked[blocked]}</Notice>
                        )}
                    </>
                )}
            </SettingRow>
        </SettingsGroup>
    );
}
