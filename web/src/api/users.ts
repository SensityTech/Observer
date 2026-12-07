import { queryOptions } from '@tanstack/react-query';

import { formatPermissions } from '../auth/permissions';
import { getJson, send } from './client';
import type { AccountSession } from './generated/AccountSession';
import type { PermissionInfo } from './generated/PermissionInfo';
import type { Role } from './generated/Role';
import type { User } from './generated/User';

export const usersQuery = queryOptions({
    queryKey: ['users'],
    queryFn: ({ signal }) => getJson<User[]>('/users', signal),
});

/** The catalog only changes with Observer's version. */
export const permissionCatalogQuery = queryOptions({
    queryKey: ['permissions'],
    queryFn: ({ signal }) => getJson<PermissionInfo[]>('/permissions', signal),
    staleTime: Infinity,
});

export const sessionsQuery = queryOptions({
    queryKey: ['sessions'],
    queryFn: ({ signal }) => getJson<AccountSession[]>('/account/sessions', signal),
});

export const rolesQuery = queryOptions({
    queryKey: ['roles'],
    queryFn: ({ signal }) => getJson<Role[]>('/roles', signal),
});

/** `servers` null for every server. */
export const createRole = (name: string, permissions: bigint, servers: string[] | null) =>
    send<Role>('POST', '/roles', { name, permissions: formatPermissions(permissions), servers });

export const updateRole = (role: Role, name: string, permissions: bigint, servers: string[] | null) =>
    send<Role>('PATCH', `/roles/${role.id}`, {
        name,
        permissions: formatPermissions(permissions),
        servers,
        version: role.version,
    });

export const deleteRole = (role: Role) => send('DELETE', `/roles/${role.id}`);
