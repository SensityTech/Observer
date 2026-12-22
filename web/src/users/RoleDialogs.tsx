import { useQuery } from '@tanstack/react-query';
import { ChevronDown, X } from 'lucide-react';
import { useId, useState } from 'react';

import { ApiError } from '../api/client';
import { discordRolesQuery, discordSettingsQuery, linkDiscordRoles } from '../api/discord';
import type { DiscordRole } from '../api/generated/DiscordRole';
import type { Role } from '../api/generated/Role';
import { createRole, deleteRole, permissionCatalogQuery, rolesQuery, updateRole } from '../api/users';
import { useMe } from '../auth/me';
import { givable, parsePermissions } from '../auth/permissions';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { inputClass, TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { SelectField } from '../components/SelectField';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { sameServers, ServersChoice } from '../servers/ServersChoice';
import { readyPermissions, readyRoles, type ReadyRole } from './readyRoles';
import { CatalogEditor, Confirm } from './UserDialogs';
import '../i18n/en/users';

type Close = { onClose: () => void };

const BLANK = 'blank';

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

/** What a new role starts as: a ready-made one, or a copy of a role, by its ID. */
export type RoleStart = ReadyRole | number;

type Start = {
    label: string;
    about?: string;
    name: string;
    permissions: bigint;
    servers: string[] | null;
};

/** What a new role can start as, by the value of its choice. An editor starts with what they may give. */
function useStarts(): Map<string, Start> {
    const { t } = useI18n();
    const words = t.users.roles.start;
    const me = useMe();
    const catalog = useQuery(permissionCatalogQuery);
    const roles = useQuery(rolesQuery);
    return new Map([
        ...readyRoles.map((ready): [string, Start] => [
            ready,
            {
                label: words.ready[ready].name,
                ...words.ready[ready],
                permissions: givable(me, readyPermissions(ready, catalog.data ?? [])),
                servers: null,
            },
        ]),
        ...(roles.data ?? []).map((role): [string, Start] => [
            String(role.id),
            {
                label: words.copyOf(role.name),
                name: words.copyName(role.name),
                permissions: givable(me, parsePermissions(role.permissions)),
                servers: role.servers,
            },
        ]),
    ]);
}

/** Makes a role, or changes one: its name, its permissions and, for the owner, its Discord roles. */
export function RoleDialog({
    role,
    from,
    onClose,
    onSaved,
    onDelete,
}: Close & {
    role: Role | null;
    /** What a new role starts as; nothing ticked without it. */
    from?: RoleStart;
    onSaved: (saved: Role) => void;
    onDelete?: () => void;
}) {
    const { t } = useI18n();
    const words = t.users.roles.dialog;
    const me = useMe();
    const starts = useStarts();
    const [picked, setPicked] = useState(from === undefined ? BLANK : String(from));
    const start: Omit<Start, 'label'> =
        role === null
            ? (starts.get(picked) ?? { name: '', permissions: 0n, servers: null })
            : { name: role.name, permissions: parsePermissions(role.permissions), servers: role.servers };
    // What was changed since the start picked, which gives the rest.
    const [typed, setTyped] = useState<string | null>(null);
    const [ticked, setTicked] = useState<bigint | null>(null);
    const [limited, setLimited] = useState<{ servers: string[] | null } | null>(null);
    const [links, setLinks] = useState<string[]>(role?.discordLinks ?? []);
    const [nameError, setNameError] = useState<string | null>(null);
    const [serversError, setServersError] = useState<string | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);
    const name = typed ?? start.name;
    const permissions = ticked ?? start.permissions;
    const servers = limited === null ? start.servers : limited.servers;
    const untouched =
        name === start.name &&
        permissions === start.permissions &&
        sameLinks(links, role?.discordLinks ?? []) &&
        sameServers(servers, start.servers);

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
            setServersError(t.users.serversChoice.choose);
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
            const code = error instanceof ApiError ? error.code : null;
            if (code === 'name_taken') {
                setNameError(words.nameTaken);
            } else if (code === 'invalid_role_name') {
                setNameError(errorMessage(t, error));
            } else {
                setFailure(errorMessage(t, error));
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
            {role === null && (
                <div className="flex flex-col gap-1.5">
                    <SelectField
                        className="max-w-sm"
                        label={t.users.roles.start.label}
                        value={starts.has(picked) ? picked : BLANK}
                        choices={[
                            { value: BLANK, label: t.users.roles.start.blank },
                            ...Array.from(starts, ([value, { label }]) => ({ value, label })),
                        ]}
                        onChange={(value) => {
                            setPicked(value);
                            setTicked(null);
                            setLimited(null);
                            setNameError(null);
                            setServersError(null);
                        }}
                    />
                    {start.about !== undefined && <p className="text-meta text-ink-3">{start.about}</p>}
                </div>
            )}
            <TextField
                label={words.name}
                hint={words.nameHint}
                autoComplete="off"
                maxLength={32}
                value={name}
                error={nameError ?? undefined}
                onChange={(event) => {
                    setTyped(event.target.value);
                    setNameError(null);
                }}
            />
            {me.isOwner && <DiscordLinks links={links} onChange={setLinks} />}
            <ServersChoice
                legend={words.servers}
                hint={words.serversHint}
                value={servers}
                error={serversError}
                onChange={(next) => {
                    setLimited({ servers: next });
                    setServersError(null);
                }}
            />
            <CatalogEditor value={permissions} onChange={setTicked} />
            {role !== null && role.holders > 0 && <Notice>{words.holders(Number(role.holders))}</Notice>}
        </Dialog>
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
