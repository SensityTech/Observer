import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { X } from 'lucide-react';
import { useState, type KeyboardEvent } from 'react';

import type { LogsSettings as Settings } from '../api/generated/LogsSettings';
import type { LogsSettingsView } from '../api/generated/LogsSettingsView';
import { Permission } from '../api/generated/Permission';
import { logChannelsQuery, logsSettingsQuery, RETENTIONS, saveLogsSettings } from '../api/logs';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useDraft } from './draft';
import { SettingsForm, useSection } from './Form';
import { LogAlertRules } from './LogAlertRules';
import { LogChannels } from './LogChannels';
import { CategoryHead, CategoryLink, CategoryLoading, Segmented, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

/** A channel a resource can write to, as the API takes it. */
export const isResourceChannel = (name: string) => /^[a-z0-9][a-z0-9_-]{0,31}$/.test(name);

/** How long the log channels' lines are kept, and which of the resources' channels are private. */
export function LogsSettings() {
    const { t } = useI18n();
    const me = useMe();
    const settings = useQuery(logsSettingsQuery);
    return (
        <>
            <CategoryHead
                category="logs"
                aside={
                    allows(me, Permission.LogsView) ? (
                        <CategoryLink to="/logs">{t.settings.logs.openLogs}</CategoryLink>
                    ) : undefined
                }
            />
            {settings.isPending && <CategoryLoading />}
            {settings.isError && (
                <Notice tone="danger">
                    {t.settings.logs.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.data !== undefined && (
                <SettingsForm>
                    <LogsForm view={settings.data} />
                </SettingsForm>
            )}
        </>
    );
}

const sameList = (a: string[], b: string[]) =>
    a.length === b.length && a.every((name, index) => name === b[index]);

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function LogsForm({ view }: { view: LogsSettingsView }) {
    const stored = view.settings;
    const { t } = useI18n();
    const words = t.settings.logs;
    const me = useMe();
    const client = useQueryClient();
    const canManage = allows(me, Permission.SettingsManage);
    // Offered as they are typed: the channels the resources wrote to already.
    const known = useQuery({
        ...logChannelsQuery,
        enabled: allows(me, Permission.LogsView),
        refetchInterval: false,
    });
    const { draft, setDraft, discard, kept } = useDraft(stored);
    const { retentionDays: days, privateChannels: hidden, channels, alerts } = draft;
    const [typed, setTyped] = useState('');
    const [refused, setRefused] = useState(false);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const save = useMutation({
        mutationFn: (sent: Settings) => saveLogsSettings(sent),
        onMutate: () => setOutcome(null),
        onSuccess: (saved, sent) => {
            client.setQueryData(logsSettingsQuery.queryKey, { ...view, settings: saved });
            void client.invalidateQueries({ queryKey: logChannelsQuery.queryKey });
            kept(sent, saved);
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    const changedDays = days !== stored.retentionDays;
    const changedHidden = !sameList(hidden, stored.privateChannels);
    const changedChannels = !same(channels, stored.channels);
    const changedAlerts = !same(alerts, stored.alerts);
    useSection({
        changed: canManage
            ? [
                  ...(changedDays ? (['logsRetention'] as const) : []),
                  ...(changedHidden ? (['logsPrivate'] as const) : []),
                  ...(changedChannels ? (['logsChannels'] as const) : []),
                  ...(changedAlerts ? (['logsAlerts'] as const) : []),
              ]
            : [],
        pending: save.isPending,
        save: () => save.mutate(draft),
        discard: () => {
            discard();
            setTyped('');
            setRefused(false);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    const add = () => {
        const name = typed.trim().toLowerCase();
        if (name === '') {
            return;
        }
        if (!isResourceChannel(name)) {
            setRefused(true);
            return;
        }
        setRefused(false);
        setTyped('');
        if (!hidden.includes(name)) {
            setDraft({ privateChannels: [...hidden, name].toSorted() });
        }
    };
    const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
        if (event.key === 'Enter') {
            event.preventDefault();
            add();
        }
    };
    const offered = (known.data?.channels ?? []).filter(
        (channel) => !channel.observer && !hidden.includes(channel.name),
    );

    return (
        <fieldset disabled={!canManage} className="flex min-w-0 flex-col gap-4">
            {!canManage && <Notice>{words.readOnly}</Notice>}
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={t.settings.categories.logs.name}>
                <SettingRow id="logsRetention" changed={canManage && changedDays}>
                    {(ids) => (
                        <Segmented
                            ids={ids}
                            name="logsRetention"
                            choices={RETENTIONS.map(String)}
                            words={Object.fromEntries(
                                RETENTIONS.map((value) => [String(value), words.days(value)]),
                            )}
                            value={String(days)}
                            onChange={(value) => setDraft({ retentionDays: Number(value) })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="logsPrivate" field changed={canManage && changedHidden}>
                    {(ids) => (
                        <div className="flex w-full max-w-sm min-w-0 flex-col gap-2">
                            {hidden.length === 0 ? (
                                <p className="text-meta text-ink-3">{words.none}</p>
                            ) : (
                                <ul className="flex flex-wrap gap-1.5">
                                    {hidden.map((name) => (
                                        <li
                                            key={name}
                                            className="inline-flex h-7 items-center gap-1 rounded-pill border border-line bg-surface-2 pr-1 pl-2.5 text-small font-medium text-ink"
                                        >
                                            {name}
                                            <button
                                                type="button"
                                                className="inline-flex size-5 items-center justify-center rounded-full text-ink-3 hover:bg-hover hover:text-ink max-md:size-8"
                                                aria-label={words.remove(name)}
                                                onClick={() =>
                                                    setDraft({
                                                        privateChannels: hidden.filter(
                                                            (other) => other !== name,
                                                        ),
                                                    })
                                                }
                                            >
                                                <X size={12} strokeWidth={2} aria-hidden="true" />
                                            </button>
                                        </li>
                                    ))}
                                </ul>
                            )}
                            <div className="flex gap-2">
                                <input
                                    id={ids.control}
                                    className={cn(
                                        inputClass,
                                        'font-mono text-ui',
                                        refused && 'border-danger',
                                    )}
                                    aria-describedby={
                                        refused ? `${ids.about} ${ids.control}-refused` : ids.about
                                    }
                                    aria-invalid={refused || undefined}
                                    placeholder={words.addPlaceholder}
                                    list={`${ids.control}-known`}
                                    maxLength={32}
                                    autoComplete="off"
                                    spellCheck={false}
                                    value={typed}
                                    onChange={(event) => {
                                        setTyped(event.target.value);
                                        setRefused(false);
                                    }}
                                    onKeyDown={onKey}
                                />
                                <datalist id={`${ids.control}-known`}>
                                    {offered.map((channel) => (
                                        <option key={channel.name} value={channel.name}>
                                            {channel.name}
                                        </option>
                                    ))}
                                </datalist>
                                <Button type="button" tone="secondary" onClick={add}>
                                    {words.add}
                                </Button>
                            </div>
                            {refused && (
                                <p id={`${ids.control}-refused`} className="text-meta text-danger-ink">
                                    {words.invalid}
                                </p>
                            )}
                        </div>
                    )}
                </SettingRow>
                <SettingRow id="logsChannels" field changed={canManage && changedChannels}>
                    {(ids) => (
                        <LogChannels
                            ids={ids}
                            channels={channels}
                            roles={view.roles}
                            known={(known.data?.channels ?? []).map((channel) => channel.name)}
                            defaultDays={days}
                            onChange={(next) => setDraft({ channels: next })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="logsAlerts" changed={canManage && changedAlerts}>
                    {(ids) => (
                        <LogAlertRules
                            ids={ids}
                            rules={alerts}
                            known={(known.data?.channels ?? []).map((channel) => channel.name)}
                            onChange={(next) => setDraft({ alerts: next })}
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
        </fieldset>
    );
}
