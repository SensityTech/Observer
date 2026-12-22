import type { ReactNode } from 'react';

import { MAX_RESTART_MESSAGE } from '../api/schedule';
import { TextField } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';

/** Why a single restart happens, which Observer hands to the server's resources to show. */
export function ReasonField({
    value,
    onChange,
    beside,
}: {
    value: string;
    onChange: (value: string) => void;
    beside?: ReactNode;
}) {
    const { t } = useI18n();
    return (
        <TextField
            label={t.schedule.reason}
            labelAside={<span className="text-small text-ink-3">{t.common.optional}</span>}
            hint={t.schedule.reasonHint}
            autoComplete="off"
            maxLength={MAX_RESTART_MESSAGE}
            value={value}
            beside={beside}
            onChange={(event) => onChange(event.target.value)}
        />
    );
}
