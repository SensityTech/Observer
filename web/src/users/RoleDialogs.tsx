import { useQuery } from '@tanstack/react-query';
import { ChevronDown, X } from 'lucide-react';
import { useId, useState } from 'react';

import { discordRolesQuery, discordSettingsQuery, linkDiscordRoles } from '../api/discord';
import type { DiscordRole } from '../api/generated/DiscordRole';
import type { Role } from '../api/generated/Role';
import { serversQuery } from '../api/servers';
import { createRole, deleteRole, updateRole } from '../api/users';
import { useMe } from '../auth/me';
import { parsePermissions } from '../auth/permissions';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { FieldError, inputClass, TextField } from '../components/Field';
import { CheckRow } from '../components/CheckRow';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { CatalogEditor, Confirm } from './UserDialogs';

type Close = { onClose: () => void };

/** A Discord role's colour, as Discord draws it; none reads as the page's grey. */
export const discordColor = (color: number) =>
    color === 0 ? 'var(--ink-3)' : `#${color.toString(16).padStart(6, '0')}`;

/** A role of the Discord server, as a dot of its colour and its name. */
export function DiscordRoleName({ id, roles }: { id: string; roles: readonly DiscordRole[] | undefined }) {
    const { t } = useI18n();
    const role = roles?.find((each) => each.id === id);
    return (
        <span className="inline-flex items-center gap-1.5">
            <span
                className="size-2 shrink-0 rounded-full"
                style={{ background: discordColor(role?.color ?? 0) }}
                aria-hidden="true"
            />
            {role?.name ?? t.users.roles.unknownLink(id)}
        </span>
    );
}

/** Makes a role, or changes one: its name, its permissions and, for the owner, its Discord roles. */
export function RoleDialog({
    role,
    onClose,
    onSaved,
    onDelete,
}: Close & { role: Role | null; onSaved: (saved: Role) => void; onDelete?: () => void }) {
    const { t } = useI18n();
    const words = t.users.roles.dialog;
    const me = useMe();
    const [name, setName] = useState(role?.name ?? '');
    const [permissions, setPermissions] = useState(() => parsePermissions(role?.permissions ?? '0'));
    const [links, setLinks] = useState<string[]>(role?.discordLinks ?? []);
    const [servers, setServers] = useState<string[] | null>(role?.servers ?? null);
    const [nameError, setNameError] = useState<string | null>(null);
    const [serversError, setServersError] = useState<string | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);
    const untouched =
        name === (role?.name ?? '') &&
        permissions === parsePermissions(role?.permissions ?? '0') &&
        sameLinks(links, role?.discordLinks ?? []) &&
        sameServers(servers, role?.servers ?? null);

    const submit = async () => {
        if (pending) {
            return;
        }
        const trimmed = name.trim();
        if (trimmed === '') {
            setNameError(t.validation.required);
            return;
        }
        if (servers !== null && servers.length === 0) {
            setServersError(words.chooseServer);
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            let saved = role === null ? await createRole(trimmed, permissions, servers) : role;
            if (
                role !== null &&
                (trimmed !== role.name ||
                    permissions !== parsePermissions(role.permissions) ||
                    !sameServers(servers, role.servers))
            ) {
                saved = await updateRole(role, trimmed, permissions, servers);
            }
            if (!sameLinks(links, saved.discordLinks)) {
                saved = await linkDiscordRoles(saved.id, links, saved.version);
            }
            onSaved(saved);
        } catch (error) {
            setPending(false);
            const message = errorMessage(t, error);
            if (message === t.errors.invalid_role_name || message === t.errors.name_taken) {
                setNameError(message);
            } else {
                setFailure(message);
            }
        }
    };

    return (
        <Dialog
            title={role === null ? words.createTitle : words.editTitle(role.name)}
            onClose={onClose}
            onSubmit={submit}
            closeOnBackdrop={untouched}
            footer={
                <>
                    {role !== null && onDelete !== undefined && (
                        <Button tone="ghost" className="mr-auto text-danger-ink" onClick={onDelete}>
                            {words.delete}
                        </Button>
                    )}
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={pending}>
                        {role === null ? words.create : words.save}
                    </Button>
                </>
            }
        >
            {failure && <Notice tone="danger">{failure}</Notice>}
            <TextField
                label={words.name}
                hint={words.nameHint}
                autoComplete="off"
                maxLength={32}
                value={name}
                error={nameError ?? undefined}
                onChange={(event) => {
                    setName(event.target.value);
                    setNameError(null);
                }}
            />
            {me.isOwner && <DiscordLinks links={links} onChange={setLinks} />}
            <ServersChoice
                value={servers}
                error={serversError}
                onChange={(next) => {
                    setServers(next);
                    setServersError(null);
                }}
            />
            <CatalogEditor value={permissions} onChange={setPermissions} />
            {role !== null && role.holders > 0 && <Notice>{words.holders(Number(role.holders))}</Notice>}
        </Dialog>
    );
}

const sameServers = (a: readonly string[] | null, b: readonly string[] | null) =>
    a === null || b === null ? a === b : sameLinks(a, b);

/** Where a role holds: every server, or the ones ticked. Shown once there is more than one. */
function ServersChoice({
    value,
    error,
    onChange,
}: {
    value: string[] | null;
    error: string | null;
    onChange: (servers: string[] | null) => void;
}) {
    const { t } = useI18n();
    const words = t.users.roles.dialog;
    const list = useQuery(serversQuery).data;
    if (list === undefined || list.servers.length < 2) {
        return null;
    }
    const reach = value === null ? 'every' : 'some';
    return (
        <fieldset className="flex flex-col gap-2">
            <legend className="mb-2 text-small font-medium text-ink">{words.servers}</legend>
            <Segmented
                label={words.servers}
                choices={['every', 'some'] as const}
                value={reach}
                words={words.reach}
                onChange={(choice) => onChange(choice === 'every' ? null : (value ?? []))}
                className="self-start"
            />
            {value !== null && (
                <div className="flex flex-col">
                    {list.servers.map((server) => (
                        <CheckRow
                            key={server.id}
                            label={server.name}
                            description={server.id}
                            checked={value.includes(server.id)}
                            onChange={(checked) =>
                                onChange(
                                    checked
                                        ? [...value, server.id]
                                        : value.filter((each) => each !== server.id),
                                )
                            }
                        />
                    ))}
                </div>
            )}
            {error !== null && <FieldError>{error}</FieldError>}
            <p className="text-small text-ink-3">{words.serversHint}</p>
        </fieldset>
    );
}

const sameLinks = (a: readonly string[], b: readonly string[]) => {
    const sorted = b.toSorted();
    return a.length === b.length && a.toSorted().every((id, index) => id === sorted[index]);
};

/** The Discord roles that give the role: chips to take away, and a list of the server's to add. */
function DiscordLinks({ links, onChange }: { links: string[]; onChange: (links: string[]) => void }) {
    const { t } = useI18n();
    const words = t.users.roles.dialog;
    const id = useId();
    const settings = useQuery(discordSettingsQuery);
    const configured = settings.data !== null && settings.data !== undefined;
    const roles = useQuery({ ...discordRolesQuery, enabled: configured });
    const offered = (roles.data ?? []).filter((role) => !role.managed && !links.includes(role.id));

    if (settings.isPending) {
        return null;
    }
    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={id} className="text-ui font-medium text-ink">
                {words.links}
            </label>
            {!configured && <p className="text-small text-ink-3">{words.linksOff}</p>}
            {configured && (
                <>
                    {links.length > 0 && (
                        <ul className="flex flex-wrap gap-1.5">
                            {links.map((link) => (
                                <li
                                    key={link}
                                    className="inline-flex h-7 items-center gap-1 rounded-pill border border-line bg-surface-2 pr-1 pl-2.5 text-small font-medium text-ink"
                                >
                                    <DiscordRoleName id={link} roles={roles.data} />
                                    <button
                                        type="button"
                                        className="inline-flex size-5 items-center justify-center rounded-full text-ink-3 hover:bg-hover hover:text-ink max-md:size-8"
                                        aria-label={words.removeLink(
                                            roles.data?.find((role) => role.id === link)?.name ?? link,
                                        )}
                                        onClick={() => onChange(links.filter((kept) => kept !== link))}
                                    >
                                        <X size={12} strokeWidth={2} aria-hidden="true" />
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                    {roles.isError && <Notice tone="warning">{errorMessage(t, roles.error)}</Notice>}
                    <div className="relative max-w-sm">
                        <select
                            id={id}
                            className={cn(inputClass, 'appearance-none pr-9')}
                            value=""
                            disabled={!roles.isSuccess || offered.length === 0}
                            onChange={(event) => {
                                if (event.target.value !== '') {
                                    onChange([...links, event.target.value]);
                                }
                            }}
                        >
                            <option value="">{roles.isPending ? t.common.loading : words.addLink}</option>
                            {offered.map((role) => (
                                <option key={role.id} value={role.id}>
                                    {role.everyone ? words.everyone : role.name}
                                </option>
                            ))}
                        </select>
                        <ChevronDown
                            size={16}
                            strokeWidth={1.5}
                            className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-ink-3"
                            aria-hidden="true"
                        />
                    </div>
                    <p className="text-meta text-ink-3">{words.linksHint}</p>
                </>
            )}
        </div>
    );
}

export function DeleteRoleDialog({
    role,
    onClose,
    onDeleted,
}: Close & { role: Role; onDeleted: () => void }) {
    const { t } = useI18n();
    const words = t.users.roles.deleteDialog;
    return (
        <Confirm
            title={words.title(role.name)}
            body={words.body(Number(role.holders))}
            submit={words.submit}
            tone="danger"
            onClose={onClose}
            action={async () => {
                await deleteRole(role);
                onDeleted();
            }}
        />
    );
}
