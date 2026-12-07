import { queryOptions } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { ArchiveImport } from './generated/ArchiveImport';
import type { ArchiveSettingsChange } from './generated/ArchiveSettingsChange';
import type { ArchiveSettingsIssue } from './generated/ArchiveSettingsIssue';
import type { ArchiveStatus } from './generated/ArchiveStatus';
import type { ArchivedBuild } from './generated/ArchivedBuild';
import type { ServerProgram } from './generated/ServerProgram';

/** Observer's build archive, shared by every server: no server in its path. */
const ARCHIVE = '/build-archive';

/** What the archive keeps, followed closely while it downloads. */
export const buildArchiveQuery = queryOptions({
    queryKey: ['build-archive'],
    queryFn: ({ signal }) => getJson<ArchiveStatus>(ARCHIVE, signal),
    refetchInterval: (query) => (query.state.data?.job ? 1000 : 30_000),
});

export const lookAtCatalog = () => send<ArchiveStatus>('POST', `${ARCHIVE}/look`);

export const saveArchiveSettings = (change: ArchiveSettingsChange) =>
    send<ArchiveStatus>('PUT', `${ARCHIVE}/settings`, change);

export const importIntoArchive = (request: ArchiveImport) =>
    send<ArchiveStatus>('POST', `${ARCHIVE}/import`, request);

const buildPath = (program: ServerProgram, build: number) =>
    `${ARCHIVE}/${encodeURIComponent(program)}/${encodeURIComponent(String(build))}`;

export const pinArchived = (program: ServerProgram, build: number, pinned: boolean) =>
    send<ArchiveStatus>('PUT', buildPath(program, build), { pinned });

export const removeArchived = (program: ServerProgram, build: number, lastCopy: boolean) =>
    send<ArchiveStatus>('POST', `${buildPath(program, build)}/remove`, { lastCopy });

/** The issues an `invalid_archive_settings` refusal names. */
export const archiveSettingsIssues = (params: Record<string, unknown>): ArchiveSettingsIssue[] =>
    Array.isArray(params.issues) ? (params.issues as ArchiveSettingsIssue[]) : [];

/** The kept build of a program, when the archive has one. */
export const keptBuild = (status: ArchiveStatus | undefined, program: ServerProgram, build: number) =>
    status?.builds.find((kept: ArchivedBuild) => kept.program === program && kept.build === build);
