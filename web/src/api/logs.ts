import { infiniteQueryOptions, queryOptions } from '@tanstack/react-query';

import { getJson, saveFile, send } from './client';
import type { LogChannels } from './generated/LogChannels';
import type { LogExportFormat } from './generated/LogExportFormat';
import type { LogLevel } from './generated/LogLevel';
import type { LogLine } from './generated/LogLine';
import type { LogPage } from './generated/LogPage';
import type { LogQuery } from './generated/LogQuery';
import type { LogSearch } from './generated/LogSearch';
import type { LogSearches } from './generated/LogSearches';
import type { LogsSettings } from './generated/LogsSettings';
import type { LogsSettingsView } from './generated/LogsSettingsView';
import type { SaveLogSearch } from './generated/SaveLogSearch';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('/logs');
const PAGE_SIZE = 100;

/** How long lines can be kept, in days, as the API takes it. */
export const RETENTIONS = [3, 7, 14, 30, 90, 180, 365, 730] as const;

/** How serious each level is, as the API weighs them. */
export const LEVEL_WEIGHT = { info: 0, success: 0, warning: 1, error: 2 } as const satisfies Record<
    LogLevel,
    number
>;

/** What the page asks for: none of the paging. */
export type LogFilter = Omit<LogQuery, 'before' | 'limit'>;

/** The filter as a query string, without the empty fields. */
export const logSearch = (query: LogQuery & { format?: LogExportFormat }) => {
    const search = new URLSearchParams();
    for (const [name, value] of Object.entries(query)) {
        if (value !== undefined && value !== '') {
            search.set(name, String(value));
        }
    }
    const text = search.toString();
    return text === '' ? '' : `?${text}`;
};

export const logsQuery = (filter: LogFilter) =>
    infiniteQueryOptions({
        queryKey: ['logs', 'lines', filter],
        queryFn: ({ pageParam, signal }) =>
            getJson<LogPage>(
                `${PATH()}${logSearch({ ...filter, before: pageParam, limit: PAGE_SIZE })}`,
                signal,
            ),
        initialPageParam: undefined as number | undefined,
        getNextPageParam: (page) => page.next ?? undefined,
    });

export const logChannelsQuery = queryOptions({
    queryKey: ['logs', 'channels'],
    queryFn: ({ signal }) => getJson<LogChannels>(`${PATH()}/channels`, signal),
    // The counts move with every line: read again now and then rather than on each one.
    refetchInterval: 30_000,
});

export const logsSettingsQuery = queryOptions({
    queryKey: ['logs', 'settings'],
    queryFn: ({ signal }) => getJson<LogsSettingsView>(`${PATH()}/settings`, signal),
});

export const saveLogsSettings = (settings: LogsSettings) =>
    send<LogsSettings>('PUT', `${PATH()}/settings`, settings);

/** The lines the filter shows that the account reads, newest first, as a file. */
export const downloadLogs = (filter: LogFilter, format: LogExportFormat) =>
    saveFile(`${PATH()}/export${logSearch({ ...filter, format })}`);

export const logSearchesQuery = queryOptions({
    queryKey: ['logs', 'searches'],
    queryFn: ({ signal }) => getJson<LogSearches>(`${PATH()}/searches`, signal),
});

export const saveLogSearch = (search: SaveLogSearch) => send<LogSearch>('POST', `${PATH()}/searches`, search);

export const deleteLogSearch = (id: number) => send('DELETE', `${PATH()}/searches/${String(id)}`);

/**
 * Whether the API would list a line that came live under the filter. A search is the database's to
 * match: a page with one is not followed live, and this answers false.
 */
export const matchesLog = (line: LogLine, filter: LogFilter) => {
    const channels = filter.channels?.split(',').filter((channel) => channel !== '') ?? [];
    const at = Date.parse(line.at);
    return (
        (filter.search ?? '').trim() === '' &&
        (channels.length === 0 || channels.includes(line.channel)) &&
        (filter.player === undefined ||
            line.player?.license === filter.player ||
            line.target?.license === filter.player) &&
        (filter.level === undefined || LEVEL_WEIGHT[line.level] >= LEVEL_WEIGHT[filter.level]) &&
        (filter.from === undefined || at >= Date.parse(filter.from)) &&
        (filter.to === undefined || at < Date.parse(filter.to))
    );
};

/** The lines that came live above the loaded pages, newest first, without any the pages hold. */
export const withLive = (live: LogLine[], loaded: LogLine[]) => {
    const newest = loaded[0]?.id ?? 0;
    return [...live.filter((line) => line.id > newest), ...loaded];
};
