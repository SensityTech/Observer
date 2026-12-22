import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { RotateCw } from 'lucide-react';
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
import { useDraft } from './draft';
import { SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLoading, SettingRow, SettingsGroup } from './Row';
import type { SettingId } from './catalog';

type Field = 'url' | 'apiKey' | 'apiSecret';
/** `moved` once the server has another address, which this page's policy does not know. */
type Outcome = { tone: 'success' | 'danger'; message: string; moved?: boolean };

/** The owner's LiveKit server, which the player views go through, and forgetting it. */
export function LiveKitSettings() {
    const { t } = useI18n();
    const words = t.settings.livekit;
    const settings = useQuery(livekitSettingsQuery);
    const on = settings.data !== null && settings.data !== undefined;
    // Above the form, which starts afresh once it is turned on or off.
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    return (
        <>
            <CategoryHead
                category="livekit"
                aside={
                    settings.data !== undefined ? (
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
            {settings.data !== undefined && (
                <>
                    {outcome !== null && (
                        <Notice tone={outcome.tone}>
                            {outcome.message}
                            {outcome.moved === true && (
                                <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-2">
                                    <span className="min-w-0 flex-1 basis-64">{words.reload}</span>
                                    <Button
                                        size="sm"
                                        icon={RotateCw}
                                        onClick={() => window.location.reload()}
                                    >
                                        {t.common.reload}
                                    </Button>
                                </div>
                            )}
                        </Notice>
                    )}
                    <SettingsForm>
                        <LiveKitForm key={on ? 'on' : 'off'} stored={settings.data} onOutcome={setOutcome} />
                    </SettingsForm>
                    {settings.data !== null && <Forget onForgotten={() => setOutcome(null)} />}
                </>
            )}
        </>
    );
}

type Draft = { url: string; key: string; secret: string | null };

/** The server as the form holds it. A secret left `null` stays as stored; a string replaces it. */
const drafted = (stored: Stored | null): Draft => ({
    url: stored?.url ?? '',
    key: stored?.apiKey ?? '',
    secret: stored === null ? '' : null,
});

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
    const { draft, setDraft, discard, kept } = useDraft(drafted(stored));
    const { url, key, secret } = draft;
    const [wrong, setWrong] = useState<{ field: Field; message: string } | null>(null);

    const save = useMutation({
        mutationFn: (sent: Draft) =>
            saveLiveKitSettings({
                url: sent.url.trim(),
                apiKey: sent.key.trim(),
                ...(sent.secret === null ? {} : { apiSecret: sent.secret.trim() }),
                ...(stored === null ? {} : { version: stored.version }),
            }),
        onMutate: () => {
            setOutcome(null);
            setWrong(null);
        },
        onSuccess: (saved, sent) => {
            client.setQueryData(livekitSettingsQuery.queryKey, saved);
            kept(sent, drafted(saved));
            void client.invalidateQueries({ queryKey: viewsStatusQuery.queryKey });
            setOutcome({
                tone: 'success',
                message: stored === null ? words.turnedOn : words.saved,
                moved: saved.url !== stored?.url,
            });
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
        save: () => save.mutate(draft),
        discard: () => {
            discard();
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
                            onChange={(typed) => setDraft({ url: typed })}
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
                            onChange={(typed) => setDraft({ key: typed })}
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
                            onChange={(typed) => setDraft({ secret: typed })}
                            error={errorOf('apiSecret')}
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
        </div>
    );
}

function Forget({ onForgotten }: { onForgotten: () => void }) {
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
                        onForgotten();
                        client.setQueryData(livekitSettingsQuery.queryKey, null);
                        void client.invalidateQueries({ queryKey: viewsStatusQuery.queryKey });
                    }}
                />
            )}
        </SettingsGroup>
    );
}
