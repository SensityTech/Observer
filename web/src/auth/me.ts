import { useQuery } from '@tanstack/react-query';
import { createContext, use, useMemo } from 'react';

import { meQuery } from '../api/auth';
import type { Me } from '../api/generated/Me';
import { Permission } from '../api/generated/Permission';
import type { ServerList } from '../api/generated/ServerList';
import { serversQuery } from '../api/servers';
import { useCurrentServer } from '../servers/current';
import { holds, parsePermissions } from './permissions';

/** The signed-in user, provided by the panel's shell to every page under it. */
export const MeContext = createContext<Me | null>(null);

export const useMe = () => {
    const me = use(MeContext);
    if (me === null) {
        throw new Error('useMe must be used under the signed-in shell');
    }
    return me;
};

/**
 * The account as the server shown sees it: what it holds there, a role limited to other servers
 * giving nothing. Until the list of servers says, what it holds everywhere.
 */
export const shownOn = (me: Me, servers: ServerList | undefined, server: string): Me => {
    const held = servers?.servers.find((each) => each.id === server)?.permissions;
    return held === undefined ? me : { ...me, permissions: held };
};

/** The signed-in account on the server shown, or null and undefined as its query has it. */
export const useShownAccount = () => {
    const { data: account } = useQuery(meQuery);
    const servers = useQuery({ ...serversQuery, enabled: Boolean(account) }).data;
    const server = useCurrentServer();
    return useMemo(() => (account ? shownOn(account, servers, server) : account), [account, servers, server]);
};

/** Whether the user holds a permission. The owner's set holds them all. */
export const allows = (me: Me, permission: bigint) => holds(parsePermissions(me.permissions), permission);

/**
 * The first page the user may open, for a landing that is not theirs. The settings open on the
 * first category the user may see, the accounts for a manager of users, their own at worst.
 */
export const landing = (me: Me) => {
    if (allows(me, Permission.DashboardView)) {
        return '/';
    }
    if (allows(me, Permission.UsersManage)) {
        return '/settings';
    }
    return allows(me, Permission.AuditView) ? '/audit' : '/settings';
};
