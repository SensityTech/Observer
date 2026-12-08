import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { allCrashKnowledge, importKnowledge, previewKnowledgeImport } from '../api/crashKnowledge';
import type { KnowledgeImportOutcome } from '../api/generated/KnowledgeImportOutcome';
import type { KnowledgeImportPreview } from '../api/generated/KnowledgeImportPreview';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Dialog } from '../components/Dialog';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import '../i18n/en/crashKnowledge';

/** The most the panel reads of a file, as the server: past it, the server is not asked. */
const MOST_BYTES = 1024 * 1024;

/**
 * Reads a file another server exported, shows what it would add and where it differs from the
 * entries here, side by side, and imports it with the conflicts the staff chose to take. Nothing
 * here is replaced unless its box is ticked.
 */
export function ImportDialog({ onClose }: { onClose: () => void }) {
    const { t } = useI18n();
    const words = t.crashKnowledge.importing;
    const client = useQueryClient();
    const fileId = useId();
    const [file, setFile] = useState<unknown>(null);
    const [unreadable, setUnreadable] = useState(false);
    const [take, setTake] = useState<Set<string>>(new Set());
    const [done, setDone] = useState<KnowledgeImportOutcome | null>(null);
    const preview = useMutation({
        mutationFn: (content: unknown) => previewKnowledgeImport({ file: content, take: [] }),
    });
    const run = useMutation({
        mutationFn: () => importKnowledge({ file, take: [...take] }),
        onSuccess: (outcome) => {
            setDone(outcome);
            void client.invalidateQueries(allCrashKnowledge);
        },
    });
    const read = async (chosen: File | undefined) => {
        setUnreadable(false);
        setTake(new Set());
        preview.reset();
        if (chosen === undefined) {
            return;
        }
        if (chosen.size > MOST_BYTES) {
            setUnreadable(true);
            return;
        }
        try {
            const content: unknown = JSON.parse(await chosen.text());
            setFile(content);
            preview.mutate(content);
        } catch {
            setUnreadable(true);
        }
    };
    const shown: KnowledgeImportPreview | undefined = preview.data;
    const nothing = shown !== undefined && shown.new.length === 0 && shown.conflicts.length === 0;
    return (
        <Dialog
            title={words.title}
            onClose={onClose}
            closeOnBackdrop={shown === undefined}
            className="max-w-3xl"
            footer={
                done === null ? (
                    <>
                        <Button tone="ghost" onClick={onClose}>
                            {t.common.cancel}
                        </Button>
                        <Button
                            tone="ink"
                            disabled={shown === undefined || nothing}
                            pending={run.isPending}
                            onClick={() => run.mutate()}
                        >
                            {words.submit}
                        </Button>
                    </>
                ) : (
                    <Button tone="ink" onClick={onClose}>
                        {t.common.close}
                    </Button>
                )
            }
        >
            <div className="flex flex-col gap-1.5">
                <label htmlFor={fileId} className="text-ui font-medium text-ink">
                    {words.file}
                </label>
                <input
                    id={fileId}
                    type="file"
                    accept=".json,application/json"
                    className={cn(inputClass, 'h-auto py-2')}
                    onChange={(event) => void read(event.currentTarget.files?.[0])}
                />
                <p className="text-small text-ink-3">{words.fileHint}</p>
            </div>
            {unreadable && <Notice tone="danger">{words.unreadable}</Notice>}
            {preview.isError && <Notice tone="danger">{errorMessage(t, preview.error)}</Notice>}
            {shown !== undefined && done === null && (
                <div className="flex flex-col gap-3">
                    <ul className="flex flex-col gap-1 text-small text-ink-2">
                        {shown.new.length > 0 && <li>{words.new(shown.new.length)}</li>}
                        {shown.same > 0 && <li>{words.same(shown.same)}</li>}
                        {shown.skipped.length > 0 && <li>{words.skipped(shown.skipped.length)}</li>}
                        {shown.conflicts.length > 0 && <li>{words.conflicts(shown.conflicts.length)}</li>}
                    </ul>
                    {nothing && <Notice live={false}>{words.nothing}</Notice>}
                    {shown.conflicts.map((conflict) => {
                        const key = conflict.theirs.key;
                        return (
                            <div
                                key={key}
                                className="flex flex-col gap-2 rounded-card border border-line p-3"
                            >
                                <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                                    {[
                                        [
                                            words.mine,
                                            conflict.mine.note.title,
                                            conflict.mine.note.cause,
                                            conflict.mine.author,
                                        ],
                                        [
                                            words.theirs,
                                            conflict.theirs.note.title,
                                            conflict.theirs.note.cause,
                                            conflict.theirs.author,
                                        ],
                                    ].map(([side, title, cause, author]) => (
                                        <div key={side} className="flex min-w-0 flex-col gap-1">
                                            <p className="text-meta font-medium text-ink-3">
                                                {side} · {author}
                                            </p>
                                            <p className="text-small font-medium text-ink [overflow-wrap:anywhere]">
                                                {title}
                                            </p>
                                            <p className="line-clamp-4 text-small whitespace-pre-wrap text-ink-2 [overflow-wrap:anywhere]">
                                                {cause}
                                            </p>
                                        </div>
                                    ))}
                                </div>
                                <label className="flex cursor-pointer items-center gap-2 text-small text-ink">
                                    <Checkbox
                                        checked={take.has(key)}
                                        onChange={(event) => {
                                            const next = new Set(take);
                                            if (event.currentTarget.checked) {
                                                next.add(key);
                                            } else {
                                                next.delete(key);
                                            }
                                            setTake(next);
                                        }}
                                    />
                                    {words.take}
                                </label>
                            </div>
                        );
                    })}
                </div>
            )}
            {run.isError && <Notice tone="danger">{errorMessage(t, run.error)}</Notice>}
            {done !== null && <Notice tone="success">{words.done(done.added, done.replaced)}</Notice>}
        </Dialog>
    );
}
