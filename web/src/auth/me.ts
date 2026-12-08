import { useQuery } from '@tanstack/react-query';
import { createContext, use, useMemo } from 'react';

import { meQuery } from '../api/auth';
import type { Me } from '../api/generated/Me';
import type { NodeList } from '../api/generated/NodeList';
import { Permission } from '../api/generated/Permission';
import type { ServerList } from '../api/generated/ServerList';
import { nodesQuery } from '../api/nodes';
import { serversQuery } from '../api/servers';
import { useCurrentPlace, type Place } from '../servers/current';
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
 * The account as the place shown sees it: what it holds on that server, a role limited to other
 * servers giving nothing, or what the hub vouches for on a node's. Until the list says, what it
 * holds everywhere.
 */
export const shownOn = (
    me: Me,
    place: Place,
    servers: ServerList | undefined,
    nodes: NodeList | null | undefined,
): Me => {
    const held =
        place.node === null
            ? servers?.servers.find((each) => each.id === place.server)?.permissions
            : nodes?.nodes
                  .find((each) => each.id === place.node)
                  ?.servers.find((each) => each.id === place.server)?.permissions;
    return held === undefined ? me : { ...me, permissions: held };
};

/** The signed-in account on the place shown, or null and undefined as its query has it. */
export const useShownAccount = () => {
    const { data: account } = useQuery(meQuery);
    const servers = useQuery({ ...serversQuery, enabled: Boolean(account) }).data;
    const place = useCurrentPlace();
    const nodes = useQuery({ ...nodesQuery, enabled: Boolean(account) && place.node !== null }).data;
    return useMemo(
        () => (account ? shownOn(account, place, servers, nodes) : account),
        [account, place, servers, nodes],
    );
};

/**
 * The page the account must go through before any other, as the API refuses the rest: a new
 * password, then two-factor authentication when the owner asks for it.
 */
export const pendingStep = (me: Me) => {
    if (me.mustChangePassword) {
        return '/password';
    }
    return me.mustSetUpTwoFactor ? '/two-factor' : null;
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
