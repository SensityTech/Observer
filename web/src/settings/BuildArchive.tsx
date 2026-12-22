import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { archiveSettingsIssues, buildArchiveQuery, saveArchiveSettings } from '../api/buildArchive';
import { ApiError } from '../api/client';
import type { ArchiveSettings } from '../api/generated/ArchiveSettings';
import type { ArchiveSettingsIssue } from '../api/generated/ArchiveSettingsIssue';
import type { ArchiveStatus } from '../api/generated/ArchiveStatus';
import type { KeepMode } from '../api/generated/KeepMode';
import { useMe } from '../auth/me';
import { FieldError, inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { SettingId } from './catalog';
import { settled } from './draft';
import { useSection } from './Form';
import { SettingRow, SettingsGroup } from './Row';
import '../i18n/en/buildArchive';

type Outcome = { tone: 'success' | 'danger'; message: string };

const MODES: readonly KeepMode[] = ['off', 'current', 'every'];
const ROWS: Record<keyof ArchiveSettings, SettingId> = {
    mode: 'archiveMode',
    folder: 'archiveFolder',
    budgetGib: 'archiveBudget',
    rateMib: 'archiveRate',
};

/** Observer's build archive, shared by every server: which builds it keeps, where and within what. */
export function BuildArchiveSettings() {
    const { t } = useI18n();
    const archive = useQuery(buildArchiveQuery);
    const words = t.buildArchive;

    if (archive.data === undefined) {
        return (
            <SettingsGroup title={words.title}>
                <div className="flex flex-col gap-3 px-5 py-4 max-md:px-4" aria-busy={archive.isPending}>
                    {archive.isPending ? (
                        <>
                            <span className="sr-only">{words.loading}</span>
                            <span className="skeleton w-1/3" />
                            <span className="skeleton w-1/2" />
                        </>
                    ) : (
                        <p className="text-ink-3">{errorMessage(t, archive.error)}</p>
                    )}
                </div>
            </SettingsGroup>
        );
    }
    return <ArchiveForm status={archive.data} />;
}

function ArchiveForm({ status }: { status: ArchiveStatus }) {
    const { t } = useI18n();
    const me = useMe();
    const queryClient = useQueryClient();
    const words = t.buildArchive;
    const canEdit = me.isOwner;
    const [shown, setShown] = useState({ settings: status.settings, version: status.version });
    const [draft, setDraft] = useState<ArchiveSettings>(status.settings);
    const [issues, setIssues] = useState<ArchiveSettingsIssue[]>([]);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const changed = (Object.keys(draft) as (keyof ArchiveSettings)[]).filter(
        (key) => JSON.stringify(draft[key]) !== JSON.stringify(shown.settings[key]),
    );
    const stale = status.version !== shown.version;
    if (stale && changed.length === 0) {
        setShown({ settings: status.settings, version: status.version });
        setDraft(status.settings);
    }
    const save = useMutation({
        mutationFn: (sent: ArchiveSettings) =>
            saveArchiveSettings({ settings: sent, version: shown.version }),
        onMutate: () => {
            setOutcome(null);
            setIssues([]);
        },
        onSuccess: (saved, sent) => {
            queryClient.setQueryData(buildArchiveQuery.queryKey, saved);
            setShown({ settings: saved.settings, version: saved.version });
            setDraft((current) => settled(current, sent, saved.settings));
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'invalid_archive_settings') {
                setIssues(archiveSettingsIssues(error.params));
            }
            setOutcome({ tone: 'danger', message: errorMessage(t, error) });
        },
    });

    useSection({
        changed: canEdit ? changed.map((key) => ROWS[key]) : [],
        pending: save.isPending,
        save: () => {
            // Whole numbers in range, as Observer checks them.
            const local: ArchiveSettingsIssue[] = [];
            if (!Number.isInteger(draft.budgetGib) || draft.budgetGib < 0 || draft.budgetGib > 10_000) {
                local.push({ field: 'budgetGib', problem: 'outOfRange' });
            }
            if (!Number.isInteger(draft.rateMib) || draft.rateMib < 1 || draft.rateMib > 1000) {
                local.push({ field: 'rateMib', problem: 'outOfRange' });
            }
            if (local.length > 0) {
                setOutcome(null);
                setIssues(local);
                return;
            }
            save.mutate(draft);
        },
        discard: () => {
            setShown({ settings: status.settings, version: status.version });
            setDraft(status.settings);
            setIssues([]);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    const issueOf = (field: ArchiveSettingsIssue['field']) => {
        const found = issues.find((issue) => issue.field === field);
        return found === undefined ? undefined : words.problems[found.problem];
    };
    const is = (key: keyof ArchiveSettings) => canEdit && changed.includes(key);
    const number = (key: 'budgetGib' | 'rateMib', unit: string, min: number, max: number) => (
        <SettingRow id={ROWS[key]} field changed={is(key)}>
            {(ids) => (
                <>
                    <span className="flex items-center gap-2">
                        <input
                            id={ids.control}
                            type="number"
                            inputMode="numeric"
                            min={min}
                            max={max}
                            className={cn(inputClass, 'max-w-32')}
                            aria-invalid={issueOf(key) ? true : undefined}
                            aria-describedby={issueOf(key) ? `${ids.control}-error ${ids.about}` : ids.about}
                            value={String(draft[key])}
                            onChange={(event) => setDraft({ ...draft, [key]: Number(event.target.value) })}
                        />
                        <span className="text-ui text-ink-3">{unit}</span>
                    </span>
                    {issueOf(key) && <FieldError id={`${ids.control}-error`}>{issueOf(key)}</FieldError>}
                </>
            )}
        </SettingRow>
    );

    return (
        <fieldset disabled={!canEdit} className="flex min-w-0 flex-col gap-4">
            <SettingsGroup title={words.title}>
                {!canEdit && (
                    <div className="px-5 pt-4 max-md:px-4">
                        <Notice>{words.ownerOnly}</Notice>
                    </div>
                )}
                {stale && changed.length > 0 && (
                    <div className="px-5 pt-4 max-md:px-4">
                        <Notice tone="warning">{words.changedElsewhere}</Notice>
                    </div>
                )}
                {outcome !== null && (
                    <div className="px-5 pt-4 max-md:px-4">
                        <Notice tone={outcome.tone}>{outcome.message}</Notice>
                    </div>
                )}
                <SettingRow id="archiveMode" changed={is('mode')}>
                    {() => (
                        <Segmented
                            label={t.settings.items.archiveMode.label}
                            choices={MODES}
                            value={draft.mode}
                            words={words.modes}
                            onChange={(mode) => setDraft({ ...draft, mode })}
                        />
                    )}
                </SettingRow>
                {number('budgetGib', words.gib, 0, 10_000)}
                {number('rateMib', words.mibPerSecond, 1, 1000)}
                <SettingRow id="archiveFolder" field changed={is('folder')}>
                    {(ids) => (
                        <>
                            <input
                                id={ids.control}
                                className={cn(inputClass, 'max-w-xl font-mono text-ui')}
                                spellCheck={false}
                                autoCapitalize="none"
                                placeholder={words.defaultFolder}
                                aria-invalid={issueOf('folder') ? true : undefined}
                                aria-describedby={
                                    issueOf('folder') ? `${ids.control}-error ${ids.about}` : ids.about
                                }
                                value={draft.folder ?? ''}
                                onChange={(event) =>
                                    setDraft({
                                        ...draft,
                                        folder: event.target.value === '' ? null : event.target.value,
                                    })
                                }
                            />
                            {issueOf('folder') && (
                                <FieldError id={`${ids.control}-error`}>{issueOf('folder')}</FieldError>
                            )}
                            {status.folder !== null && (
                                <p className="text-small text-ink-3">
                                    {status.folderPending
                                        ? words.folderPending(status.folder)
                                        : words.folderInUse(status.folder)}
                                </p>
                            )}
                        </>
                    )}
                </SettingRow>
            </SettingsGroup>
        </fieldset>
    );
}
