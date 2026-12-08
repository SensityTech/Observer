import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ShieldCheck } from 'lucide-react';
import { useId, useState } from 'react';

import { ApiError } from '../api/client';
import { requireTwoFactor, twoFactorSettingsQuery } from '../api/twoFactor';
import { useMe } from '../auth/me';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/users';

/** The owner asks every account with a password for two-factor authentication, or stops asking. */
export function RequirementCard({ id }: { id: string }) {
    const { t } = useI18n();
    const me = useMe();
    const queryClient = useQueryClient();
    const settings = useQuery(twoFactorSettingsQuery);
    const [outcome, setOutcome] = useState<{
        tone: 'success' | 'danger' | 'warning';
        message: string;
    } | null>(null);
    const [pending, setPending] = useState(false);
    const switchId = useId();
    const aboutId = useId();

    const change = async (required: boolean) => {
        setPending(true);
        setOutcome(null);
        try {
            await requireTwoFactor(required);
            queryClient.setQueryData(twoFactorSettingsQuery.queryKey, { required });
            setOutcome({ tone: 'success', message: required ? t.users.twoFactor.on : t.users.twoFactor.off });
        } catch (error) {
            const ownerFirst = error instanceof ApiError && error.code === 'two_factor_not_enabled';
            setOutcome(
                ownerFirst
                    ? { tone: 'warning', message: t.users.twoFactor.ownerFirst }
                    : { tone: 'danger', message: errorMessage(t, error) },
            );
        } finally {
            setPending(false);
        }
    };

    return (
        <section id={id} className="card" aria-labelledby="users-two-factor">
            <div className="card-head">
                <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                    <ShieldCheck size={14} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <h3 id="users-two-factor" className="text-card text-ink">
                    {t.users.twoFactor.title}
                </h3>
            </div>
            <div className="flex flex-col gap-3 p-5 max-md:p-4">
                {outcome && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
                {settings.isError && (
                    <Notice tone="danger">
                        {t.users.twoFactor.loadFailed} {errorMessage(t, settings.error)}
                    </Notice>
                )}
                <label htmlFor={switchId} className="flex items-start gap-3">
                    <Switch
                        id={switchId}
                        checked={settings.data?.required ?? false}
                        disabled={settings.data === undefined || pending}
                        aria-describedby={aboutId}
                        onChange={(event) => void change(event.target.checked)}
                    />
                    <span className="text-ui font-medium text-ink">{t.users.twoFactor.require}</span>
                </label>
                <p id={aboutId} className="max-w-prose text-small text-ink-3">
                    {t.users.twoFactor.about}
                </p>
                {!me.twoFactor && settings.data?.required === false && (
                    <p className="max-w-prose text-small text-ink-3">{t.users.twoFactor.ownerFirst}</p>
                )}
            </div>
        </section>
    );
}
