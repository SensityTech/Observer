import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { KeyRound } from 'lucide-react';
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
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { stringParam } from '../i18n/params';
import { cn } from '../lib/cn';
import { fold } from '../lib/fold';
import { Confirm } from '../users/UserDialogs';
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
    // Above the form, which starts afresh from each version saved.
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    return (
        <>
            <CategoryHead
                category="discord"
                aside={
                    settings.isSuccess ? (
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
            {settings.isSuccess && (
                <>
                    {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
                    <SettingsForm>
                        <DiscordForm
                            key={settings.data?.version ?? 0}
                            stored={settings.data}
                            onOutcome={setOutcome}
                        />
                    </SettingsForm>
                    {settings.data !== null && <Staff stored={settings.data} />}
                    {settings.data !== null && <TurnOff />}
                </>
            )}
        </>
    );
}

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
    const [clientId, setClientId] = useState(stored?.clientId ?? '');
    const [guildId, setGuildId] = useState(stored?.guildId ?? '');
    const [address, setAddress] = useState(stored?.panelAddress ?? window.location.origin);
    // `null` keeps the stored secret; a string replaces it.
    const [secret, setSecret] = useState<string | null>(stored === null ? '' : null);
    const [token, setToken] = useState<string | null>(stored === null ? '' : null);
    const [wrong, setWrong] = useState<{ field: Field; message: string } | null>(null);

    const save = useMutation({
        mutationFn: () =>
            saveDiscordSettings({
                clientId: clientId.trim(),
                guildId: guildId.trim(),
                panelAddress: address.trim(),
                ...(secret === null ? {} : { clientSecret: secret.trim() }),
                ...(token === null ? {} : { botToken: token.trim() }),
                ...(stored === null ? {} : { version: stored.version }),
            }),
        onMutate: () => {
            setOutcome(null);
            setWrong(null);
        },
        onSuccess: (saved) => {
            client.setQueryData(discordSettingsQuery.queryKey, saved);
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
        save: () => save.mutate(),
        discard: () => {
            setClientId(stored?.clientId ?? '');
            setGuildId(stored?.guildId ?? '');
            setAddress(stored?.panelAddress ?? window.location.origin);
            setSecret(stored === null ? '' : null);
            setToken(stored === null ? '' : null);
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
                        <Text
                            id={ids.control}
                            about={ids.about}
                            value={clientId}
                            onChange={setClientId}
                            error={errorOf('clientId')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordSecret" field changed={changed.includes('discordSecret')}>
                    {(ids) => (
                        <Secret
                            id={ids.control}
                            about={ids.about}
                            name={words.secretNames.clientSecret}
                            value={secret}
                            onChange={setSecret}
                            error={errorOf('clientSecret')}
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordBot" field changed={changed.includes('discordBot')}>
                    {(ids) => (
                        <Secret
                            id={ids.control}
                            about={ids.about}
                            name={words.secretNames.botToken}
                            value={token}
                            onChange={setToken}
                            error={errorOf('botToken')}
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordGuild" field changed={changed.includes('discordGuild')}>
                    {(ids) => (
                        <Text
                            id={ids.control}
                            about={ids.about}
                            value={guildId}
                            onChange={setGuildId}
                            error={errorOf('guildId')}
                            mono
                        />
                    )}
                </SettingRow>
                <SettingRow id="discordAddress" field changed={changed.includes('discordAddress')}>
                    {(ids) => (
                        <Text
                            id={ids.control}
                            about={ids.about}
                            value={address}
                            onChange={setAddress}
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

function Text({
    id,
    about,
    value,
    onChange,
    error,
    mono = false,
}: {
    id: string;
    about: string;
    value: string;
    onChange: (value: string) => void;
    error: string | null;
    mono?: boolean;
}) {
    return (
        <>
            <input
                id={id}
                className={cn(inputClass, mono && 'font-mono text-ui', error !== null && 'border-danger')}
                aria-describedby={error !== null ? `${about} ${id}-error` : about}
                aria-invalid={error !== null || undefined}
                autoComplete="off"
                spellCheck={false}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            />
            {error !== null && (
                <p id={`${id}-error`} className="text-meta text-danger-ink">
                    {error}
                </p>
            )}
        </>
    );
}

/** A secret Observer keeps: said saved, and replaced only when the owner types a new one. */
function Secret({
    id,
    about,
    name,
    value,
    onChange,
    error,
}: {
    id: string;
    about: string;
    name: string;
    value: string | null;
    onChange: (value: string | null) => void;
    error: string | null;
}) {
    const { t } = useI18n();
    const words = t.settings.discord;
    if (value === null) {
        return (
            <div className="flex flex-wrap items-center gap-2">
                <Chip icon={KeyRound}>{words.secretSaved}</Chip>
                <Button
                    id={id}
                    size="sm"
                    aria-label={words.replaceThe(name)}
                    aria-describedby={about}
                    onClick={() => onChange('')}
                >
                    {words.replace}
                </Button>
            </div>
        );
    }
    return (
        <>
            <input
                id={id}
                type="password"
                className={cn(inputClass, 'font-mono text-ui', error !== null && 'border-danger')}
                aria-describedby={error !== null ? `${about} ${id}-error` : about}
                aria-invalid={error !== null || undefined}
                autoComplete="new-password"
                spellCheck={false}
                value={value}
                onChange={(event) => onChange(event.target.value)}
            />
            {error !== null && (
                <p id={`${id}-error`} className="text-meta text-danger-ink">
                    {error}
                </p>
            )}
        </>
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

function TurnOff() {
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
                        client.setQueryData(discordSettingsQuery.queryKey, null);
                        void client.invalidateQueries({ queryKey: usersQuery.queryKey });
                        void client.invalidateQueries({ queryKey: ['discord'] });
                    }}
                />
            )}
        </SettingsGroup>
    );
}
