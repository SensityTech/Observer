import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';

import { ApiError, send } from '../api/client';
import type { CreatedUser } from '../api/generated/CreatedUser';
import type { TemporaryPassword } from '../api/generated/TemporaryPassword';
import type { User } from '../api/generated/User';
import { permissionCatalogQuery, rolesQuery, usersQuery } from '../api/users';
import { useMe } from '../auth/me';
import {
    countPermissions,
    formatPermissions,
    givable,
    grantable,
    parsePermissions,
} from '../auth/permissions';
import { usernameProblem, type Problem } from '../auth/validation';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Chip } from '../components/Chip';
import { CopyField } from '../components/CopyField';
import { DiscordMark } from '../components/DiscordMark';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage, problemMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { sameServers, ServersChoice } from '../servers/ServersChoice';
import { PermissionEditor } from './PermissionEditor';
import '../i18n/en/users';

type Close = { onClose: () => void };

/**
 * Refetches the users list after a refusal saying it is out of date: the account changed or went
 * since it was read. The next dialog opened from the list then starts from what is there now.
 */
function useRefreshWhenStale() {
    const queryClient = useQueryClient();
    return (error: unknown) => {
        if (error instanceof ApiError && (error.code === 'conflict' || error.code === 'not_found')) {
            void queryClient.invalidateQueries({ queryKey: usersQuery.queryKey });
        }
    };
}

/** The catalog the editor shows, or why it is missing. */
export function CatalogEditor({ value, onChange }: { value: bigint; onChange: (value: bigint) => void }) {
    const { t } = useI18n();
    const me = useMe();
    const catalog = useQuery(permissionCatalogQuery);

    if (catalog.isError) {
        return (
            <Notice tone="danger">
                {t.users.editor.loadFailed} {errorMessage(t, catalog.error)}
            </Notice>
        );
    }
    if (catalog.isPending) {
        return (
            <div className="flex flex-col gap-3" aria-busy="true">
                <span className="sr-only">{t.common.loading}</span>
                <span className="skeleton w-2/3" />
                <span className="skeleton w-1/2" />
            </div>
        );
    }
    return (
        <PermissionEditor
            catalog={catalog.data}
            value={value}
            onChange={onChange}
            grantable={grantable(me, catalog.data)}
        />
    );
}

export function CreateUserDialog({
    onClose,
    onCreated,
}: Close & { onCreated: (created: CreatedUser) => void }) {
    const { t } = useI18n();
    const [username, setUsername] = useState('');
    const [roles, setRoles] = useState<number[]>([]);
    const [permissions, setPermissions] = useState(0n);
    const [servers, setServers] = useState<string[] | null>(null);
    const [serversError, setServersError] = useState<string | null>(null);
    const [problem, setProblem] = useState<Problem | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const submit = async () => {
        const found = usernameProblem(username);
        setProblem(found);
        if (found || pending) {
            return;
        }
        if (servers !== null && servers.length === 0) {
            setServersError(t.users.serversChoice.choose);
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            onCreated(
                await send<CreatedUser>('POST', '/users', {
                    username,
                    permissions: formatPermissions(permissions),
                    servers,
                    roles,
                }),
            );
        } catch (error) {
            setPending(false);
            if (
                error instanceof ApiError &&
                (error.code === 'invalid_username' || error.code === 'name_taken')
            ) {
                setProblem({ code: error.code });
            } else {
                setFailure(errorMessage(t, error));
            }
        }
    };

    return (
        <Dialog
            title={t.users.create.title}
            onClose={onClose}
            onSubmit={submit}
            closeOnBackdrop={username === '' && permissions === 0n && servers === null && roles.length === 0}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={pending}>
                        {t.users.create.submit}
                    </Button>
                </>
            }
        >
            {failure && <Notice tone="danger">{failure}</Notice>}
            <TextField
                label={t.users.create.username}
                hint={t.users.create.usernameHint}
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                value={username}
                error={problem ? problemMessage(t, problem) : undefined}
                onChange={(event) => {
                    setUsername(event.target.value);
                    setProblem(null);
                }}
            />
            <RolesChoice
                legend={t.users.roles.caption}
                none={t.users.create.noRole}
                value={roles}
                onChange={setRoles}
            />
            <ServersChoice
                legend={t.users.editDialog.servers}
                hint={t.users.editDialog.serversHint}
                value={servers}
                error={serversError}
                onChange={(next) => {
                    setServers(next);
                    setServersError(null);
                }}
            />
            <CatalogEditor value={permissions} onChange={setPermissions} />
        </Dialog>
    );
}

export function EditUserDialog({ user, onClose, onSaved }: Close & { user: User; onSaved: () => void }) {
    const { t } = useI18n();
    const refreshWhenStale = useRefreshWhenStale();
    const [permissions, setPermissions] = useState(() => parsePermissions(user.ownPermissions));
    const [roles, setRoles] = useState<number[]>(user.roles);
    const [servers, setServers] = useState<string[] | null>(user.servers);
    const [serversError, setServersError] = useState<string | null>(null);
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const submit = async () => {
        if (pending) {
            return;
        }
        if (servers !== null && servers.length === 0) {
            setServersError(t.users.serversChoice.choose);
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            await send<User>('PATCH', `/users/${user.id}`, {
                permissions: formatPermissions(permissions),
                servers,
                roles,
                version: user.version,
            });
            onSaved();
        } catch (error) {
            setPending(false);
            setFailure(errorMessage(t, error));
            refreshWhenStale(error);
        }
    };

    return (
        <Dialog
            title={t.users.editDialog.title(user.username)}
            onClose={onClose}
            onSubmit={submit}
            closeOnBackdrop={
                permissions === parsePermissions(user.ownPermissions) &&
                sameServers(servers, user.servers) &&
                roles.length === user.roles.length &&
                roles.every((role) => user.roles.includes(role))
            }
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={pending}>
                        {t.users.editDialog.submit}
                    </Button>
                </>
            }
        >
            {failure && <Notice tone="danger">{failure}</Notice>}
            <HeldRoles user={user} value={roles} onChange={setRoles} />
            <ServersChoice
                legend={t.users.editDialog.servers}
                hint={t.users.editDialog.serversHint}
                value={servers}
                error={serversError}
                onChange={(next) => {
                    setServers(next);
                    setServersError(null);
                }}
            />
            <CatalogEditor value={permissions} onChange={setPermissions} />
            {user.discordId !== null && <Notice>{t.users.editDialog.discordAccount}</Notice>}
        </Dialog>
    );
}

/** The roles to give an account, to tick: an editor gives only those whose permissions they hold. */
function RolesChoice({
    legend,
    none,
    value,
    onChange,
}: {
    legend: string;
    /** Said in place of the list while no role exists. */
    none?: string;
    value: number[];
    onChange: (roles: number[]) => void;
}) {
    const { t } = useI18n();
    const me = useMe();
    const roles = useQuery(rolesQuery);
    if (roles.data === undefined) {
        return roles.isError ? <Notice tone="danger">{t.users.roles.loadFailed}</Notice> : null;
    }
    if (roles.data.length === 0) {
        return none === undefined ? null : <p className="text-small text-ink-3">{none}</p>;
    }
    return (
        <fieldset className="flex flex-col gap-1">
            <legend className="mb-2 text-ui font-medium text-ink">{legend}</legend>
            {roles.data.map((role) => {
                const mask = parsePermissions(role.permissions);
                const allowed = givable(me, mask) === mask;
                return (
                    <label
                        key={role.id}
                        className={cn(
                            'flex min-h-8 items-center gap-2.5 text-body text-ink max-md:min-h-11',
                            !allowed && 'text-ink-3',
                        )}
                    >
                        <Checkbox
                            checked={value.includes(role.id)}
                            disabled={!allowed}
                            onChange={(event) =>
                                onChange(
                                    event.target.checked
                                        ? [...value, role.id]
                                        : value.filter((each) => each !== role.id),
                                )
                            }
                        />
                        <span className="min-w-0 flex-1">{role.name}</span>
                        <span className="text-meta text-ink-3">
                            {t.users.permissionCount(countPermissions(mask))}
                        </span>
                    </label>
                );
            })}
        </fieldset>
    );
}

/** The roles an account holds: those Discord gives, read only, and those given here, to tick. */
function HeldRoles({
    user,
    value,
    onChange,
}: {
    user: User;
    value: number[];
    onChange: (roles: number[]) => void;
}) {
    const { t } = useI18n();
    const words = t.users.editDialog;
    const roles = useQuery(rolesQuery);
    if (!roles.isSuccess) {
        return null;
    }
    const fromDiscord = roles.data.filter((role) => user.discordRoles.includes(role.id));
    return (
        <>
            {user.discordId !== null && (
                <div className="flex flex-col gap-1.5">
                    <span className="text-ui font-medium text-ink">{words.discordRoles}</span>
                    <div className="flex flex-wrap items-center gap-1.5">
                        {fromDiscord.map((role) => (
                            <Chip key={role.id} tone="discord">
                                <DiscordMark size={12} />
                                {role.name}
                            </Chip>
                        ))}
                        {fromDiscord.length === 0 && (
                            <span className="text-small text-ink-3">{words.noRole}</span>
                        )}
                    </div>
                    <p className="text-meta text-ink-3">{words.discordRolesHint}</p>
                </div>
            )}
            <RolesChoice legend={words.rolesHere} value={value} onChange={onChange} />
        </>
    );
}

/** A confirmation that says what the action does, then runs it. */
export function Confirm({
    title,
    body,
    submit,
    tone,
    action,
    onClose,
    children,
    ready = true,
}: Close & {
    title: string;
    body: string;
    submit: string;
    tone: 'ink' | 'danger';
    action: () => Promise<void>;
    children?: ReactNode;
    ready?: boolean;
}) {
    const { t } = useI18n();
    const refreshWhenStale = useRefreshWhenStale();
    const [failure, setFailure] = useState<string | null>(null);
    const [pending, setPending] = useState(false);

    const run = async () => {
        if (pending || !ready) {
            return;
        }
        setPending(true);
        setFailure(null);
        try {
            await action();
        } catch (error) {
            setPending(false);
            setFailure(errorMessage(t, error));
            refreshWhenStale(error);
        }
    };

    return (
        <Dialog
            role="alertdialog"
            title={title}
            onClose={onClose}
            onSubmit={run}
            closeOnBackdrop={children === undefined}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone={tone} pending={pending} disabled={!ready}>
                        {submit}
                    </Button>
                </>
            }
        >
            {failure && <Notice tone="danger">{failure}</Notice>}
            <p>{body}</p>
            {children}
        </Dialog>
    );
}

export function ResetPasswordDialog({
    user,
    onClose,
    onReset,
}: Close & { user: User; onReset: (password: string) => void }) {
    const { t } = useI18n();
    return (
        <Confirm
            title={t.users.resetDialog.title(user.username)}
            body={t.users.resetDialog.body}
            submit={t.users.resetDialog.submit}
            tone="ink"
            onClose={onClose}
            action={async () => {
                const reset = await send<TemporaryPassword>('POST', `/users/${user.id}/reset-password`);
                onReset(reset.temporaryPassword);
            }}
        />
    );
}

export function RevokeSessionsDialog({
    user,
    onClose,
    onRevoked,
}: Close & { user: User; onRevoked: () => void }) {
    const { t } = useI18n();
    return (
        <Confirm
            title={t.users.revokeDialog.title(user.username)}
            body={t.users.revokeDialog.body}
            submit={t.users.revokeDialog.submit}
            tone="ink"
            onClose={onClose}
            action={async () => {
                await send('POST', `/users/${user.id}/revoke-sessions`);
                onRevoked();
            }}
        />
    );
}

/** Irreversible, so the name has to be typed before the button wakes up. */
export function DeleteUserDialog({
    user,
    onClose,
    onDeleted,
}: Close & { user: User; onDeleted: () => void }) {
    const { t } = useI18n();
    const [typed, setTyped] = useState('');
    return (
        <Confirm
            title={t.users.deleteDialog.title(user.username)}
            body={t.users.deleteDialog.body}
            submit={t.users.deleteDialog.submit}
            tone="danger"
            ready={typed === user.username}
            onClose={onClose}
            action={async () => {
                await send('DELETE', `/users/${user.id}`);
                onDeleted();
            }}
        >
            <TextField
                label={t.users.deleteDialog.confirm(user.username)}
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                inputClassName="font-mono text-ui"
                value={typed}
                onChange={(event) => setTyped(event.target.value)}
            />
        </Confirm>
    );
}

export function TemporaryPasswordDialog({
    title,
    password,
    onClose,
}: Close & {
    title: string;
    password: string;
}) {
    const { t } = useI18n();
    return (
        <Dialog
            title={title}
            onClose={onClose}
            closeOnBackdrop={false}
            footer={
                <Button tone="ink" onClick={onClose}>
                    {t.users.temporaryPassword.done}
                </Button>
            }
        >
            <p>{t.users.temporaryPassword.body}</p>
            <CopyField label={t.users.temporaryPassword.label} value={password} />
        </Dialog>
    );
}
