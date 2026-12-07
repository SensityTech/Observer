import { queryOptions } from '@tanstack/react-query';

import { getJson, request, send } from './client';
import type { CommandAck } from './generated/CommandAck';
import type { ConsoleWords } from './generated/ConsoleWords';
import type { ConsoleFindings } from './generated/ConsoleFindings';
import type { LogFile } from './generated/LogFile';
import type { StartWarnings } from './generated/StartWarnings';
import { serverPath } from '../servers/current';

const SERVER = () => serverPath('');

/** These answer once the supervisor took the request on; the `server.status` topic tells the rest. */
export const startServer = () => send('POST', `${SERVER()}/start`);
export const stopServer = () => send('POST', `${SERVER()}/stop`);
export const restartServer = () => send('POST', `${SERVER()}/restart`);
/** Has the stop under way go on without the resources that still hold it. */
export const stopNow = () => send('POST', `${SERVER()}/stop/now`);
/** Gives the start under way more time before Observer takes it for stuck. */
export const extendStart = () => send('POST', `${SERVER()}/start/extend`);

/** What FXServer warned about as it last started its resources: the tools list it. */
export const startWarningsQuery = queryOptions({
    queryKey: ['start-warnings'],
    queryFn: ({ signal }) => getJson<StartWarnings>(`${SERVER()}/start/warnings`, signal),
    staleTime: 10_000,
});

/** Every so often, as the console of the start that runs brings more. */
const FINDINGS_EVERY_MS = 5_000;

/** What the console of the latest start showed that points at a fault, counted by rule and resource. */
export const consoleFindingsQuery = queryOptions({
    queryKey: ['console-findings'],
    queryFn: ({ signal }) => getJson<ConsoleFindings>(`${SERVER()}/console/findings`, signal),
    refetchInterval: (query) => (query.state.status === 'error' ? false : FINDINGS_EVERY_MS),
});

/** Audited before FXServer gets it; the answer says whether FXServer read it yet. */
export const sendCommand = (line: string) => send<CommandAck>('POST', `${SERVER()}/console`, { line });

/** What the command line completes. The resources change with the run: read again once a while old. */
export const consoleWordsQuery = queryOptions({
    queryKey: ['console-words'],
    queryFn: ({ signal }) => getJson<ConsoleWords>(`${SERVER()}/console/words`, signal),
    staleTime: 10_000,
});

export const logFilesQuery = queryOptions({
    queryKey: ['console-logs'],
    queryFn: ({ signal }) => getJson<LogFile[]>(`${SERVER()}/console/logs`, signal),
});

/** Hands one of the listed files to the browser, as the audit export does: a plain link carries no session key. */
export const downloadLog = async (name: string) => {
    const response = await request('GET', `${SERVER()}/console/logs/${encodeURIComponent(name)}`);
    const url = URL.createObjectURL(await response.blob());
    try {
        const link = document.createElement('a');
        link.href = url;
        link.download = name;
        link.click();
    } finally {
        setTimeout(() => URL.revokeObjectURL(url), 0);
    }
};
