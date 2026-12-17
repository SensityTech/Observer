import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { ApiError } from '../api/client';
import type { LiveKitSettings as Stored } from '../api/generated/LiveKitSettings';
import { livekitSettingsQuery, removeLiveKitSettings, saveLiveKitSettings } from '../api/livekit';
import { viewsStatusQuery } from '../api/views';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { stringParam } from '../i18n/params';
import { Confirm } from '../users/UserDialogs';
import { CredentialSecret, CredentialText } from './Credentials';
import { SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLoading, SettingRow, SettingsGroup } from './Row';
import type { SettingId } from './catalog';

type Field = 'url' | 'apiKey' | 'apiSecret';
type Outcome = { tone: 'success' | 'danger'; message: string };

/** The owner's LiveKit server, which the player views go through, and forgetting it. */
export function LiveKitSettings() {
    const { t } = useI18n();
    const words = t.settings.livekit;
    const settings = useQuery(livekitSettingsQuery);
    const on = settings.data !== null && settings.data !== undefined;
    // Above the form, which starts afresh from each version saved.
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    return (
        <>
            <CategoryHead
                category="livekit"
                aside={
                    settings.isSuccess ? (
                        <Chip tone={on ? 'success' : 'neutral'}>{on ? words.on : words.off}</Chip>
                    ) : undefined
                }
            />
            {settings.isPending && <CategoryLoading />}
            {settings.isError && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.isSuccess && (
                <>
                    {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
                    <SettingsForm>
                        <LiveKitForm
                            key={settings.data?.version ?? 0}
                            stored={settings.data}
                            onOutcome={setOutcome}
                        />
                    </SettingsForm>
                    {settings.data !== null && <Forget />}
                </>
            )}
        </>
    );
}

function LiveKitForm({
    stored,
    onOutcome: setOutcome,
}: {
    stored: Stored | null;
    onOutcome: (outcome: Outcome | null) => void;
}) {
    const { t, format } = useI18n();
    const words = t.settings.livekit;
    const client = useQueryClient();
    const [url, setUrl] = useState(stored?.url ?? '');
    const [key, setKey] = useState(stored?.apiKey ?? '');
    const [secret, setSecret] = useState<string | null>(stored === null ? '' : null);
    const [wrong, setWrong] = useState<{ field: Field; message: string } | null>(null);

    const save = useMutation({
        mutationFn: () =>
            saveLiveKitSettings({
                url: url.trim(),
                apiKey: key.trim(),
                ...(secret === null ? {} : { apiSecret: secret.trim() }),
                ...(stored === null ? {} : { version: stored.version }),
            }),
        onMutate: () => {
            setOutcome(null);
            setWrong(null);
        },
        onSuccess: (saved) => {
            client.setQueryData(livekitSettingsQuery.queryKey, saved);
            void client.invalidateQueries({ queryKey: viewsStatusQuery.queryKey });
            setOutcome({ tone: 'success', message: stored === null ? words.turnedOn : words.saved });
        },
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'invalid_livekit_settings') {
                setWrong({
                    field: stringParam(error.params, 'field') as Field,
                    message: errorMessage(t, error),
                });
            } else {
                setOutcome({ tone: 'danger', message: errorMessage(t, error) });
            }
        },
    });

    const changed: SettingId[] = [
        ...(url !== (stored?.url ?? '') ? (['livekitUrl'] as const) : []),
        ...(key !== (stored?.apiKey ?? '') ? (['livekitKey'] as const) : []),
        ...((secret ?? '') !== '' ? (['livekitSecret'] as const) : []),
    ];
    useSection({
        changed,
        pending: save.isPending,
        save: () => save.mutate(),
        discard: () => {
            setUrl(stored?.url ?? '');
            setKey(stored?.apiKey ?? '');
            setSecret(stored === null ? '' : null);
            setWrong(null);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    const errorOf = (field: Field) => (wrong?.field === field ? wrong.message : null);

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {stored === null && (
                <SettingsGroup title={words.steps.title}>
                    <ol className="flex list-decimal flex-col gap-2 py-4 pr-5 pl-10 text-small text-ink-2 max-md:pr-4">
                        <li>{words.steps.server}</li>
                        <li>{words.steps.key}</li>
                        <li>{words.steps.form}</li>
                    </ol>
                </SettingsGroup>
            )}
            <SettingsGroup
                title={words.server}
                aside={
                    stored !== null ? (
                        <span className="text-meta text-ink-3">
                            {words.savedAt(format.timestamp(stored.updatedAt, { seconds: false }))}
                        </span>
                    ) : undefined
                }
            >
                <SettingRow id="livekitUrl" field changed={changed.includes('livekitUrl')}>
                    {(ids) => (
                        <CredentialText
                            id={ids.control}
                            about={ids.about}
                            value={url}
                            onChange={setUrl}
                            error={errorOf('url')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="livekitKey" field changed={changed.includes('livekitKey')}>
                    {(ids) => (
                        <CredentialText
                            id={ids.control}
                            about={ids.about}
                            value={key}
                            onChange={setKey}
                            error={errorOf('apiKey')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="livekitSecret" field changed={changed.includes('livekitSecret')}>
                    {(ids) => (
                        <CredentialSecret
                            id={ids.control}
                            about={ids.about}
                            name={words.secretName}
                            value={secret}
                            onChange={setSecret}
                            error={errorOf('apiSecret')}
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
        </div>
    );
}

function Forget() {
    const { t } = useI18n();
    const words = t.settings.livekit.forget;
    const client = useQueryClient();
    const [asked, setAsked] = useState(false);
    return (
        <SettingsGroup title={words.title}>
            <SettingRow id="livekitOff">
                {() => (
                    <Button className="self-start text-danger-ink" onClick={() => setAsked(true)}>
                        {words.button}
                    </Button>
                )}
            </SettingRow>
            {asked && (
                <Confirm
                    title={words.confirmTitle}
                    body={words.confirmBody}
                    submit={words.submit}
                    tone="danger"
                    onClose={() => setAsked(false)}
                    action={async () => {
                        await removeLiveKitSettings();
                        setAsked(false);
                        client.setQueryData(livekitSettingsQuery.queryKey, null);
                        void client.invalidateQueries({ queryKey: viewsStatusQuery.queryKey });
                    }}
                />
            )}
        </SettingsGroup>
    );
}
