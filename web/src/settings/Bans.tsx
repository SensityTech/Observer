import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { ArrowDown, ArrowRight, ArrowUp, Pencil, Plus, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import {
    banTemplatesQuery,
    bansSettingsQuery,
    characters,
    ENDS_EXAMPLES,
    MAX_MESSAGE,
    MAX_TEMPLATES,
    MAX_TOKENS,
    saveBansSettings,
    STANDARD_MESSAGES,
} from '../api/bans';
import type { BansSettings as Settings } from '../api/generated/BansSettings';
import type { BanTemplate } from '../api/generated/BanTemplate';
import type { Language } from '../api/generated/Language';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import {
    A_DAY,
    draftMinutes,
    draftOf,
    LengthField,
    type LengthDraft,
    NoSuchLength,
    ReasonField,
    reasonFits,
} from '../bans/fields';
import { Button, buttonVariants } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { FieldError, inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { LANGUAGE_NAMES, LANGUAGES } from '../i18n/locales';
import { cn } from '../lib/cn';
import { fill } from '../lib/fill';
import { useDraft } from './draft';
import { SettingsForm, useSection } from './Form';
import { KickSettings } from './Kicks';
import { MessageEditor } from './MessageEditor';
import { CategoryHead, Segmented, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };
const PLACEHOLDERS = ['reason', 'ends', 'id', 'name', 'by'] as const;

/** A template of the draft, with a key of its own: the list is reordered, and two may read alike while typed. */
type Row = BanTemplate & { key: number };
type Draft = { message: string; language: Language; tokenMatches: string; templates: Row[] };
/** A template being added or edited, in a dialog outside the settings' form. */
type Asking = {
    template: BanTemplate | null;
    others: BanTemplate[];
    onSave: (template: BanTemplate) => void;
};
type Move = 'up' | 'down';

const draftFrom = (stored: Settings): Draft => ({
    message: stored.message,
    language: stored.language,
    tokenMatches: String(stored.tokenMatches),
    templates: stored.templates.map((template, key) => ({ ...template, key })),
});

const sameTemplate = (one: BanTemplate, other: BanTemplate | undefined) =>
    one.reason === other?.reason && one.minutes === other.minutes;

const tokensOf = (draft: Draft) =>
    /^\d+$/.test(draft.tokenMatches.trim()) ? Number(draft.tokenMatches.trim()) : Number.NaN;

const nextKey = (rows: Row[]) => 1 + Math.max(-1, ...rows.map((row) => row.key));

/** The standard message still as it came speaks the language chosen; one the owner wrote stays theirs. */
const speaking = (language: Language) => (current: Draft) => ({
    language,
    message:
        current.message.trim() === STANDARD_MESSAGES[current.language]
            ? STANDARD_MESSAGES[language]
            : current.message,
});

/**
 * What banned and kicked players read, how much of a ban a player must show to be refused, and the
 * reasons the ban dialog offers.
 */
export function BansSettings() {
    const { t } = useI18n();
    const me = useMe();
    const settings = useQuery(bansSettingsQuery);
    const [asking, setAsking] = useState<Asking | null>(null);
    return (
        <>
            <CategoryHead
                category="bans"
                aside={
                    allows(me, Permission.BansView) ? (
                        <Link
                            to="/bans"
                            className="inline-flex items-center gap-1.5 text-ui font-medium text-ink underline-offset-2 hover:underline max-md:min-h-11"
                        >
                            {t.settings.bans.openBans}
                            <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                        </Link>
                    ) : undefined
                }
            />
            {settings.isPending && (
                <section className="card">
                    <div className="card-body flex flex-col gap-3" aria-busy="true">
                        <span className="sr-only">{t.common.loading}</span>
                        <span className="skeleton w-1/3" />
                        <span className="skeleton w-1/2" />
                    </div>
                </section>
            )}
            {settings.isError && (
                <Notice tone="danger">
                    {t.settings.bans.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.data !== undefined && (
                <SettingsForm>
                    <BansForm stored={settings.data} onAsk={setAsking} />
                    <KickSettings />
                </SettingsForm>
            )}
            {asking !== null && (
                <TemplateDialog
                    asking={asking}
                    onClose={() => setAsking(null)}
                    onSave={(template) => {
                        asking.onSave(template);
                        setAsking(null);
                    }}
                />
            )}
        </>
    );
}

function BansForm({ stored, onAsk }: { stored: Settings; onAsk: (asking: Asking) => void }) {
    const { t } = useI18n();
    const words = t.settings.bans;
    const me = useMe();
    const client = useQueryClient();
    const canManage = allows(me, Permission.SettingsManage);
    const { draft, setDraft, discard, kept } = useDraft(draftFrom(stored));
    const [tried, setTried] = useState(false);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const tokens = tokensOf(draft);
    const messageProblem =
        draft.message.trim() === ''
            ? words.messageMissing
            : characters(draft.message.trim()) > MAX_MESSAGE
              ? words.messageTooLong(MAX_MESSAGE)
              : null;
    const tokensProblem =
        Number.isInteger(tokens) && tokens <= MAX_TOKENS ? null : words.tokensOutOfRange(MAX_TOKENS);
    const templatesChanged =
        draft.templates.length !== stored.templates.length ||
        draft.templates.some((template, index) => !sameTemplate(template, stored.templates[index]));
    const changed = [
        ...(draft.language !== stored.language ? (['refusalLanguage'] as const) : []),
        ...(draft.message !== stored.message ? (['refusalMessage'] as const) : []),
        ...(tokens !== stored.tokenMatches ? (['tokenMatches'] as const) : []),
        ...(templatesChanged ? (['banTemplates'] as const) : []),
    ];
    const save = useMutation({
        mutationFn: (sent: Draft) =>
            saveBansSettings({
                message: sent.message,
                language: sent.language,
                tokenMatches: tokensOf(sent),
                templates: sent.templates.map(({ reason, minutes }) => ({ reason, minutes })),
            }),
        onMutate: () => setOutcome(null),
        onSuccess: (saved, sent) => {
            client.setQueryData(bansSettingsQuery.queryKey, saved);
            client.setQueryData(banTemplatesQuery.queryKey, saved.templates);
            kept(sent, draftFrom(saved));
            setTried(false);
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    useSection({
        changed: canManage ? changed : [],
        pending: save.isPending,
        save: () => {
            setTried(true);
            if (messageProblem === null && tokensProblem === null) {
                save.mutate(draft);
            }
        },
        discard: () => {
            discard();
            setTried(false);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    const controls = useRef(new Map<string, HTMLButtonElement>());
    const addButton = useRef<HTMLButtonElement>(null);
    /** Where the keyboard goes once the list changed under it: a control of a row, or the Add button. */
    const focusNext = useRef<string | null>(null);
    const control = (name: string) => (button: HTMLButtonElement | null) => {
        if (button === null) {
            controls.current.delete(name);
        } else {
            controls.current.set(name, button);
        }
    };
    useEffect(() => {
        const name = focusNext.current;
        if (name === null) {
            return;
        }
        focusNext.current = null;
        const target = controls.current.get(name);
        (target === undefined || target.disabled ? addButton.current : target)?.focus();
    });
    const move = (index: number, way: Move) => {
        const to = way === 'up' ? index - 1 : index + 1;
        const rows = [...draft.templates];
        const [row, other] = [rows[index], rows[to]];
        if (row === undefined || other === undefined) {
            return;
        }
        rows[index] = other;
        rows[to] = row;
        // At an end of the list its own arrow goes off: the other one takes the keyboard.
        const atEnd = way === 'up' ? to === 0 : to === rows.length - 1;
        focusNext.current = `${atEnd ? (way === 'up' ? 'down' : 'up') : way} ${row.key}`;
        setDraft({ templates: rows });
    };
    const remove = (index: number) => {
        const next = draft.templates[index + 1] ?? draft.templates[index - 1];
        focusNext.current = next === undefined ? 'add' : `remove ${next.key}`;
        setDraft({ templates: draft.templates.filter((_, each) => each !== index) });
    };
    const ask = (row: Row | null) =>
        onAsk({
            template: row,
            others: draft.templates.filter((each) => each.key !== row?.key),
            onSave: (template) =>
                // Found by what it says: a colleague may have moved or removed it since it opened.
                setDraft(({ templates }) => ({
                    templates:
                        row !== null && templates.some((each) => sameTemplate(each, row))
                            ? templates.map((each) =>
                                  sameTemplate(each, row) ? { ...template, key: each.key } : each,
                              )
                            : [...templates, { ...template, key: nextKey(templates) }],
                })),
        });
    const full = draft.templates.length >= MAX_TEMPLATES;
    const ends = ENDS_EXAMPLES[draft.language];

    return (
        <fieldset disabled={!canManage} className="flex min-w-0 flex-col gap-4">
            {!canManage && <Notice>{words.readOnly}</Notice>}
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={words.bans}>
                <SettingRow id="refusalLanguage" changed={canManage && changed.includes('refusalLanguage')}>
                    {(ids) => (
                        <>
                            <Segmented
                                ids={ids}
                                name="refusalLanguage"
                                choices={LANGUAGES}
                                words={LANGUAGE_NAMES}
                                value={draft.language}
                                onChange={(language) => setDraft(speaking(language))}
                            />
                            <p className="text-small text-ink-3">{words.endsReads(ends.at, ends.never)}</p>
                        </>
                    )}
                </SettingRow>
                <SettingRow
                    id="refusalMessage"
                    field
                    changed={canManage && changed.includes('refusalMessage')}
                >
                    {(ids) => (
                        <MessageEditor
                            ids={ids}
                            value={draft.message}
                            onChange={(message) => setDraft({ ...draft, message })}
                            placeholders={PLACEHOLDERS}
                            insertLabel={words.insert}
                            problem={tried ? messageProblem : null}
                            previewLabel={words.preview}
                            preview={fill(draft.message.trim(), {
                                reason: words.example.reason,
                                ends: ends.at,
                                id: words.example.code,
                                name: words.example.name,
                                by: words.example.by,
                            })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="tokenMatches" field changed={canManage && changed.includes('tokenMatches')}>
                    {(ids) => (
                        <>
                            <input
                                id={ids.control}
                                type="number"
                                inputMode="numeric"
                                min={0}
                                max={MAX_TOKENS}
                                className={cn(inputClass, 'max-w-32')}
                                aria-invalid={(tried && tokensProblem !== null) || undefined}
                                aria-describedby={
                                    tried && tokensProblem !== null
                                        ? `${ids.control}-error ${ids.about}`
                                        : ids.about
                                }
                                value={draft.tokenMatches}
                                onChange={(event) => setDraft({ ...draft, tokenMatches: event.target.value })}
                            />
                            {tried && tokensProblem !== null && (
                                <FieldError id={`${ids.control}-error`}>{tokensProblem}</FieldError>
                            )}
                        </>
                    )}
                </SettingRow>
                <SettingRow id="banTemplates" changed={canManage && changed.includes('banTemplates')}>
                    {(ids) => (
                        <fieldset
                            aria-labelledby={ids.label}
                            aria-describedby={ids.about}
                            className="flex min-w-0 flex-col gap-3"
                        >
                            {draft.templates.length === 0 ? (
                                <p className="text-small text-ink-3">{words.noTemplates}</p>
                            ) : (
                                <ol
                                    aria-label={words.templates}
                                    className="flex flex-col rounded-box border border-line"
                                >
                                    {draft.templates.map((template, index) => (
                                        <TemplateRow
                                            key={template.key}
                                            template={template}
                                            first={index === 0}
                                            last={index === draft.templates.length - 1}
                                            control={control}
                                            onMove={(way) => move(index, way)}
                                            onEdit={() => ask(template)}
                                            onRemove={() => remove(index)}
                                        />
                                    ))}
                                </ol>
                            )}
                            <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                                <Button
                                    ref={addButton}
                                    icon={Plus}
                                    className="max-md:flex-1"
                                    disabled={full}
                                    onClick={() => ask(null)}
                                >
                                    {words.addTemplate}
                                </Button>
                                {full && (
                                    <p className="text-small text-ink-3">
                                        {words.templatesFull(MAX_TEMPLATES)}
                                    </p>
                                )}
                            </div>
                        </fieldset>
                    )}
                </SettingRow>
            </SettingsGroup>
        </fieldset>
    );
}

/** A template of the list: its reason, its length, and what moves, edits or removes it. */
function TemplateRow({
    template,
    first,
    last,
    control,
    onMove,
    onEdit,
    onRemove,
}: {
    template: Row;
    first: boolean;
    last: boolean;
    control: (name: string) => (button: HTMLButtonElement | null) => void;
    onMove: (way: Move) => void;
    onEdit: () => void;
    onRemove: () => void;
}) {
    const { t } = useI18n();
    const words = t.settings.bans;
    const length = t.bans.lengthOf(template.minutes);
    // Two templates may share a reason: their lengths tell their buttons apart.
    const name = t.bans.dialog.templateOption(template.reason, length);
    const icon = buttonVariants({ size: 'icon-sm', tone: 'ghost' });
    return (
        <li className="flex flex-wrap items-center justify-end gap-x-2 gap-y-1 border-b border-line py-1.5 pr-1.5 pl-3 last:border-b-0">
            <span className="min-w-0 flex-[1_1_8rem] text-ui text-ink [overflow-wrap:anywhere]">
                {template.reason}
            </span>
            <Chip tone={template.minutes === null ? 'danger' : 'neutral'}>{length}</Chip>
            <span className="flex">
                <button
                    ref={control(`up ${template.key}`)}
                    type="button"
                    className={icon}
                    aria-label={words.moveUp(name)}
                    disabled={first}
                    onClick={() => onMove('up')}
                >
                    <ArrowUp size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
                <button
                    ref={control(`down ${template.key}`)}
                    type="button"
                    className={icon}
                    aria-label={words.moveDown(name)}
                    disabled={last}
                    onClick={() => onMove('down')}
                >
                    <ArrowDown size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
                <button type="button" className={icon} aria-label={words.editTemplate(name)} onClick={onEdit}>
                    <Pencil size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
                <button
                    ref={control(`remove ${template.key}`)}
                    type="button"
                    className={icon}
                    aria-label={words.removeTemplate(name)}
                    onClick={onRemove}
                >
                    <X size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
            </span>
        </li>
    );
}

/** A template's reason and length. What it saves joins the draft: the settings' save bar keeps it. */
function TemplateDialog({
    asking,
    onClose,
    onSave,
}: {
    asking: Asking;
    onClose: () => void;
    onSave: (template: BanTemplate) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.bans.templateDialog;
    const { template, others } = asking;
    const [reason, setReason] = useState(template?.reason ?? '');
    const [length, setLength] = useState<LengthDraft>(template === null ? A_DAY : draftOf(template.minutes));
    const [tried, setTried] = useState(false);
    const minutes = draftMinutes(length);
    const reasonWrong = !reasonFits(reason);
    const listed =
        minutes !== undefined &&
        others.some((each) => sameTemplate({ reason: reason.trim(), minutes }, each));
    return (
        <Dialog
            title={template === null ? words.add : words.edit}
            onClose={onClose}
            closeOnBackdrop={reason === (template?.reason ?? '')}
            onSubmit={() => {
                setTried(true);
                if (minutes !== undefined && !reasonWrong && !listed) {
                    onSave({ reason: reason.trim(), minutes });
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink">
                        {template === null ? words.submitAdd : words.submitEdit}
                    </Button>
                </>
            }
        >
            <ReasonField
                value={reason}
                hint={words.reasonHint}
                error={
                    tried && reasonWrong
                        ? t.bans.dialog.reasonMissing
                        : tried && listed
                          ? words.listed
                          : undefined
                }
                onChange={setReason}
            />
            <div className="flex flex-col gap-2">
                <p className="text-ui font-medium text-ink" aria-hidden="true">
                    {t.bans.dialog.length}
                </p>
                <LengthField
                    label={t.bans.dialog.length}
                    draft={length}
                    invalid={tried && minutes === undefined}
                    onChange={setLength}
                />
                {minutes === undefined && <NoSuchLength tried={tried} />}
            </div>
            <p className="text-small text-ink-3">{words.kept}</p>
        </Dialog>
    );
}
