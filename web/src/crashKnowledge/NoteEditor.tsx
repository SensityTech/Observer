import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { allCrashKnowledge, createCrashNote, editCrashNote } from '../api/crashKnowledge';
import type { CrashConfidence } from '../api/generated/CrashConfidence';
import type { CrashForm } from '../api/generated/CrashForm';
import type { CrashMatch } from '../api/generated/CrashMatch';
import type { CrashNote } from '../api/generated/CrashNote';
import type { CrashNoteFields } from '../api/generated/CrashNoteFields';
import { Button } from '../components/Button';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { SelectField } from '../components/SelectField';
import { TextArea } from '../components/TextArea';
import { Dialog } from '../components/Dialog';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import '../i18n/en/crashKnowledge';

type Kind = 'signature' | 'pattern';

const KINDS: Kind[] = ['signature', 'pattern'];
const CONFIDENCES: CrashConfidence[] = ['suspected', 'likely', 'confirmed'];
const FORMS: CrashForm[] = ['hash', 'symbol', 'error', 'load', 'exception', 'text'];

type Draft = {
    kind: Kind;
    signature: string;
    form: CrashForm | '';
    label: string;
    module: string;
    gameBuild: string;
    offsetFrom: string;
    offsetTo: string;
    resource: string;
    code: string;
    title: string;
    cause: string;
    playerFix: string;
    serverFix: string;
    blames: string;
    links: string;
    confidence: CrashConfidence;
};

const empty = (text: string) => (text.trim() === '' ? null : text.trim());

const draftOf = (note: CrashNote | null, signature: string | null): Draft => {
    const fields = note?.note;
    const match = fields?.match;
    return {
        kind: match === undefined ? 'signature' : match.signature === null ? 'pattern' : 'signature',
        signature: match?.signature ?? signature ?? '',
        form: match?.form ?? '',
        label: match?.label ?? '',
        module: match?.module ?? '',
        gameBuild: match?.gameBuild === null || match?.gameBuild === undefined ? '' : String(match.gameBuild),
        offsetFrom: match?.offsetFrom ?? '',
        offsetTo: match?.offsetTo ?? '',
        resource: match?.resource ?? '',
        code: match?.code ?? '',
        title: fields?.title ?? '',
        cause: fields?.cause ?? '',
        playerFix: fields?.playerFix ?? '',
        serverFix: fields?.serverFix ?? '',
        blames: fields?.resource ?? '',
        links: fields?.links.join('\n') ?? '',
        confidence: fields?.confidence ?? 'suspected',
    };
};

const matchOf = (draft: Draft): CrashMatch => {
    const none: CrashMatch = {
        signature: null,
        form: null,
        label: null,
        module: null,
        gameBuild: null,
        offsetFrom: null,
        offsetTo: null,
        resource: null,
        code: null,
    };
    if (draft.kind === 'signature') {
        return { ...none, signature: empty(draft.signature) };
    }
    const build = Number.parseInt(draft.gameBuild, 10);
    return {
        ...none,
        form: draft.form === '' ? null : draft.form,
        label: empty(draft.label),
        module: empty(draft.module),
        gameBuild: Number.isSafeInteger(build) && build >= 0 ? build : null,
        offsetFrom: empty(draft.offsetFrom),
        offsetTo: empty(draft.offsetTo),
        resource: empty(draft.resource),
        code: empty(draft.code),
    };
};

/** What the dialog sends: the server checks it again, and says what it refuses. */
export const fieldsOf = (draft: Draft): CrashNoteFields => ({
    match: matchOf(draft),
    title: draft.title.trim(),
    cause: draft.cause.trim(),
    playerFix: draft.playerFix.trim(),
    serverFix: draft.serverFix.trim(),
    resource: empty(draft.blames),
    links: draft.links
        .split('\n')
        .map((link) => link.trim())
        .filter(Boolean),
    confidence: draft.confidence,
});

/**
 * Writes a new explanation, for one signature or a pattern, or edits one. An edit is sent with the
 * version it was read at: someone else's change meanwhile is never overwritten.
 */
export function NoteEditor({
    note,
    signature,
    onClose,
}: {
    note: CrashNote | null;
    /** A new explanation's signature, when it is written from a crash. */
    signature: string | null;
    onClose: () => void;
}) {
    const { t } = useI18n();
    const words = t.crashKnowledge.editor;
    const client = useQueryClient();
    const [draft, setDraft] = useState(() => draftOf(note, signature));
    const set = <Key extends keyof Draft>(key: Key, value: Draft[Key]) =>
        setDraft({ ...draft, [key]: value });
    const save = useMutation({
        mutationFn: () => {
            const fields = fieldsOf(draft);
            return note === null || note.id === null
                ? createCrashNote(fields)
                : editCrashNote(note.id, { version: note.version, note: fields });
        },
        onSuccess: () => {
            void client.invalidateQueries(allCrashKnowledge);
            onClose();
        },
        onError: () => void client.invalidateQueries(allCrashKnowledge),
    });
    const untouched = JSON.stringify(draft) === JSON.stringify(draftOf(note, signature));
    return (
        <Dialog
            title={note === null ? words.create : words.edit}
            onClose={onClose}
            closeOnBackdrop={untouched}
            onSubmit={() => save.mutate()}
            className="max-w-2xl"
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {words.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={save.isPending}>
                        {note === null ? words.submitNew : words.save}
                    </Button>
                </>
            }
        >
            <TextField
                label={words.title}
                hint={words.titleHint}
                value={draft.title}
                maxLength={120}
                onChange={(event) => set('title', event.currentTarget.value)}
            />
            <div className="flex flex-col gap-1.5">
                <span className="text-ui font-medium text-ink" aria-hidden="true">
                    {words.matchKind}
                </span>
                <Segmented
                    label={words.matchKind}
                    choices={KINDS}
                    value={draft.kind}
                    words={words.kinds}
                    onChange={(kind) => set('kind', kind)}
                />
            </div>
            {draft.kind === 'signature' ? (
                <TextField
                    label={words.signature}
                    hint={words.signatureHint}
                    value={draft.signature}
                    inputClassName="font-mono"
                    spellCheck={false}
                    onChange={(event) => set('signature', event.currentTarget.value)}
                />
            ) : (
                <fieldset className="flex flex-col gap-3">
                    <legend className="mb-1 text-small text-ink-3">{words.patternHint}</legend>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <SelectField
                            label={words.form}
                            value={draft.form}
                            choices={[
                                { value: '', label: words.anyForm },
                                ...FORMS.map((form) => ({
                                    value: form,
                                    label: t.drops.signatures.forms[form],
                                })),
                            ]}
                            onChange={(form) => set('form', form)}
                        />
                        <TextField
                            label={words.module}
                            hint={words.moduleHint}
                            value={draft.module}
                            spellCheck={false}
                            onChange={(event) => set('module', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.label}
                            value={draft.label}
                            spellCheck={false}
                            onChange={(event) => set('label', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.build}
                            value={draft.gameBuild}
                            inputMode="numeric"
                            onChange={(event) => set('gameBuild', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.offsetFrom}
                            value={draft.offsetFrom}
                            inputClassName="font-mono"
                            spellCheck={false}
                            onChange={(event) => set('offsetFrom', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.offsetTo}
                            value={draft.offsetTo}
                            inputClassName="font-mono"
                            spellCheck={false}
                            onChange={(event) => set('offsetTo', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.code}
                            hint={words.codeHint}
                            value={draft.code}
                            spellCheck={false}
                            onChange={(event) => set('code', event.currentTarget.value)}
                        />
                        <TextField
                            label={words.resource}
                            value={draft.resource}
                            spellCheck={false}
                            onChange={(event) => set('resource', event.currentTarget.value)}
                        />
                    </div>
                    <p className="text-small text-ink-3">{words.offsetHint}</p>
                </fieldset>
            )}
            <TextArea
                label={words.cause}
                value={draft.cause}
                maxLength={4000}
                rows={3}
                onChange={(event) => set('cause', event.currentTarget.value)}
            />
            <TextArea
                label={words.playerFix}
                value={draft.playerFix}
                maxLength={4000}
                rows={2}
                onChange={(event) => set('playerFix', event.currentTarget.value)}
            />
            <TextArea
                label={words.serverFix}
                hint={words.textHint}
                value={draft.serverFix}
                maxLength={4000}
                rows={2}
                onChange={(event) => set('serverFix', event.currentTarget.value)}
            />
            <TextField
                label={words.blames}
                hint={words.blamesHint}
                value={draft.blames}
                spellCheck={false}
                onChange={(event) => set('blames', event.currentTarget.value)}
            />
            <TextArea
                label={words.links}
                hint={words.linksHint}
                value={draft.links}
                rows={2}
                spellCheck={false}
                className="font-mono text-small"
                onChange={(event) => set('links', event.currentTarget.value)}
            />
            <div className="flex flex-col gap-1.5">
                <span className="text-ui font-medium text-ink" aria-hidden="true">
                    {words.confidence}
                </span>
                <Segmented
                    label={words.confidence}
                    choices={CONFIDENCES}
                    value={draft.confidence}
                    words={t.crashKnowledge.confidences}
                    onChange={(confidence) => set('confidence', confidence)}
                />
                <p className="text-small text-ink-3">{t.crashKnowledge.confidenceHint[draft.confidence]}</p>
            </div>
            {save.isError && <Notice tone="danger">{errorMessage(t, save.error)}</Notice>}
        </Dialog>
    );
}
