import { useQuery } from '@tanstack/react-query';

import { serversQuery } from '../api/servers';
import { CheckRow } from '../components/CheckRow';
import { FieldError } from '../components/Field';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';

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
    if (list === undefined || list.servers.length < 2) {
        return null;
    }
    const reach = value === null ? 'every' : 'some';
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

/** The servers' names, by id, to show a limited role or account by. */
export function useServerNames() {
    const name = useServerName();
    return (ids: readonly string[]) => ids.map(name).join(', ');
}
