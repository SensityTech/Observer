import { queryOptions } from '@tanstack/react-query';

import { getJson, saveFile, send } from './client';
import type { Crash } from './generated/Crash';
import type { CrashConsole } from './generated/CrashConsole';
import { serverPath } from '../servers/current';

const CRASHES = () => serverPath('/crashes');

/** The largest file the API hands out; a full dump stays on the host. */
export const MAX_DOWNLOAD = 64 * 1024 * 1024;

/** The last lines the console showed before a crash, which never change. */
export const crashConsoleQuery = (crash: number) =>
    queryOptions({
        queryKey: ['crashes', crash, 'console'],
        queryFn: ({ signal }) => getJson<CrashConsole>(`${CRASHES()}/${crash}/console`, signal),
        staleTime: Infinity,
    });

/** Hands one of a crash's files to the browser, as the console logs go: a plain link carries no session key. */
export const downloadCrashFile = (crash: number, name: string) =>
    saveFile(`${CRASHES()}/${crash}/files/${encodeURIComponent(name)}`, name);

/** Deletes a crash's files from the host; the record and its analysis stay. */
export const deleteCrashFiles = (crash: number) => send<Crash>('DELETE', `${CRASHES()}/${crash}/files`);
