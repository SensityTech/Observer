import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect } from 'react';

import { serversQuery } from '../api/servers';
import { SelectField } from '../components/SelectField';
import { useI18n } from '../i18n/I18nProvider';
import { DEFAULT_SERVER, setCurrentServer, useCurrentServer } from './current';

/** Shows another server: what the panel showed of the previous one is read again for this one. */
export const useShowServer = () => {
    const client = useQueryClient();
    return useCallback(
        (id: string) => {
            setCurrentServer(id);
            void client.resetQueries({
                predicate: (query) => query.queryKey[0] !== serversQuery.queryKey[0],
            });
        },
        [client],
    );
};

/** The server the panel shows, chosen at the top of the rail once there is more than one. */
export function ServerSwitcher() {
    const { t } = useI18n();
    const current = useCurrentServer();
    const show = useShowServer();
    const list = useQuery(serversQuery);
    const servers = list.data?.servers ?? [];
    const known = servers.some((server) => server.id === current);

    // A server removed, one the feature no longer runs or one the account holds nothing on: back to
    // the first it may see.
    const first = servers[0]?.id ?? DEFAULT_SERVER;
    useEffect(() => {
        if (list.isSuccess && !known && current !== first) {
            show(first);
        }
    }, [list.isSuccess, known, current, first, show]);

    if (servers.length < 2) {
        return null;
    }
    return (
        <SelectField
            className="server-switch"
            label={t.shell.serverSwitch}
            value={current}
            choices={servers.map((server) => ({
                value: server.id,
                label: server.state === null ? t.shell.serverIdle(server.name) : server.name,
            }))}
            onChange={show}
        />
    );
}
