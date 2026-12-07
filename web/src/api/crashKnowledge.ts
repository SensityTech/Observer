import { queryOptions } from '@tanstack/react-query';

import { ApiError, getJson, saveFile, send } from './client';
import type { CrashExplanations } from './generated/CrashExplanations';
import type { CrashFindingRequest } from './generated/CrashFindingRequest';
import type { CrashFindings } from './generated/CrashFindings';
import type { CrashKnowledge } from './generated/CrashKnowledge';
import type { CrashNote } from './generated/CrashNote';
import type { CrashNoteEdit } from './generated/CrashNoteEdit';
import type { CrashNoteFields } from './generated/CrashNoteFields';
import type { DropsRange } from './generated/DropsRange';
import type { KnowledgeImportOutcome } from './generated/KnowledgeImportOutcome';
import type { KnowledgeImportPreview } from './generated/KnowledgeImportPreview';
import type { KnowledgeImportRequest } from './generated/KnowledgeImportRequest';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('/crash-knowledge');

/** Every crash knowledge query: what a write, an edit or an import changes. */
export const allCrashKnowledge = { queryKey: ['crashKnowledge'] };

/** Off is an answer, not a failure: it is asked once, and the pages then say nothing of it. */
const retry = (failures: number, error: Error) =>
    !(error instanceof ApiError && error.code === 'feature_disabled') && failures < 2;

export const crashKnowledgeQuery = queryOptions({
    queryKey: ['crashKnowledge', 'list'],
    queryFn: ({ signal }) => getJson<CrashKnowledge>(PATH(), signal),
    retry,
});

export const crashExplanationsQuery = (range: DropsRange) =>
    queryOptions({
        queryKey: ['crashKnowledge', 'explain', range],
        queryFn: ({ signal }) => getJson<CrashExplanations>(`${PATH()}/explain?range=${range}`, signal),
        retry,
    });

export const crashFindingsQuery = (id: number) =>
    queryOptions({
        queryKey: ['crashKnowledge', 'findings', id],
        queryFn: ({ signal }) => getJson<CrashFindings>(`${PATH()}/${id}/findings`, signal),
    });

export const createCrashNote = (note: CrashNoteFields) => send<CrashNote>('POST', PATH(), note);

export const editCrashNote = (id: number, edit: CrashNoteEdit) =>
    send<CrashNote>('PUT', `${PATH()}/${id}`, edit);

export const deleteCrashNote = (id: number) => send('DELETE', `${PATH()}/${id}`);

export const addCrashFinding = (id: number, finding: CrashFindingRequest) =>
    send<CrashFindings>('POST', `${PATH()}/${id}/findings`, finding);

export const deleteCrashFinding = (id: number, finding: number) =>
    send<CrashFindings>('DELETE', `${PATH()}/${id}/findings/${finding}`);

export const previewKnowledgeImport = (request: KnowledgeImportRequest) =>
    send<KnowledgeImportPreview>('POST', `${PATH()}/import/preview`, request);

export const importKnowledge = (request: KnowledgeImportRequest) =>
    send<KnowledgeImportOutcome>('POST', `${PATH()}/import`, request);

/** The server's own entries as a file; audited there. */
export const downloadKnowledge = () => saveFile(`${PATH()}/export`, 'observer-crash-knowledge.json');
