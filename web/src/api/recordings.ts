import { queryOptions } from '@tanstack/react-query';

import { getJson, request, send } from './client';
import { serverPath } from '../servers/current';

export type RecordingRole = 'victim' | 'killer';

export type RecordingPlayer = { license: string | null; name: string | null; player: number | null };

export type Recording = {
    id: string;
    at: string;
    victim: RecordingPlayer;
    killer: RecordingPlayer | null;
    cause: string | null;
    seconds: number;
    bytes: number;
    parts: RecordingRole[];
    kept: boolean;
    complete: boolean;
};

export type RecordingList = { recordings: Recording[]; keep: number; usedBytes: number };

export type RecordingMark = {
    license: string;
    name: string | null;
    player: number | null;
    markedBy: string;
    markedAt: string;
    note: string | null;
};

export type RecordingsSettings = { minutes: number; keep: number; killer: boolean };

const PATH = () => serverPath('/recordings');

export const allRecordings = { queryKey: ['recordings'] };

export const recordingsQuery = queryOptions({
    queryKey: ['recordings', 'list'],
    queryFn: ({ signal }) => getJson<RecordingList>(PATH(), signal),
});

export const recordingQuery = (id: string) =>
    queryOptions({
        queryKey: ['recordings', 'one', id],
        queryFn: ({ signal }) => getJson<Recording>(`${PATH()}/${encodeURIComponent(id)}`, signal),
    });

/** The view of one player, as their game recorded it; Observer writes each read to the audit log. */
export const recordingViewQuery = (id: string, role: RecordingRole) =>
    queryOptions({
        // Apart from the others: reading a view again is one more viewing in the audit log.
        queryKey: ['recordingViews', id, role],
        queryFn: async ({ signal }) =>
            (await request('GET', `${PATH()}/${encodeURIComponent(id)}/${role}`, { signal })).arrayBuffer(),
        staleTime: Infinity,
        gcTime: 0,
        retry: false,
    });

export const keepRecording = (id: string, kept: boolean) =>
    send<Recording>('PUT', `${PATH()}/${encodeURIComponent(id)}/kept`, { kept });

export const deleteRecording = (id: string) => send('DELETE', `${PATH()}/${encodeURIComponent(id)}`);

export const marksQuery = queryOptions({
    queryKey: ['recordings', 'marks'],
    queryFn: ({ signal }) => getJson<RecordingMark[]>(`${PATH()}/marks`, signal),
    // Off, the recordings have no route: the panel offers no mark rather than asking again.
    retry: false,
});

export const markPlayer = (license: string, note: string | null) =>
    send<RecordingMark>('PUT', `${PATH()}/marks/${encodeURIComponent(license)}`, { note });

export const unmarkPlayer = (license: string) =>
    send('DELETE', `${PATH()}/marks/${encodeURIComponent(license)}`);

export const recordingsSettingsQuery = queryOptions({
    queryKey: ['recordings', 'settings'],
    queryFn: ({ signal }) => getJson<RecordingsSettings>(`${PATH()}/settings`, signal),
    retry: false,
});

export const saveRecordingsSettings = (settings: RecordingsSettings) =>
    send<RecordingsSettings>('PUT', `${PATH()}/settings`, settings);
