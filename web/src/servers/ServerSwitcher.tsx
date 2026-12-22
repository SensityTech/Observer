import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect } from 'react';

import { meQuery } from '../api/auth';
import { nodeLinkQuery, nodesQuery } from '../api/nodes';
import { serversQuery } from '../api/servers';
import { SelectField } from '../components/SelectField';
import { useI18n } from '../i18n/I18nProvider';
import { leavePage } from '../lib/leaving';
import { DEFAULT_SERVER, setCurrentPlace, useCurrentPlace, type Place } from './current';
import { resolvePlace, useNodes } from './places';

/** What holds on every place, kept as another one shows: the account, and the lists of places. */
const KEPT = new Set<unknown>([
    meQuery.queryKey[0],
    serversQuery.queryKey[0],
    nodesQuery.queryKey[0],
    nodeLinkQuery.queryKey[0],
]);

/** This Observer's own servers, in the node switcher: a node's id is never empty. */
const HERE = '';

/**
 * Shows another place: what the panel read of the previous one is dropped, and the shell's pages,
 * mounted again for this one, read it once. A reset would have the pages still mounted read it
 * first, and those requests be cut short as they go.
 */
export const useShowPlace = () => {
    const client = useQueryClient();
    return useCallback(
        (place: Place) => {
            setCurrentPlace(place);
            // The lists alone: a server's setup, under `servers` too, reads the host it runs on.
            client.removeQueries({
                predicate: (query) => !(query.queryKey.length === 1 && KEPT.has(query.queryKey[0])),
            });
        },
        [client],
    );
};

/** Shows a server of this Observer. */
export const useShowServer = () => {
    const show = useShowPlace();
    return useCallback((id: string) => show({ node: null, server: id }), [show]);
};

/**
 * The place the panel shows, chosen at the top of the rail: a node, on a hub that has one, then
 * one of its servers once there is more than one.
 */
export function ServerSwitcher() {
    const { t, locale } = useI18n();
    const place = useCurrentPlace();
    const show = useShowPlace();
    const list = useQuery(serversQuery);
    const nodes = useNodes();
    const servers = list.data?.servers ?? [];

    // A server or a node removed, the hub turned off, or a server the account holds nothing on:
    // back to the first it may see.
    const resolved = resolvePlace(place, list.data, nodes);
    useEffect(() => {
        if (resolved.node !== place.node || resolved.server !== place.server) {
            show(resolved);
        }
    }, [resolved, place, show]);

    // A node that never paired has no server to show.
    const paired = nodes?.nodes.filter((node) => node.servers.length > 0) ?? [];
    const shown =
        place.node === null ? servers : (paired.find((node) => node.id === place.node)?.servers ?? []);
    if (paired.length === 0 && servers.length < 2) {
        return null;
    }
    const firstHere = servers[0]?.id ?? DEFAULT_SERVER;
    return (
        <div className="server-switch flex flex-col gap-2">
            {paired.length > 0 && (
                <SelectField
                    label={t.shell.nodeSwitch}
                    value={place.node ?? HERE}
                    choices={[
                        // An account that holds nothing on this Observer's servers has none to choose.
                        ...(servers.length === 0 ? [] : [{ value: HERE, label: t.shell.thisObserver }]),
                        ...paired.map((node) => ({
                            value: node.id,
                            label:
                                node.state === 'online'
                                    ? node.name
                                    : t.shell.nodeAway(
                                          node.name,
                                          t.settings.nodes.states[node.state].toLocaleLowerCase(locale),
                                      ),
                        })),
                    ]}
                    onChange={(id) => {
                        const node = paired.find((each) => each.id === id);
                        leavePage(() =>
                            show(
                                node === undefined
                                    ? { node: null, server: firstHere }
                                    : { node: node.id, server: node.servers[0]?.id ?? DEFAULT_SERVER },
                            ),
                        );
                    }}
                />
            )}
            {shown.length > 1 && (
                <SelectField
                    label={t.shell.serverSwitch}
                    value={place.server}
                    choices={shown.map((server) => ({
                        value: server.id,
                        label: server.state === null ? t.shell.serverIdle(server.name) : server.name,
                    }))}
                    onChange={(id) => leavePage(() => show({ node: place.node, server: id }))}
                />
            )}
        </div>
    );
}
