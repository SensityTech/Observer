import { useMutation } from '@tanstack/react-query';
import { ArchiveRestore, X } from 'lucide-react';
import { useState } from 'react';

import { cancelRestore, leftPartial, restoreCopy, storedCopies } from '../api/backups';
import type { BackupRun } from '../api/generated/BackupRun';
import type { DatabaseRestore } from '../api/generated/DatabaseRestore';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { SelectField } from '../components/SelectField';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useServerStatus } from '../server/context';

/**
 * Asks before a backup goes back over the database: what it overwrites and what it does first, the
 * copy it reads when there are several, and the database's name typed in. FXServer must be stopped,
 * which the server checks again.
 */
export function RestoreDialog({
    run,
    database,
    onClose,
    onStarted,
}: {
    run: BackupRun;
    /** The database the backup settings name now, which the restore writes over. */
    database: string;
    onClose: () => void;
    onStarted: () => void;
}) {
    const { t, format } = useI18n();
    const words = t.backups.restore;
    const { status } = useServerStatus();
    const copies = storedCopies(run);
    const [copy, setCopy] = useState(String(copies[0]?.id ?? ''));
    const [typed, setTyped] = useState('');
    const [failure, setFailure] = useState<string | null>(null);
    const start = useMutation({
        mutationFn: () => restoreCopy({ copy: Number(copy), confirm: typed }),
        onMutate: () => setFailure(null),
        onSuccess: onStarted,
        onError: (error) => setFailure(errorMessage(t, error)),
    });
    const when = format.timestamp(run.startedAt, { seconds: false });
    const running = status !== null && status.state !== 'stopped' && status.state !== 'crashLoop';
    const ready = typed === database && !running && copy !== '';

    return (
        <Dialog
            role="alertdialog"
            title={words.title(when)}
            onClose={onClose}
            closeOnBackdrop={false}
            onSubmit={() => {
                if (ready && !start.isPending) {
                    start.mutate();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button
                        type="submit"
                        tone="danger"
                        icon={ArchiveRestore}
                        pending={start.isPending}
                        disabled={!ready}
                    >
                        {words.submit}
                    </Button>
                </>
            }
        >
            {running && <Notice tone="warning">{words.stopFirst}</Notice>}
            <p className="text-pretty">{words.body(database, when)}</p>
            {run.database !== null && run.database !== database && (
                <Notice tone="warning">{words.otherDatabase(run.database, database)}</Notice>
            )}
            <ol className="flex list-decimal flex-col gap-1.5 pl-5 text-small text-pretty text-ink-2">
                {words.steps.map((step) => (
                    <li key={step}>{step}</li>
                ))}
            </ol>
            {copies.length > 1 && (
                <SelectField
                    label={words.from}
                    value={copy}
                    choices={copies.map((each) => ({ value: String(each.id), label: each.destination }))}
                    onChange={setCopy}
                />
            )}
            <TextField
                label={words.confirm(database)}
                hint={words.reauth}
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                inputClassName="font-mono text-ui"
                value={typed}
                onChange={(event) => setTyped(event.target.value)}
            />
            {failure !== null && <Notice tone="danger">{failure}</Notice>}
        </Dialog>
    );
}

/**
 * The restore under way, with its phase and how far it got and a way to stop it; or how the latest
 * one ended, until it is dismissed, with whether the database was changed.
 */
export function RestoreNotice({
    restore,
    canCancel,
    onCancelled,
    onDismiss,
}: {
    restore: DatabaseRestore;
    canCancel: boolean;
    onCancelled: () => void;
    onDismiss: () => void;
}) {
    const { t, format } = useI18n();
    const words = t.backups.restore;
    const [failure, setFailure] = useState<string | null>(null);
    const cancel = useMutation({
        mutationFn: cancelRestore,
        onMutate: () => setFailure(null),
        onSuccess: onCancelled,
        onError: (error) => setFailure(errorMessage(t, error)),
    });
    const when = format.timestamp(restore.backedUpAt, { seconds: false });
    const bytes = (value: number | null) => (value === null ? null : format.bytes(value));

    if (restore.outcome === null) {
        const amount =
            restore.phase === 'fetching'
                ? words.amount(format.bytes(restore.fetchedBytes), bytes(restore.fileBytes))
                : restore.phase === 'restoring'
                  ? words.amount(format.bytes(restore.restoredBytes), bytes(restore.sqlBytes))
                  : null;
        return (
            <Notice tone="warning" icon={ArchiveRestore} live={false}>
                <div className="flex flex-wrap items-start gap-x-3 gap-y-2">
                    <div className="flex min-w-0 flex-[1_1_18rem] flex-col gap-1">
                        <p>
                            {words.underWay(when, restore.database, words.phases[restore.phase])}
                            {amount !== null && ` ${amount}.`}
                        </p>
                        {canCancel && restore.phase === 'restoring' && <p>{words.cancelWrites}</p>}
                        {failure !== null && <p className="text-danger-ink">{failure}</p>}
                    </div>
                    {canCancel && (
                        <Button size="sm" pending={cancel.isPending} onClick={() => cancel.mutate()}>
                            {words.cancel}
                        </Button>
                    )}
                </div>
            </Notice>
        );
    }

    const partial = leftPartial(restore);
    const said = (() => {
        switch (restore.outcome) {
            case 'succeeded':
                return words.succeeded(when, restore.database);
            case 'failed':
                return words.failed(when, restore.error === null ? '' : t.backups.problems[restore.error]);
            case 'cancelled':
                return words.cancelled(when);
            case 'interrupted':
                return words.interrupted(when);
        }
    })();
    const tone = restore.outcome === 'succeeded' ? 'success' : partial ? 'danger' : 'warning';
    return (
        <Notice tone={tone}>
            <div className="flex items-start gap-3">
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <p className="text-pretty">{said}</p>
                    {restore.outcome !== 'succeeded' && <p>{partial ? words.partial : words.untouched}</p>}
                    {restore.errorDetail !== null && (
                        <p className="font-mono text-meta [overflow-wrap:anywhere]">{restore.errorDetail}</p>
                    )}
                </div>
                <button
                    type="button"
                    className="-m-1 rounded-sm p-1 max-md:-m-2.5 max-md:p-3"
                    aria-label={words.dismiss}
                    onClick={onDismiss}
                >
                    <X size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
            </div>
        </Notice>
    );
}
