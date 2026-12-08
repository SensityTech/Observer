import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { BookOpen, NotebookPen } from 'lucide-react';
import { createContext, useContext, useMemo, useState, type ReactNode } from 'react';

import { ApiError } from '../api/client';
import { crashExplanationsQuery, crashKnowledgeQuery } from '../api/crashKnowledge';
import type { CrashExplanations } from '../api/generated/CrashExplanations';
import type { CrashNote } from '../api/generated/CrashNote';
import type { DropPlayer } from '../api/generated/DropPlayer';
import type { DropsRange } from '../api/generated/DropsRange';
import { allows, useMe } from '../auth/me';
import { Permission } from '../api/generated/Permission';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { ConfidenceChip } from './NoteBody';
import { NoteDialog } from './NoteDialog';
import { NoteEditor } from './NoteEditor';
import '../i18n/en/crashKnowledge';

type Open =
    | { kind: 'read'; note: CrashNote; player: DropPlayer | null }
    | { kind: 'write'; note: CrashNote | null; signature: string | null };

type Knowledge = {
    canWrite: boolean;
    explanations: CrashExplanations | undefined;
    /** The entries that explain a signature of the range, the narrowest first. */
    notesFor: (signature: number) => CrashNote[];
    read: (note: CrashNote, player: DropPlayer | null) => void;
    write: (note: CrashNote | null, signature: string | null) => void;
};

const KnowledgeContext = createContext<Knowledge | null>(null);

/** The crash knowledge where the drop pages show it; `null` while it is off or not read yet. */
export const useKnowledge = () => useContext(KnowledgeContext);

export const isOff = (error: unknown) => error instanceof ApiError && error.code === 'feature_disabled';

/**
 * Reads the base and which of the range's signatures it explains, for the cards under it, and holds
 * the dialogs a card opens. Off, it gives nothing, and the cards show nothing of it.
 */
export function KnowledgeProvider({ range, children }: { range: DropsRange; children: ReactNode }) {
    const me = useMe();
    const canWrite = allows(me, Permission.CrashNotesWrite);
    const list = useQuery(crashKnowledgeQuery);
    const explained = useQuery({ ...crashExplanationsQuery(range), placeholderData: keepPreviousData });
    const [open, setOpen] = useState<Open | null>(null);
    const value = useMemo((): Knowledge | null => {
        if (list.data === undefined || isOff(list.error)) {
            return null;
        }
        const byKey = new Map(list.data.notes.map((note) => [note.key, note]));
        const bySignature = new Map(
            (explained.data?.signatures ?? []).map((entry) => [
                entry.signature,
                entry.notes.flatMap((key) => byKey.get(key) ?? []),
            ]),
        );
        return {
            canWrite,
            explanations: explained.data,
            notesFor: (signature) => bySignature.get(signature) ?? [],
            read: (note, player) => setOpen({ kind: 'read', note, player }),
            write: (note, signature) => setOpen({ kind: 'write', note, signature }),
        };
    }, [list.data, list.error, explained.data, canWrite]);
    return (
        <KnowledgeContext.Provider value={value}>
            {children}
            {open?.kind === 'read' && (
                <NoteDialog
                    note={open.note}
                    player={open.player}
                    canWrite={canWrite}
                    onEdit={() => setOpen({ kind: 'write', note: open.note, signature: null })}
                    onClose={() => setOpen(null)}
                />
            )}
            {open?.kind === 'write' && (
                <NoteEditor note={open.note} signature={open.signature} onClose={() => setOpen(null)} />
            )}
        </KnowledgeContext.Provider>
    );
}

/** The explanation of a signature, the narrowest, as a button that opens it; nothing without one. */
export function Explained({ signature, player }: { signature: number; player: DropPlayer | null }) {
    const { t } = useI18n();
    const knowledge = useKnowledge();
    const notes = knowledge?.notesFor(signature) ?? [];
    const [first] = notes;
    if (knowledge === null || first === undefined) {
        return null;
    }
    const words = t.crashKnowledge;
    return (
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <button
                type="button"
                aria-label={words.read(first.note.title)}
                className="inline-flex min-w-0 items-start gap-1.5 self-start rounded-xs text-left text-small text-ink underline-offset-2 hover:underline max-md:min-h-11 max-md:items-center"
                onClick={() => knowledge.read(first, player)}
            >
                <BookOpen
                    size={14}
                    strokeWidth={1.5}
                    className="mt-0.5 flex-none text-accent-ink"
                    aria-hidden="true"
                />
                <span className="[overflow-wrap:anywhere]">
                    <span className="font-medium">{words.explained}:</span> {first.note.title}
                </span>
            </button>
            <ConfidenceChip note={first} />
            {notes.length > 1 && <span className="text-meta text-ink-3">{words.more(notes.length - 1)}</span>}
        </div>
    );
}

/** A writer's way to explain a crash nothing explains yet, from its signature. */
export function ExplainCrash({
    signature,
    explained,
    className,
}: {
    signature: string;
    explained: boolean;
    className?: string;
}) {
    const { t } = useI18n();
    const knowledge = useKnowledge();
    if (knowledge === null || !knowledge.canWrite || explained) {
        return null;
    }
    return (
        <Button
            size="sm"
            tone="ghost"
            icon={NotebookPen}
            className={cn('h-7', className)}
            onClick={() => knowledge.write(null, signature)}
        >
            {t.crashKnowledge.explain}
        </Button>
    );
}
