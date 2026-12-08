import { useQuery } from '@tanstack/react-query';

import { nodesQuery } from '../api/nodes';
import { serversQuery } from '../api/servers';
import { CheckRow } from '../components/CheckRow';
import { FieldError } from '../components/Field';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/users';

/** Where permissions hold: every server, or the ones ticked. Shown once there is more than one. */
export function ServersChoice({
    legend,
    hint,
    value,
    error,
    onChange,
}: {
    legend: string;
    hint: string;
    value: string[] | null;
    error: string | null;
    onChange: (servers: string[] | null) => void;
}) {
    const { t } = useI18n();
    const list = useQuery(serversQuery).data;
    const nodes = usePairedNodes();
    if (list === undefined || list.servers.length + nodes.length < 2) {
        return null;
    }
    const reach = value === null ? 'every' : 'some';
    const tick = (entry: string, checked: boolean) =>
        onChange(checked ? [...(value ?? []), entry] : (value ?? []).filter((each) => each !== entry));
    const words = t.users.serversChoice;
    return (
        <fieldset className="flex flex-col gap-2">
            <legend className="mb-2 text-small font-medium text-ink">{legend}</legend>
            <Segmented
                label={legend}
                choices={['every', 'some'] as const}
                value={reach}
                words={t.users.serversChoice.reach}
                onChange={(choice) => onChange(choice === 'every' ? null : (value ?? []))}
                className="self-start"
            />
            {value !== null && (
                <div className="flex flex-col">
                    {nodes.length > 0 && (
                        <p className="pt-1 text-meta font-medium text-ink-3">{words.hubServers}</p>
                    )}
                    {list.servers.map((server) => (
                        <CheckRow
                            key={server.id}
                            label={server.name}
                            description={server.id}
                            checked={value.includes(server.id)}
                            onChange={(checked) => tick(server.id, checked)}
                        />
                    ))}
                    {nodes.map((node) => {
                        const every = `${node.id}/*`;
                        return (
                            <div key={node.id} className="flex flex-col">
                                <p className="pt-3 text-meta font-medium text-ink-3">
                                    {words.node(node.name)}
                                </p>
                                <CheckRow
                                    label={words.everyServerOf(node.name)}
                                    description={words.everyServerOfHint}
                                    checked={value.includes(every)}
                                    onChange={(checked) => tick(every, checked)}
                                />
                                {!value.includes(every) &&
                                    node.servers.map((server) => {
                                        const entry = `${node.id}/${server.id}`;
                                        return (
                                            <CheckRow
                                                key={entry}
                                                label={server.name}
                                                description={entry}
                                                checked={value.includes(entry)}
                                                onChange={(checked) => tick(entry, checked)}
                                            />
                                        );
                                    })}
                            </div>
                        );
                    })}
                </div>
            )}
            {error !== null && <FieldError>{error}</FieldError>}
            <p className="text-small text-ink-3">{hint}</p>
        </fieldset>
    );
}

/** Whether two choices name the same servers, whatever their order; `null` is every server. */
export const sameServers = (a: readonly string[] | null, b: readonly string[] | null) => {
    if (a === null || b === null) {
        return a === b;
    }
    const sorted = b.toSorted();
    return a.length === b.length && a.toSorted().every((id, index) => id === sorted[index]);
};

/** A server's name from its id; a removed server keeps its id. */
export function useServerName() {
    const servers = useQuery(serversQuery).data?.servers ?? [];
    return (id: string) => servers.find((server) => server.id === id)?.name ?? id;
}

/** The hub's paired nodes, none where the hub does not run. */
const usePairedNodes = () => useQuery(nodesQuery).data?.nodes.filter((node) => node.key !== null) ?? [];

/** The servers' names, by id, to show a limited role or account by; a node's as the hub names it. */
export function useServerNames() {
    const { t } = useI18n();
    const local = useServerName();
    const nodes = usePairedNodes();
    const name = (id: string) => {
        const [nodeId, serverId] = id.split('/');
        if (serverId === undefined) {
            return local(id);
        }
        const node = nodes.find((each) => each.id === nodeId);
        const nodeName = node?.name ?? nodeId ?? id;
        if (serverId === '*') {
            return t.users.serversChoice.everyServerOf(nodeName);
        }
        const serverName = node?.servers.find((server) => server.id === serverId)?.name ?? serverId;
        return t.users.serversChoice.onNode(nodeName, serverName);
    };
    return (ids: readonly string[]) => ids.map(name).join(', ');
}
