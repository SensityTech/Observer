import { saveFile, send } from './client';
import type { Crash } from './generated/Crash';
import { serverPath } from '../servers/current';

const CRASHES = () => serverPath('/crashes');

/** The largest file the API hands out; a full dump stays on the host. */
export const MAX_DOWNLOAD = 64 * 1024 * 1024;

/** Hands one of a crash's files to the browser, as the console logs go: a plain link carries no session key. */
export const downloadCrashFile = (crash: number, name: string) =>
    saveFile(`${CRASHES()}/${crash}/files/${encodeURIComponent(name)}`, name);

/** Deletes a crash's files from the host; the record and its analysis stay. */
export const deleteCrashFiles = (crash: number) => send<Crash>('DELETE', `${CRASHES()}/${crash}/files`);
