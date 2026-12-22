import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { ApiError } from '../api/client';
import {
    discordRolesQuery,
    discordSettingsQuery,
    removeDiscordSettings,
    saveDiscordSettings,
} from '../api/discord';
import type { DiscordSettings as Stored } from '../api/generated/DiscordSettings';
import { rolesQuery, usersQuery } from '../api/users';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { CopyField } from '../components/CopyField';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { stringParam } from '../i18n/params';
import { fold } from '../lib/fold';
import { Confirm } from '../users/UserDialogs';
import { CredentialSecret, CredentialText } from './Credentials';
import { useDraft } from './draft';
import { SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLoading, GroupNotice, SettingRow, SettingsGroup } from './Row';
import type { SettingId } from './catalog';
import '../i18n/en/users';

const CALLBACK = '/api/auth/discord/callback';

type Field = 'clientId' | 'guildId' | 'panelAddress' | 'clientSecret' | 'botToken';
type Outcome = { tone: 'success' | 'danger'; message: string };

/** Signing the staff in with Discord: the owner's application, who signs in, and turning it off. */
export function DiscordSettings() {
    const { t } = useI18n();
    const settings = useQuery(discordSettingsQuery);
    const on = settings.data !== null && settings.data !== undefined;
    // Above the form, which starts afresh once it is turned on or off.
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    return (
        <>
            <CategoryHead
                category="discord"
                aside={
                    settings.data !== undefined ? (
                        <Chip tone={on ? 'success' : 'neutral'}>
                            {on ? t.settings.discord.on : t.settings.discord.off}
                        </Chip>
                    ) : undefined
                }
            />
            {settings.isPending && <CategoryLoading />}
            {settings.isError && (
                <Notice tone="danger">
                    {t.settings.discord.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.data !== undefined && (
                <>
                    {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
                    <SettingsForm>
                        <DiscordForm key={on ? 'on' : 'off'} stored={settings.data} onOutcome={setOutcome} />
                    </SettingsForm>
                    {settings.data !== null && <Staff stored={settings.data} />}
                    {settings.data !== null && <TurnOff onOff={() => setOutcome(null)} />}
                </>
            )}
        </>
    );
}

type Draft = Record<'clientId' | 'guildId' | 'address', string> & Record<'secret' | 'token', string | null>;

/** The application as the form holds it. A secret left `null` stays as stored; a string replaces it. */
const drafted = (stored: Stored | null): Draft => ({
    clientId: stored?.clientId ?? '',
    guildId: stored?.guildId ?? '',
    address: stored?.panelAddress ?? window.location.origin,
    secret: stored === null ? '' : null,
    token: stored === null ? '' : null,
});

function DiscordForm({
    stored,
    onOutcome: setOutcome,
}: {
    stored: Stored | null;
    onOutcome: (outcome: Outcome | null) => void;
}) {
    const { t, format } = useI18n();
    const words = t.settings.discord;
    const client = useQueryClient();
    const { draft, setDraft, discard, kept } = useDraft(drafted(stored));
    const { clientId, guildId, address, secret, token } = draft;
    const [wrong, setWrong] = useState<{ field: Field; message: string } | null>(null);

    const save = useMutation({
        mutationFn: (sent: Draft) =>
            saveDiscordSettings({
                clientId: sent.clientId.trim(),
                guildId: sent.guildId.trim(),
                panelAddress: sent.address.trim(),
                ...(sent.secret === null ? {} : { clientSecret: sent.secret.trim() }),
                ...(sent.token === null ? {} : { botToken: sent.token.trim() }),
                ...(stored === null ? {} : { version: stored.version }),
            }),
        onMutate: () => {
            setOutcome(null);
            setWrong(null);
        },
        onSuccess: (saved, sent) => {
            client.setQueryData(discordSettingsQuery.queryKey, saved);
            kept(sent, drafted(saved));
            void client.invalidateQueries({ queryKey: discordRolesQuery.queryKey });
            setOutcome({ tone: 'success', message: stored === null ? words.turnedOn : words.saved });
        },
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'invalid_discord_settings') {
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
        ...(clientId !== (stored?.clientId ?? '') ? (['discordApplication'] as const) : []),
        ...((secret ?? '') !== '' ? (['discordSecret'] as const) : []),
        ...((token ?? '') !== '' ? (['discordBot'] as const) : []),
        ...(guildId !== (stored?.guildId ?? '') ? (['discordGuild'] as const) : []),
        ...(stored !== null && address !== stored.panelAddress ? (['discordAddress'] as const) : []),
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

    const redirect = `${(address.trim() || window.location.origin).replace(/\/+$/, '')}${CALLBACK}`;
    const failure = stored?.lastSync?.failure ?? null;
    const errorOf = (field: Field) => (wrong?.field === field ? wrong.message : null);

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {failure !== null && stored?.lastSync && (
                <Notice tone="warning">
                    {errorMessage(t, new ApiError(0, 'discord_unavailable', { reason: failure }))}{' '}
                    {words.failingSince(format.timestamp(stored.lastSync.at, { seconds: false }))}
                </Notice>
            )}
            {stored === null && (
                <SettingsGroup title={words.steps.title}>
                    <ol className="flex list-decimal flex-col gap-2 py-4 pr-5 pl-10 text-small text-ink-2 max-md:pr-4">
                        <li>{words.steps.application}</li>
                        <li>
                            {words.steps.redirect}{' '}
                            <code className="rounded-sm border border-line bg-surface-2 px-1.5 font-mono text-meta [overflow-wrap:anywhere]">
                                {fold(redirect)}
                            </code>
                        </li>
                        <li>{words.steps.bot}</li>
                        <li>{words.steps.form}</li>
                    </ol>
                </SettingsGroup>
            )}
            <SettingsGroup
                title={words.application}
                aside={
                    stored !== null ? (
                        <span className="text-meta text-ink-3">
                            {words.savedAt(format.timestamp(stored.updatedAt, { seconds: false }))}
                        </span>
                    ) : undefined
                }
            >
                {failure !== null && <GroupNotice>{words.keptMeanwhile}</GroupNotice>}
                <SettingRow id="discordApplication" field changed={changed.includes('discordApplication')}>
                    {(ids) => (
                        <CredentialText
                            id={ids.control}
                            about={ids.about}
                            value={clientId}
                            onChange={(typed) => setDraft({ clientId: typed })}
                            error={errorOf('clientId')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordSecret" field changed={changed.includes('discordSecret')}>
                    {(ids) => (
                        <CredentialSecret
                            id={ids.control}
                            about={ids.about}
                            name={words.secretNames.clientSecret}
                            value={secret}
                            onChange={(typed) => setDraft({ secret: typed })}
                            error={errorOf('clientSecret')}
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordBot" field changed={changed.includes('discordBot')}>
                    {(ids) => (
                        <CredentialSecret
                            id={ids.control}
                            about={ids.about}
                            name={words.secretNames.botToken}
                            value={token}
                            onChange={(typed) => setDraft({ token: typed })}
                            error={errorOf('botToken')}
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordGuild" field changed={changed.includes('discordGuild')}>
                    {(ids) => (
                        <CredentialText
                            id={ids.control}
                            about={ids.about}
                            value={guildId}
                            onChange={(typed) => setDraft({ guildId: typed })}
                            error={errorOf('guildId')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordAddress" field changed={changed.includes('discordAddress')}>
                    {(ids) => (
                        <CredentialText
                            id={ids.control}
                            about={ids.about}
                            value={address}
                            onChange={(typed) => setDraft({ address: typed })}
                            error={errorOf('panelAddress')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordRedirect" field>
                    {(ids) => <CopyField id={ids.control} value={redirect} />}
                </SettingRow>
            </SettingsGroup>
            {stored === null && changed.length === 0 && <Notice>{words.ownerKeeps}</Notice>}
        </div>
    );
}

/** The accounts made by a Discord sign-in, and the roles Discord gives each. */
function Staff({ stored }: { stored: Stored }) {
    const { t, format } = useI18n();
    const words = t.settings.discord;
    const users = useQuery(usersQuery);
    const roles = useQuery(rolesQuery);
    const staff = (users.data ?? []).filter((user) => user.discordId !== null);
    return (
        <SettingsGroup
            title={words.staff}
            aside={
                <span className="text-meta text-ink-3">
                    {stored.lastSync === null
                        ? words.readEvery
                        : words.readAt(format.timestamp(stored.lastSync.at, { seconds: false }))}
                </span>
            }
        >
            {users.isError && (
                <GroupNotice>
                    <Notice tone="danger">{errorMessage(t, users.error)}</Notice>
                </GroupNotice>
            )}
            {users.isSuccess && staff.length === 0 && (
                <p className="px-5 py-4 text-small text-ink-3 max-md:px-4">{words.noStaff}</p>
            )}
            <ul className="flex flex-col">
                {staff.map((user) => {
                    const held = (roles.data ?? []).filter((role) => user.discordRoles.includes(role.id));
                    return (
                        <li
                            key={user.id}
                            className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-line px-5 py-3 first:border-t-0 max-md:px-4"
                        >
                            <div className="flex min-w-0 flex-col">
                                <span className="font-medium text-ink">{user.username}</span>
                                <span className="text-small text-ink-3">
                                    {held.length > 0
                                        ? held.map((role) => role.name).join(', ')
                                        : words.noRole}
                                </span>
                            </div>
                            {held.length === 0 ? (
                                <Chip>{words.noAccess}</Chip>
                            ) : (
                                <span className="text-meta text-ink-3">
                                    {user.lastLoginAt === null
                                        ? t.users.never
                                        : format.timestamp(user.lastLoginAt, { seconds: false })}
                                </span>
                            )}
                        </li>
                    );
                })}
            </ul>
        </SettingsGroup>
    );
}

function TurnOff({ onOff }: { onOff: () => void }) {
    const { t } = useI18n();
    const words = t.settings.discord;
    const client = useQueryClient();
    const [asked, setAsked] = useState(false);
    return (
        <SettingsGroup title={words.turnOff.title}>
            <SettingRow id="discordOff">
                {() => (
                    <Button className="self-start text-danger-ink" onClick={() => setAsked(true)}>
                        {words.turnOff.button}
                    </Button>
                )}
            </SettingRow>
            {asked && (
                <Confirm
                    title={words.turnOff.confirmTitle}
                    body={words.turnOff.confirmBody}
                    submit={words.turnOff.submit}
                    tone="danger"
                    onClose={() => setAsked(false)}
                    action={async () => {
                        await removeDiscordSettings();
                        setAsked(false);
                        onOff();
                        client.setQueryData(discordSettingsQuery.queryKey, null);
                        void client.invalidateQueries({ queryKey: usersQuery.queryKey });
                        void client.invalidateQueries({ queryKey: ['discord'] });
                    }}
                />
            )}
        </SettingsGroup>
    );
}
