import { queryOptions } from '@tanstack/react-query';

import { getJson, request, send } from './client';
import type { Recording } from './generated/Recording';
import type { RecordingKept } from './generated/RecordingKept';
import type { RecordingList } from './generated/RecordingList';
import type { RecordingMark } from './generated/RecordingMark';
import type { RecordingMarkNote } from './generated/RecordingMarkNote';
import type { RecordingRole } from './generated/RecordingRole';
import type { RecordingsSettings } from './generated/RecordingsSettings';
import { serverPath } from '../servers/current';

export type { Recording, RecordingMark, RecordingRole, RecordingsSettings };
export type { RecordingPlayer } from './generated/RecordingPlayer';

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
    send<Recording>('PUT', `${PATH()}/${encodeURIComponent(id)}/kept`, { kept } satisfies RecordingKept);

export const deleteRecording = (id: string) => send('DELETE', `${PATH()}/${encodeURIComponent(id)}`);

export const marksQuery = queryOptions({
    queryKey: ['recordings', 'marks'],
    queryFn: ({ signal }) => getJson<RecordingMark[]>(`${PATH()}/marks`, signal),
    // Off, the recordings have no route: the panel offers no mark rather than asking again.
    retry: false,
});

export const markPlayer = (license: string, note: string | null) =>
    send<RecordingMark>('PUT', `${PATH()}/marks/${encodeURIComponent(license)}`, {
        note,
    } satisfies RecordingMarkNote);

export const unmarkPlayer = (license: string) =>
    send('DELETE', `${PATH()}/marks/${encodeURIComponent(license)}`);

export const recordingsSettingsQuery = queryOptions({
    queryKey: ['recordings', 'settings'],
    queryFn: ({ signal }) => getJson<RecordingsSettings>(`${PATH()}/settings`, signal),
    retry: false,
});

export const saveRecordingsSettings = (settings: RecordingsSettings) =>
    send<RecordingsSettings>('PUT', `${PATH()}/settings`, settings);
