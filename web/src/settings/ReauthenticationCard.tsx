import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Timer } from 'lucide-react';
import { useRef, useState } from 'react';

import type { ReauthWindow } from '../api/generated/ReauthWindow';
import { changeReauthSettings, reauthSettingsQuery } from '../api/reauthentication';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { SelectField } from '../components/SelectField';
import { UnsavedGuard } from '../components/UnsavedGuard';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/users';

const WINDOWS: readonly ReauthWindow[] = ['tenMinutes', 'oneHour', 'eightHours', 'signIn'];

/** The owner chooses how long the password entered again keeps sensitive actions open. */
export function ReauthenticationCard({ id }: { id: string }) {
    const { t } = useI18n();
    const words = t.users.reauthentication;
    const queryClient = useQueryClient();
    const settings = useQuery(reauthSettingsQuery);
    const [draft, setDraft] = useState<ReauthWindow | null>(null);
    const [outcome, setOutcome] = useState<{ tone: 'success' | 'danger'; message: string } | null>(null);
    const [pending, setPending] = useState(false);
    const card = useRef<HTMLElement>(null);
    const stored = settings.data?.window;
    const chosen = draft ?? stored ?? 'tenMinutes';
    const dirty = stored !== undefined && chosen !== stored;
    const removes = chosen === 'tenMinutes' ? null : words.removes[chosen];

    const save = async () => {
        setPending(true);
        setOutcome(null);
        try {
            await changeReauthSettings({ window: chosen });
            queryClient.setQueryData(reauthSettingsQuery.queryKey, { window: chosen });
            setDraft(null);
            setOutcome({ tone: 'success', message: words.saved });
        } catch (error) {
            setOutcome({ tone: 'danger', message: errorMessage(t, error) });
        } finally {
            setPending(false);
        }
    };

    return (
        <section ref={card} id={id} className="card" aria-labelledby="users-reauthentication">
            <UnsavedGuard dirty={dirty} onSave={() => dirty && !pending && void save()} of={card} />
            <div className="card-head">
                <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                    <Timer size={14} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <h3 id="users-reauthentication" className="text-card text-ink">
                    {words.title}
                </h3>
            </div>
            <div className="flex flex-col gap-3 p-5 max-md:p-4">
                {outcome && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
                {settings.isError && (
                    <Notice tone="danger">
                        {words.loadFailed} {errorMessage(t, settings.error)}
                    </Notice>
                )}
                <p className="max-w-prose text-small text-ink-3">{words.about}</p>
                <div className="flex flex-wrap items-end gap-3 max-md:flex-col max-md:items-stretch">
                    <SelectField
                        label={words.label}
                        value={chosen}
                        choices={WINDOWS.map((window) => ({
                            value: window,
                            label:
                                window === 'tenMinutes'
                                    ? words.byDefault(words.windows[window])
                                    : words.windows[window],
                        }))}
                        onChange={(window) => {
                            setDraft(window);
                            setOutcome(null);
                        }}
                        className="w-full max-w-xs max-md:max-w-none"
                    />
                    <Button tone="ink" pending={pending} disabled={!dirty} onClick={() => void save()}>
                        {words.save}
                    </Button>
                </div>
                {removes !== null && <Notice tone="warning">{removes}</Notice>}
                <p className="max-w-prose text-small text-ink-3">{words.alwaysAsked}</p>
            </div>
        </section>
    );
}
