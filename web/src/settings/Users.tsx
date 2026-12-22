import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
    Copy,
    Ellipsis,
    KeyRound,
    LogOut,
    Pencil,
    Plus,
    Shield,
    ShieldCheck,
    Trash2,
    UserPlus,
    Users,
} from 'lucide-react';
import { useState } from 'react';

import { discordRolesQuery, discordSettingsQuery } from '../api/discord';
import type { Role } from '../api/generated/Role';
import type { User } from '../api/generated/User';
import { rolesQuery, usersQuery } from '../api/users';
import { useMe } from '../auth/me';
import { canEdit, canManage, countPermissions, parsePermissions, permissionKeys } from '../auth/permissions';
import { Button, buttonVariants } from '../components/Button';
import { Chip } from '../components/Chip';
import { DiscordMark } from '../components/DiscordMark';
import { Menu, type MenuItem } from '../components/Menu';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useServerNames } from '../servers/ServersChoice';
import { RequirementCard } from '../twoFactor/RequirementCard';
import { anchorOf } from './catalog';
import { ReauthenticationCard } from './ReauthenticationCard';
import { CategoryHead } from './Row';
import { readyRoles } from '../users/readyRoles';
import { DeleteRoleDialog, DiscordRoleName, RoleDialog, type RoleStart } from '../users/RoleDialogs';
import {
    CreateUserDialog,
    DeleteUserDialog,
    EditUserDialog,
    ResetPasswordDialog,
    RevokeSessionsDialog,
    TemporaryPasswordDialog,
} from '../users/UserDialogs';
import '../i18n/en/users';

type Open =
    | { dialog: 'create' }
    | { dialog: 'role'; role: Role | null; from?: RoleStart }
    | { dialog: 'deleteRole'; role: Role }
    | { dialog: 'edit' | 'reset' | 'revoke' | 'delete'; user: User }
    | { dialog: 'password'; title: string; password: string };

/** The accounts and what each may do, for whoever manages users: what was the Users page. */
export function UsersSettings() {
    const { t } = useI18n();
    const queryClient = useQueryClient();
    const users = useQuery(usersQuery);
    const me = useMe();
    const [open, setOpen] = useState<Open | null>(null);
    const [done, setDone] = useState<string | null>(null);

    const close = () => setOpen(null);
    const changed = (message: string | null) => {
        setOpen(null);
        setDone(message);
        void queryClient.invalidateQueries({ queryKey: usersQuery.queryKey });
        void queryClient.invalidateQueries({ queryKey: rolesQuery.queryKey });
    };

    return (
        <>
            <CategoryHead
                category="users"
                aside={
                    <div className="flex flex-wrap gap-2 max-md:w-full max-md:[&>*]:flex-1">
                        <Button
                            icon={Plus}
                            onClick={() => {
                                setDone(null);
                                setOpen({ dialog: 'role', role: null });
                            }}
                        >
                            {t.users.roles.add}
                        </Button>
                        <Button
                            tone="ink"
                            icon={UserPlus}
                            onClick={() => {
                                setDone(null);
                                setOpen({ dialog: 'create' });
                            }}
                        >
                            {t.users.add}
                        </Button>
                    </div>
                }
            />

            {done && <Notice tone="success">{done}</Notice>}

            <RolesCard
                onEdit={(role) => {
                    setDone(null);
                    setOpen({ dialog: 'role', role });
                }}
                onStart={(from) => {
                    setDone(null);
                    setOpen({ dialog: 'role', role: null, from });
                }}
            />

            {me.isOwner && <RequirementCard id={anchorOf('twoFactorRequired')} />}

            {me.isOwner && <ReauthenticationCard id={anchorOf('reauthentication')} />}

            <section id={anchorOf('accounts')} className="card flex flex-col" aria-labelledby="users-title">
                <div className="card-head">
                    <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                        <Users size={14} strokeWidth={1.5} aria-hidden="true" />
                    </span>
                    <h3 id="users-title" className="text-card text-ink">
                        {t.users.caption}
                    </h3>
                </div>
                {users.isPending && (
                    <div className="flex flex-col gap-3 p-5" aria-busy="true">
                        <span className="sr-only">{t.common.loading}</span>
                        <span className="skeleton w-2/3" />
                        <span className="skeleton w-1/2" />
                    </div>
                )}
                {users.isError && (
                    <div className="p-5 max-md:p-4">
                        <Notice tone="danger">
                            {t.users.loadFailed} {errorMessage(t, users.error)}
                        </Notice>
                    </div>
                )}
                {users.data && (
                    <div className={table.scroll}>
                        <table className={table.table}>
                            <caption className="sr-only">{t.users.caption}</caption>
                            <thead>
                                <tr>
                                    <th scope="col" className={table.th}>
                                        {t.users.user}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.users.permissions}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.users.lastLogin}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {t.users.created}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        <span className="sr-only">{t.users.actions}</span>
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                {users.data.map((user) => (
                                    <UserRow
                                        key={user.id}
                                        user={user}
                                        onOpen={(dialog) => {
                                            setDone(null);
                                            setOpen({ dialog, user });
                                        }}
                                    />
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}
            </section>

            {open?.dialog === 'create' && (
                <CreateUserDialog
                    onClose={close}
                    onCreated={(created) => {
                        changed(null);
                        setOpen({
                            dialog: 'password',
                            title: t.users.temporaryPassword.created(created.user.username),
                            password: created.temporaryPassword,
                        });
                    }}
                />
            )}
            {open?.dialog === 'edit' && (
                <EditUserDialog
                    user={open.user}
                    onClose={close}
                    onSaved={() => changed(t.users.saved(open.user.username))}
                />
            )}
            {open?.dialog === 'reset' && (
                <ResetPasswordDialog
                    user={open.user}
                    onClose={close}
                    onReset={(password) => {
                        void queryClient.invalidateQueries({ queryKey: usersQuery.queryKey });
                        setOpen({
                            dialog: 'password',
                            title: t.users.temporaryPassword.reset(open.user.username),
                            password,
                        });
                    }}
                />
            )}
            {open?.dialog === 'revoke' && (
                <RevokeSessionsDialog
                    user={open.user}
                    onClose={close}
                    onRevoked={() => changed(t.users.revoked(open.user.username))}
                />
            )}
            {open?.dialog === 'delete' && (
                <DeleteUserDialog
                    user={open.user}
                    onClose={close}
                    onDeleted={() => changed(t.users.deleted(open.user.username))}
                />
            )}
            {open?.dialog === 'role' && (
                <RoleDialog
                    role={open.role}
                    from={open.from}
                    onClose={close}
                    onSaved={(saved) =>
                        changed(
                            open.role === null
                                ? t.users.roles.created(saved.name)
                                : t.users.roles.saved(saved.name),
                        )
                    }
                    onDelete={
                        open.role === null
                            ? undefined
                            : () => open.role !== null && setOpen({ dialog: 'deleteRole', role: open.role })
                    }
                />
            )}
            {open?.dialog === 'deleteRole' && (
                <DeleteRoleDialog
                    role={open.role}
                    onClose={close}
                    onDeleted={() => changed(t.users.roles.deleted(open.role.name))}
                />
            )}
            {open?.dialog === 'password' && (
                <TemporaryPasswordDialog title={open.title} password={open.password} onClose={close} />
            )}
        </>
    );
}

function UserRow({
    user,
    onOpen,
}: {
    user: User;
    onOpen: (dialog: 'edit' | 'reset' | 'revoke' | 'delete') => void;
}) {
    const { t, format } = useI18n();
    const me = useMe();
    const roles = useQuery(rolesQuery);
    const mask = parsePermissions(user.permissions);
    const names = permissionKeys(mask).map((key) => t.permissions[key].name);
    const held = (roles.data ?? []).filter(
        (role) => user.roles.includes(role.id) || user.discordRoles.includes(role.id),
    );
    const serverNames = useServerNames();
    const ownServers =
        user.servers !== null && parsePermissions(user.ownPermissions) !== 0n
            ? serverNames(user.servers)
            : null;

    const actions: MenuItem[] = [];
    if (canEdit(me, user)) {
        actions.push({ label: t.users.edit, icon: ShieldCheck, onSelect: () => onOpen('edit') });
    }
    if (canManage(me, user)) {
        if (user.discordId === null) {
            actions.push({ label: t.users.reset, icon: KeyRound, onSelect: () => onOpen('reset') });
        }
        actions.push(
            { label: t.users.revoke, icon: LogOut, onSelect: () => onOpen('revoke') },
            { label: t.users.delete, icon: Trash2, onSelect: () => onOpen('delete'), danger: true },
        );
    }

    return (
        <tr className={table.row}>
            <td className={table.td}>
                <span className="font-medium whitespace-nowrap text-ink">{user.username}</span>
                {(user.isOwner ||
                    user.id === me.id ||
                    user.mustChangePassword ||
                    user.twoFactor ||
                    user.discordId !== null) && (
                    <div className={table.sub}>
                        {user.isOwner && <Chip>{t.users.owner}</Chip>}
                        {user.discordId !== null && (
                            <Chip tone="discord">
                                <DiscordMark size={12} />
                                {t.users.discord}
                            </Chip>
                        )}
                        {user.id === me.id && <Chip>{t.users.you}</Chip>}
                        {user.mustChangePassword && (
                            <Chip tone="warning" icon={KeyRound}>
                                {t.users.temporary}
                            </Chip>
                        )}
                        {user.twoFactor && <Chip icon={ShieldCheck}>{t.users.twoFactorChip}</Chip>}
                    </div>
                )}
            </td>
            <td className={cn(table.td, 'min-w-56')}>
                {user.isOwner ? (
                    t.users.allPermissions
                ) : held.length > 0 ? (
                    <>
                        {held.map((role) => role.name).join(', ')}
                        <div className={cn(table.sub, 'block max-w-md')}>
                            {t.users.permissionCount(countPermissions(mask))}
                        </div>
                        {ownServers !== null && (
                            <div className={cn(table.sub, 'block max-w-md')}>
                                {t.users.ownOnServers(ownServers)}
                            </div>
                        )}
                    </>
                ) : (
                    <>
                        {t.users.permissionCount(countPermissions(mask))}
                        {names.length > 0 && (
                            <div className={cn(table.sub, 'block max-w-md')}>{names.join(', ')}</div>
                        )}
                        {ownServers !== null && (
                            <div className={cn(table.sub, 'block max-w-md')}>
                                {t.users.onServers(ownServers)}
                            </div>
                        )}
                    </>
                )}
            </td>
            <td className={cn(table.td, table.mono)}>
                {user.lastLoginAt === null ? (
                    <span className="font-sans text-ink-3">{t.users.never}</span>
                ) : (
                    format.timestamp(user.lastLoginAt, { seconds: false })
                )}
            </td>
            <td className={cn(table.td, table.mono)}>
                {format.timestamp(user.createdAt, { seconds: false })}
            </td>
            <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                {actions.length > 0 && (
                    <Menu
                        placement="below-end"
                        items={actions}
                        label={t.users.actionsFor(user.username)}
                        buttonClassName={buttonVariants({ tone: 'ghost', size: 'icon-sm' })}
                    >
                        <Ellipsis size={16} strokeWidth={1.5} aria-hidden="true" />
                    </Menu>
                )}
            </td>
        </tr>
    );
}

/** The roles: what each gives, which Discord roles give it, and how many accounts hold it. */
function RolesCard({
    onEdit,
    onStart,
}: {
    onEdit: (role: Role) => void;
    /** Opens a new role that starts from a ready-made one, or from a copy. */
    onStart: (from: RoleStart) => void;
}) {
    const { t } = useI18n();
    const words = t.users.roles;
    const me = useMe();
    const roles = useQuery(rolesQuery);
    const serverNames = useServerNames();
    const settings = useQuery({ ...discordSettingsQuery, enabled: me.isOwner });
    const linked = (roles.data ?? []).some((role) => role.discordLinks.length > 0);
    const discordRoles = useQuery({
        ...discordRolesQuery,
        enabled: me.isOwner && settings.data !== null && settings.data !== undefined && linked,
    });

    return (
        <section id={anchorOf('roles')} className="card flex flex-col" aria-labelledby="roles-title">
            <div className="card-head">
                <span className="grid size-6 place-items-center rounded-[6px] border border-line bg-surface-2 text-ink-2">
                    <Shield size={14} strokeWidth={1.5} aria-hidden="true" />
                </span>
                <h3 id="roles-title" className="text-card text-ink">
                    {words.caption}
                </h3>
                <p className="ml-auto text-meta text-ink-3 max-md:hidden">{words.about}</p>
            </div>
            {roles.isPending && (
                <div className="flex flex-col gap-3 p-5" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                    <span className="skeleton w-1/2" />
                </div>
            )}
            {roles.isError && (
                <div className="p-5 max-md:p-4">
                    <Notice tone="danger">
                        {words.loadFailed} {errorMessage(t, roles.error)}
                    </Notice>
                </div>
            )}
            {roles.isSuccess && roles.data.length === 0 && (
                <div className="flex flex-col gap-3 px-5 py-4 max-md:px-4">
                    <p className="text-small text-ink-3">{words.empty}</p>
                    <div className="flex flex-wrap gap-2">
                        {readyRoles.map((ready) => (
                            <Button key={ready} size="sm" icon={Plus} onClick={() => onStart(ready)}>
                                {words.start.ready[ready].name}
                            </Button>
                        ))}
                    </div>
                </div>
            )}
            {roles.isSuccess && roles.data.length > 0 && (
                <div className={table.scroll}>
                    <table className={table.table}>
                        <caption className="sr-only">{words.caption}</caption>
                        <thead>
                            <tr>
                                <th scope="col" className={table.th}>
                                    {words.role}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.permissions}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.fromDiscord}
                                </th>
                                <th scope="col" className={table.th}>
                                    {words.heldBy}
                                </th>
                                <th scope="col" className={table.th}>
                                    <span className="sr-only">{t.users.actions}</span>
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {roles.data.map((role) => {
                                const mask = parsePermissions(role.permissions);
                                const names = permissionKeys(mask).map((key) => t.permissions[key].name);
                                return (
                                    <tr key={role.id} className={table.row}>
                                        <td className={table.td}>
                                            <span className="font-medium text-ink">{role.name}</span>
                                            {role.servers !== null && (
                                                <div className={table.sub}>
                                                    {t.users.onServers(serverNames(role.servers))}
                                                </div>
                                            )}
                                        </td>
                                        <td className={table.td}>
                                            {t.users.permissionCount(countPermissions(mask))}
                                            {names.length > 0 && (
                                                <div
                                                    className={cn(table.sub, 'block w-48 truncate')}
                                                    title={names.join(', ')}
                                                >
                                                    {names.join(', ')}
                                                </div>
                                            )}
                                        </td>
                                        <td className={table.td}>
                                            {role.discordLinks.length === 0 ? (
                                                <span className="text-ink-3">{words.none}</span>
                                            ) : (
                                                <div className="flex flex-wrap gap-1.5">
                                                    {role.discordLinks.map((link) => (
                                                        <Chip key={link}>
                                                            <DiscordRoleName
                                                                id={link}
                                                                roles={discordRoles.data}
                                                            />
                                                        </Chip>
                                                    ))}
                                                </div>
                                            )}
                                        </td>
                                        <td className={cn(table.td, 'tabular-nums')}>
                                            {Number(role.holders)}
                                        </td>
                                        <td className={cn(table.td, 'w-[1%] text-right whitespace-nowrap')}>
                                            <Button
                                                tone="ghost"
                                                size="icon-sm"
                                                icon={Copy}
                                                aria-label={words.copyFor(role.name)}
                                                onClick={() => onStart(role.id)}
                                            />
                                            <Button
                                                tone="ghost"
                                                size="icon-sm"
                                                icon={Pencil}
                                                aria-label={words.editFor(role.name)}
                                                onClick={() => onEdit(role)}
                                            />
                                        </td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                </div>
            )}
        </section>
    );
}
