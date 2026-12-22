import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { Permission } from '../api/generated/Permission';
import { recordingsSettingsQuery, saveRecordingsSettings, type RecordingsSettings } from '../api/recordings';
import { allows, useMe } from '../auth/me';
import { FieldError, inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { SettingId } from './catalog';
import { useDraft } from './draft';
import { keyboardLeft, SettingsForm, useSection } from './Form';
import { CategoryLoading, Segmented, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

const MINUTES = ['1', '2', '3', '4', '5'] as const;
const KEEP_MIN = 10;
const KEEP_MAX = 1000;

/** The settings as the form holds them. */
const drafted = (settings: RecordingsSettings) => ({ ...settings, keep: String(settings.keep) });

/** How much a marked player's game keeps, how many recordings the server keeps, and whether the killer's view goes in. */
export function RecordingsSettingsCard() {
    const { t } = useI18n();
    const settings = useQuery(recordingsSettingsQuery);
    return (
        <>
            {settings.isPending && <CategoryLoading />}
            {settings.isError && (
                <Notice tone="danger">
                    {t.recordings.settings.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.data !== undefined && (
                <SettingsForm>
                    <RecordingsForm stored={settings.data} />
                </SettingsForm>
            )}
        </>
    );
}

function RecordingsForm({ stored }: { stored: RecordingsSettings }) {
    const { t, format } = useI18n();
    const words = t.recordings.settings;
    const me = useMe();
    const client = useQueryClient();
    const canManage = allows(me, Permission.SettingsManage);
    const { draft, setDraft, discard, kept } = useDraft(drafted(stored));
    const { minutes, keep, killer } = draft;
    const [tried, setTried] = useState(false);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const most = Number(keep);
    const keepWrong = !Number.isInteger(most) || most < KEEP_MIN || most > KEEP_MAX;
    const save = useMutation({
        mutationFn: (sent: ReturnType<typeof drafted>) =>
            saveRecordingsSettings({ ...sent, keep: Number(sent.keep) }),
        onMutate: () => setOutcome(null),
        onSuccess: (saved, sent) => {
            client.setQueryData(recordingsSettingsQuery.queryKey, saved);
            kept(sent, drafted(saved));
            setTried(false);
            if (keyboardLeft()) {
                setOutcome({ tone: 'success', message: words.saved });
            }
        },
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    const changed: SettingId[] = canManage
        ? [
              ...(minutes === stored.minutes ? [] : (['recordingsMinutes'] as const)),
              ...(keep === String(stored.keep) ? [] : (['recordingsKeep'] as const)),
              ...(killer === stored.killer ? [] : (['recordingsKiller'] as const)),
          ]
        : [];
    useSection({
        changed,
        pending: save.isPending,
        save: () => {
            setTried(true);
            if (!keepWrong) {
                save.mutate(draft);
            }
        },
        discard: () => {
            discard();
            setTried(false);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    return (
        <fieldset disabled={!canManage} className="flex min-w-0 flex-col gap-4">
            {!canManage && <Notice>{words.readOnly}</Notice>}
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={t.settings.items.switchRecordings.label}>
                <SettingRow id="recordingsMinutes" changed={changed.includes('recordingsMinutes')}>
                    {(ids) => (
                        <Segmented
                            ids={ids}
                            name="recordingsMinutes"
                            choices={MINUTES}
                            words={
                                Object.fromEntries(
                                    MINUTES.map((value) => [value, words.minutes(Number(value))]),
                                ) as Record<(typeof MINUTES)[number], string>
                            }
                            value={String(minutes) as (typeof MINUTES)[number]}
                            onChange={(value) => setDraft({ minutes: Number(value) })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="recordingsKeep" field changed={changed.includes('recordingsKeep')}>
                    {(ids) => (
                        <div className="flex flex-col gap-1.5">
                            <span className="inline-flex items-center gap-2">
                                <input
                                    id={ids.control}
                                    type="number"
                                    inputMode="numeric"
                                    min={KEEP_MIN}
                                    max={KEEP_MAX}
                                    className={cn(inputClass, 'w-28 font-mono')}
                                    aria-invalid={(tried && keepWrong) || undefined}
                                    aria-describedby={
                                        tried && keepWrong ? `${ids.control}-error ${ids.about}` : ids.about
                                    }
                                    value={keep}
                                    onChange={(event) => setDraft({ keep: event.target.value })}
                                />
                                <span className="text-small text-ink-3">{words.recordings}</span>
                            </span>
                            {tried && keepWrong && (
                                <FieldError id={`${ids.control}-error`}>
                                    {words.keepInvalid(format.number(KEEP_MIN), format.number(KEEP_MAX))}
                                </FieldError>
                            )}
                        </div>
                    )}
                </SettingRow>
                <SettingRow id="recordingsKiller" field changed={changed.includes('recordingsKiller')}>
                    {(ids) => (
                        <Switch
                            id={ids.control}
                            aria-describedby={ids.about}
                            checked={killer}
                            onChange={(event) => setDraft({ killer: event.target.checked })}
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
        </fieldset>
    );
}
