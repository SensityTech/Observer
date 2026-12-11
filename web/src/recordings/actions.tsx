import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Clapperboard } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import {
    allRecordings,
    deleteRecording,
    keepRecording,
    markPlayer,
    unmarkPlayer,
    type Recording,
} from '../api/recordings';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { titleOf } from './words';

export type Outcome = { tone: 'success' | 'danger'; message: string };

/** Keeps a recording from the retention, or lets it go with the oldest again. */
export function useKeep(done: (outcome: Outcome) => void) {
    const { t } = useI18n();
    const client = useQueryClient();
    return useMutation({
        mutationFn: ({ recording, kept }: { recording: Recording; kept: boolean }) =>
            keepRecording(recording.id, kept),
        onSuccess: (saved) => {
            void client.invalidateQueries(allRecordings);
            const title = titleOf(t, saved);
            done({
                tone: 'success',
                message: saved.kept ? t.recordings.kept(title) : t.recordings.released(title),
            });
        },
        onError: (error) => done({ tone: 'danger', message: errorMessage(t, error) }),
    });
}

export function DeleteDialog({
    recording,
    onClose,
    onDeleted,
}: {
    recording: Recording;
    onClose: () => void;
    onDeleted: (message: string) => void;
}) {
    const { t } = useI18n();
    const words = t.recordings;
    const client = useQueryClient();
    const title = titleOf(t, recording);
    const remove = useMutation({
        mutationFn: () => deleteRecording(recording.id),
        onSuccess: () => {
            void client.invalidateQueries(allRecordings);
            onDeleted(words.deleted(title));
        },
    });
    return (
        <Dialog
            title={words.deleteTitle}
            onClose={onClose}
            role="alertdialog"
            onSubmit={() => remove.mutate()}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button tone="danger" type="submit" pending={remove.isPending}>
                        {words.deleteSubmit}
                    </Button>
                </>
            }
        >
            <p>{words.deleteBody(title)}</p>
            {remove.isError && <Notice tone="danger">{errorMessage(t, remove.error)}</Notice>}
        </Dialog>
    );
}

export type Marked = { license: string; name: string };

/**
 * Marks a player, with a note, so that their game keeps its last minutes; or, already marked, stops
 * it. Once done, it says so and keeps only its Close button.
 */
export function MarkDialog({
    player,
    marked,
    minutes,
    onClose,
}: {
    player: Marked;
    marked: boolean;
    minutes: number | null;
    onClose: () => void;
}) {
    const { t } = useI18n();
    const words = t.recordings.mark;
    const client = useQueryClient();
    const [note, setNote] = useState('');
    const change = useMutation({
        mutationFn: async () => {
            if (marked) {
                await unmarkPlayer(player.license);
            } else {
                await markPlayer(player.license, note.trim() === '' ? null : note.trim());
            }
        },
        onSuccess: () => void client.invalidateQueries(allRecordings),
    });
    const close = useRef<HTMLButtonElement>(null);
    const done = change.isSuccess;
    // The button that sent it is gone: the keyboard goes to the one that is left.
    useEffect(() => {
        if (done) {
            close.current?.focus();
        }
    }, [done]);

    if (done) {
        return (
            <Dialog
                title={marked ? words.stopTitle(player.name) : words.title(player.name)}
                onClose={onClose}
                footer={
                    <Button ref={close} tone="ink" onClick={onClose}>
                        {t.common.close}
                    </Button>
                }
            >
                <Notice tone="success">
                    {marked ? t.recordings.marks.stopped(player.name) : words.marked(player.name)}
                </Notice>
            </Dialog>
        );
    }
    return (
        <Dialog
            title={marked ? words.stopTitle(player.name) : words.title(player.name)}
            onClose={onClose}
            closeOnBackdrop={note === ''}
            onSubmit={() => {
                if (!change.isPending) {
                    change.mutate();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button tone="ink" type="submit" icon={Clapperboard} pending={change.isPending}>
                        {marked ? words.stopSubmit : words.submit}
                    </Button>
                </>
            }
        >
            {marked ? (
                <p>{words.stopBody}</p>
            ) : (
                <>
                    <p>{words.body(minutes)}</p>
                    <TextField
                        label={words.note}
                        labelAside={t.common.optional}
                        hint={words.licence}
                        value={note}
                        maxLength={200}
                        onChange={(event) => setNote(event.target.value)}
                    />
                </>
            )}
            {change.isError && <Notice tone="danger">{errorMessage(t, change.error)}</Notice>}
        </Dialog>
    );
}

/** Stops recording a player's deaths, at once: a mistake is undone by marking them again. */
export function useUnmark(done: (outcome: Outcome) => void) {
    const { t } = useI18n();
    const client = useQueryClient();
    return useMutation({
        mutationFn: ({ license }: Marked) => unmarkPlayer(license),
        onSuccess: (_, { name }) => {
            void client.invalidateQueries(allRecordings);
            done({ tone: 'success', message: t.recordings.marks.stopped(name) });
        },
        onError: (error) => done({ tone: 'danger', message: errorMessage(t, error) }),
    });
}
