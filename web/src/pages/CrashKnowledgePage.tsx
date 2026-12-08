import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { BookOpen, Download, FileUp, Plus } from 'lucide-react';
import { useState } from 'react';

import {
    allCrashKnowledge,
    crashExplanationsQuery,
    crashKnowledgeQuery,
    deleteCrashNote,
    downloadKnowledge,
} from '../api/crashKnowledge';
import type { CrashNote } from '../api/generated/CrashNote';
import type { DropsRange } from '../api/generated/DropsRange';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { ImportDialog } from '../crashKnowledge/ImportDialog';
import { isOff } from '../crashKnowledge/KnowledgeProvider';
import { describeMatch, noteMatches } from '../crashKnowledge/match';
import { Byline, ConfidenceChip } from '../crashKnowledge/NoteBody';
import { NoteDialog } from '../crashKnowledge/NoteDialog';
import { NoteEditor } from '../crashKnowledge/NoteEditor';
import { DEFAULT_RANGE, RANGES } from '../drops/search';
import { formatShare } from '../drops/words';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/crashKnowledge';
import '../i18n/en/statistics';

const CRUMB = 'font-medium text-ink-2 underline-offset-2 hover:text-ink hover:underline';

type Open =
    | { kind: 'read'; note: CrashNote }
    | { kind: 'write'; note: CrashNote | null }
    | { kind: 'delete'; note: CrashNote }
    | { kind: 'import' };

/**
 * The crash knowledge base: how much of the crashes it explains, every entry with a search, and for
 * a writer, new entries, edits, and the file shared with other servers.
 */
export function CrashKnowledgePage() {
    const { t } = useI18n();
    const words = t.crashKnowledge;
    const me = useMe();
    const canWrite = allows(me, Permission.CrashNotesWrite);
    const list = useQuery(crashKnowledgeQuery);
    const [search, setSearch] = useState('');
    const [open, setOpen] = useState<Open | null>(null);
    const exporting = useMutation({ mutationFn: downloadKnowledge });
    const off = isOff(list.error);
    const shown = list.data?.notes.filter((note) => noteMatches(note, search)) ?? [];
    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <nav
                aria-label={t.tools.hub.breadcrumb}
                className="flex items-center gap-2 text-small text-ink-3"
            >
                <Link to="/statistics" className={CRUMB}>
                    {t.statistics.title}
                </Link>
                <span aria-hidden="true">/</span>
                <Link to="/statistics/stability" className={CRUMB}>
                    {t.statistics.tabs.stability}
                </Link>
                <span aria-hidden="true">/</span>
                <span>{words.title}</span>
            </nav>
            <div className="page-head">
                <h1 className="page-title">
                    {words.title} <span className="gloss">{words.gloss}</span>
                </h1>
                {canWrite && !off && (
                    <div className="flex flex-wrap items-center gap-2 max-md:w-full">
                        <Button
                            icon={FileUp}
                            className="max-md:flex-1"
                            onClick={() => setOpen({ kind: 'import' })}
                        >
                            {words.import}
                        </Button>
                        <Button
                            icon={Download}
                            className="max-md:flex-1"
                            title={words.exportHint}
                            pending={exporting.isPending}
                            onClick={() => exporting.mutate()}
                        >
                            {words.export}
                        </Button>
                        <Button
                            tone="ink"
                            icon={Plus}
                            className="max-md:w-full"
                            onClick={() => setOpen({ kind: 'write', note: null })}
                        >
                            {words.write}
                        </Button>
                    </div>
                )}
            </div>
            {exporting.isError && (
                <Notice tone="danger">
                    {words.exportFailed} {errorMessage(t, exporting.error)}
                </Notice>
            )}
            {off ? (
                <Notice live={false}>{words.off}</Notice>
            ) : list.data === undefined ? (
                list.isError ? (
                    <Notice tone="danger">
                        {words.failed} {errorMessage(t, list.error)}
                    </Notice>
                ) : (
                    <div
                        className="skeleton h-40 w-full rounded-card"
                        aria-busy="true"
                        aria-label={words.loading}
                    />
                )
            ) : (
                <>
                    <Coverage />
                    <section
                        className="card flex flex-col gap-4 p-5 max-md:p-4"
                        aria-labelledby="crash-knowledge-list"
                    >
                        <div className="flex flex-wrap items-end justify-between gap-3">
                            <h2 id="crash-knowledge-list" className="card-title">
                                {words.count(list.data.notes.length)}
                            </h2>
                            <TextField
                                label={words.search}
                                hint={words.searchHint}
                                type="search"
                                value={search}
                                className="w-full max-w-sm"
                                onChange={(event) => setSearch(event.currentTarget.value)}
                            />
                        </div>
                        {list.data.notes.length === 0 ? (
                            <p className="text-small text-ink-3">
                                {canWrite ? words.empty : words.emptyReader}
                            </p>
                        ) : shown.length === 0 ? (
                            <p className="text-small text-ink-3">{words.noMatch}</p>
                        ) : (
                            <ul className="flex flex-col divide-y divide-line">
                                {shown.map((note) => (
                                    <NoteRow
                                        key={note.key}
                                        note={note}
                                        canWrite={canWrite}
                                        onOpen={(kind) => setOpen({ kind, note })}
                                    />
                                ))}
                            </ul>
                        )}
                    </section>
                </>
            )}
            {open?.kind === 'read' && (
                <NoteDialog
                    note={open.note}
                    player={null}
                    canWrite={canWrite}
                    onEdit={() => setOpen({ kind: 'write', note: open.note })}
                    onClose={() => setOpen(null)}
                />
            )}
            {open?.kind === 'write' && (
                <NoteEditor note={open.note} signature={null} onClose={() => setOpen(null)} />
            )}
            {open?.kind === 'delete' && <DeleteDialog note={open.note} onClose={() => setOpen(null)} />}
            {open?.kind === 'import' && <ImportDialog onClose={() => setOpen(null)} />}
        </div>
    );
}

/** How much of the range's crashes the base explains. */
function Coverage() {
    const { t, locale } = useI18n();
    const words = t.crashKnowledge;
    const [range, setRange] = useState<DropsRange>(DEFAULT_RANGE);
    const explained = useQuery({ ...crashExplanationsQuery(range), placeholderData: keepPreviousData });
    const data = explained.data;
    return (
        <section
            className="card flex flex-col gap-3 p-5 max-md:p-4"
            aria-labelledby="crash-knowledge-coverage"
        >
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h2 id="crash-knowledge-coverage" className="card-title">
                    {words.coverageTitle}
                </h2>
                <Segmented
                    label={t.drops.range}
                    choices={RANGES}
                    value={range}
                    words={t.drops.ranges}
                    onChange={setRange}
                />
            </div>
            {isOff(explained.error) ? (
                <p className="text-small text-ink-3">{words.coverageOff}</p>
            ) : data === undefined ? (
                <span className="skeleton w-1/2" aria-busy="true" />
            ) : data.crashes === 0 ? (
                <p className="text-small text-ink-3">{words.coverageNone}</p>
            ) : (
                <div className="flex flex-col gap-1" aria-busy={explained.isPlaceholderData}>
                    <p className="text-figure font-semibold text-ink">
                        {formatShare(locale, data.explained / data.crashes)}
                    </p>
                    <p className="text-small text-ink-2">
                        {words.coverageCounts(data.explained, data.crashes, t.drops.over[range])}
                    </p>
                </div>
            )}
        </section>
    );
}

function NoteRow({
    note,
    canWrite,
    onOpen,
}: {
    note: CrashNote;
    canWrite: boolean;
    onOpen: (kind: 'read' | 'write' | 'delete') => void;
}) {
    const { t } = useI18n();
    const words = t.crashKnowledge;
    const preview = note.note.cause || note.note.playerFix || note.note.serverFix;
    return (
        <li className="flex flex-col gap-2 py-3.5 first:pt-0 last:pb-0">
            <div className="flex flex-wrap items-center gap-2">
                <h3 className="min-w-0 text-body font-semibold text-ink [overflow-wrap:anywhere]">
                    {note.note.title}
                </h3>
                <ConfidenceChip note={note} />
                {note.findings > 0 && <Chip>{words.findings.count(note.findings)}</Chip>}
            </div>
            <p className="font-mono text-small text-ink-2 [overflow-wrap:anywhere]">
                {describeMatch(words, t.drops.signatures.forms, note.note.match)}
            </p>
            {preview !== '' && (
                <p className="line-clamp-3 text-small whitespace-pre-wrap text-ink [overflow-wrap:anywhere]">
                    {preview}
                </p>
            )}
            <Byline note={note} />
            <div className="-ml-2.5 flex flex-wrap gap-1 max-md:-ml-0 max-md:gap-2">
                <Button size="sm" tone="ghost" icon={BookOpen} className="h-7" onClick={() => onOpen('read')}>
                    {words.readShort}
                </Button>
                {canWrite && note.id !== null && (
                    <>
                        <Button size="sm" tone="ghost" className="h-7" onClick={() => onOpen('write')}>
                            {words.edit}
                        </Button>
                        <Button size="sm" tone="ghost" className="h-7" onClick={() => onOpen('delete')}>
                            {words.delete}
                        </Button>
                    </>
                )}
            </div>
        </li>
    );
}

function DeleteDialog({ note, onClose }: { note: CrashNote; onClose: () => void }) {
    const { t } = useI18n();
    const words = t.crashKnowledge.remove;
    const client = useQueryClient();
    const remove = useMutation({
        mutationFn: () => deleteCrashNote(note.id ?? 0),
        onSuccess: () => {
            void client.invalidateQueries(allCrashKnowledge);
            onClose();
        },
    });
    return (
        <Dialog
            role="alertdialog"
            title={words.title(note.note.title)}
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button tone="danger" pending={remove.isPending} onClick={() => remove.mutate()}>
                        {words.confirm}
                    </Button>
                </>
            }
        >
            <p>{words.body(note.findings)}</p>
            {remove.isError && <Notice tone="danger">{errorMessage(t, remove.error)}</Notice>}
        </Dialog>
    );
}
