import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';

import {
    addCrashFinding,
    allCrashKnowledge,
    crashFindingsQuery,
    deleteCrashFinding,
} from '../api/crashKnowledge';
import type { CrashNote } from '../api/generated/CrashNote';
import type { DropPlayer } from '../api/generated/DropPlayer';
import { Button } from '../components/Button';
import { CheckRow } from '../components/CheckRow';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { TextArea } from '../components/TextArea';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { PlayerName } from '../players/words';
import { ConfidenceChip, NoteBody } from './NoteBody';
import '../i18n/en/crashKnowledge';

/**
 * An explanation, what the staff found on the crashes it explains, and, for a writer, a note of
 * their own: about the player whose crash it was opened from, when it was.
 */
export function NoteDialog({
    note,
    player,
    canWrite,
    onEdit,
    onClose,
}: {
    note: CrashNote;
    player: DropPlayer | null;
    canWrite: boolean;
    onEdit?: () => void;
    onClose: () => void;
}) {
    const { t } = useI18n();
    return (
        <Dialog
            title={note.note.title}
            onClose={onClose}
            className="max-w-2xl"
            footer={
                <>
                    {canWrite && note.id !== null && onEdit !== undefined && (
                        <Button tone="ghost" onClick={onEdit}>
                            {t.crashKnowledge.edit}
                        </Button>
                    )}
                    <Button tone="ink" onClick={onClose}>
                        {t.common.close}
                    </Button>
                </>
            }
        >
            <div className="flex flex-wrap items-center gap-2">
                <ConfidenceChip note={note} />
            </div>
            <NoteBody note={note} />
            <p className="text-meta text-ink-3">{t.crashKnowledge.untrusted}</p>
            {note.id !== null && <Findings id={note.id} player={player} canWrite={canWrite} />}
        </Dialog>
    );
}

function Findings({ id, player, canWrite }: { id: number; player: DropPlayer | null; canWrite: boolean }) {
    const { t, format } = useI18n();
    const words = t.crashKnowledge.findings;
    const client = useQueryClient();
    const findings = useQuery(crashFindingsQuery(id));
    const [text, setText] = useState('');
    const [named, setNamed] = useState(player !== null);
    const [tried, setTried] = useState(false);
    const changed = () => void client.invalidateQueries(allCrashKnowledge);
    const add = useMutation({
        mutationFn: () => addCrashFinding(id, { player: named && player !== null ? player.id : null, text }),
        onSuccess: (list) => {
            client.setQueryData(crashFindingsQuery(id).queryKey, list);
            setText('');
            setTried(false);
            changed();
        },
    });
    const remove = useMutation({
        mutationFn: (finding: number) => deleteCrashFinding(id, finding),
        onSuccess: (list) => {
            client.setQueryData(crashFindingsQuery(id).queryKey, list);
            changed();
        },
    });
    const missing = text.trim() === '';
    return (
        <section className="flex flex-col gap-3 border-t border-line pt-4" aria-labelledby={`findings-${id}`}>
            <h3 id={`findings-${id}`} className="text-ui font-semibold text-ink">
                {words.title}
            </h3>
            {findings.data === undefined ? (
                findings.isError ? (
                    <Notice tone="danger">{words.failed}</Notice>
                ) : (
                    <p className="text-small text-ink-3" aria-busy="true">
                        {words.loading}
                    </p>
                )
            ) : findings.data.findings.length === 0 ? (
                <p className="text-small text-ink-3">{words.empty}</p>
            ) : (
                <ul className="flex flex-col gap-2">
                    {findings.data.findings.map((finding) => (
                        <li
                            key={finding.id}
                            className="flex items-start gap-2 rounded-xs border border-line bg-surface px-3 py-2"
                        >
                            <div className="flex min-w-0 flex-1 flex-col gap-1">
                                <p className="text-small whitespace-pre-wrap text-ink [overflow-wrap:anywhere]">
                                    {finding.text}
                                </p>
                                <p className="text-meta text-ink-3">
                                    {finding.player !== null && (
                                        <>
                                            <Link
                                                to="/players/$id"
                                                params={{ id: String(finding.player.id) }}
                                                className="font-medium text-ink-2 underline-offset-2 hover:underline"
                                            >
                                                <PlayerName name={finding.player.name ?? ''} />
                                            </Link>
                                            {' · '}
                                        </>
                                    )}
                                    {words.by(
                                        finding.by,
                                        format.dateTime(new Date(finding.at), { dateStyle: 'medium' }),
                                    )}
                                </p>
                            </div>
                            {canWrite && (
                                <Button
                                    size="icon-sm"
                                    tone="ghost"
                                    icon={Trash2}
                                    aria-label={words.delete}
                                    title={words.delete}
                                    pending={remove.isPending && remove.variables === finding.id}
                                    onClick={() => remove.mutate(finding.id)}
                                />
                            )}
                        </li>
                    ))}
                </ul>
            )}
            {canWrite && (
                <div className="flex flex-col gap-2.5">
                    <TextArea
                        label={words.text}
                        hint={words.textHint}
                        value={text}
                        rows={3}
                        maxLength={2000}
                        error={tried && missing ? words.missing : undefined}
                        onChange={(event) => setText(event.currentTarget.value)}
                    />
                    {player !== null && (
                        <CheckRow
                            checked={named}
                            onChange={setNamed}
                            label={words.about(player.name ?? words.unnamed)}
                            description={words.aboutHint}
                        />
                    )}
                    <Button
                        className="self-start"
                        pending={add.isPending}
                        onClick={() => {
                            setTried(true);
                            if (!missing) {
                                add.mutate();
                            }
                        }}
                    >
                        {words.save}
                    </Button>
                    {(add.isError || remove.isError) && (
                        <Notice tone="danger">{errorMessage(t, add.error ?? remove.error)}</Notice>
                    )}
                </div>
            )}
        </section>
    );
}
