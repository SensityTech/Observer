import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Clapperboard, Ellipsis, Pin, Play, ScanEye, Trash2, TriangleAlert, Video } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { Permission } from '../api/generated/Permission';
import { shortLicence } from '../api/players';
import { marksQuery, recordingsQuery, type Recording, type RecordingMark } from '../api/recordings';
import { allows, useMe } from '../auth/me';
import { Button, buttonVariants } from '../components/Button';
import { Card } from '../components/Card';
import { Chip } from '../components/Chip';
import { Menu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { PHONE, useMedia } from '../lib/useMedia';
import { useWhen } from '../lib/useWhen';
import { DeleteDialog, useKeep, useUnmark, type Outcome } from '../recordings/actions';
import { useRecordingsLive } from '../recordings/live';
import { clock, nameOf, titleOf } from '../recordings/words';

type Filter = 'all' | 'kept';

/** The deaths recorded on this server, newest first, and the players whose game keeps its last minutes. */
export function RecordingsPage() {
    const { t, format } = useI18n();
    const words = t.recordings;
    const me = useMe();
    const phone = useMedia(PHONE);
    const canManage = allows(me, Permission.RecordingsManage);
    const list = useQuery(recordingsQuery);
    const [filter, setFilter] = useState<Filter>('all');
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [deleting, setDeleting] = useState<Recording | null>(null);
    const keep = useKeep(setOutcome);
    useRecordingsLive();

    const recordings = list.data?.recordings ?? [];
    const kept = recordings.filter((recording) => recording.kept);
    const shown = filter === 'kept' ? kept : recordings;
    const row = (recording: Recording) => ({
        recording,
        canManage,
        keeping: keep.isPending && keep.variables.recording.id === recording.id,
        onKeep: (value: boolean) => keep.mutate({ recording, kept: value }),
        onDelete: () => setDeleting(recording),
    });

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">
                    {words.title} <span className="gloss">{words.gloss}</span>
                </h1>
            </div>
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <Card
                id="recordings-list"
                icon={Clapperboard}
                title={words.list}
                meta={
                    list.data === undefined || phone
                        ? undefined
                        : words.listMeta(recordings.length, list.data.keep, format.bytes(list.data.usedBytes))
                }
                aside={
                    <Segmented
                        label={words.show}
                        choices={['all', 'kept'] as const}
                        words={words.filters}
                        counts={
                            list.data === undefined
                                ? undefined
                                : { all: format.number(recordings.length), kept: format.number(kept.length) }
                        }
                        value={filter}
                        onChange={setFilter}
                    />
                }
                flush
            >
                {list.isPending && <Loading />}
                {list.isError && (
                    <div className="p-5 max-md:p-4">
                        <Notice tone="danger">
                            {words.loadFailed} {errorMessage(t, list.error)}
                        </Notice>
                    </div>
                )}
                {list.isSuccess && shown.length === 0 && (
                    <p className="px-5 py-6 text-small text-ink-3 max-md:px-4">
                        {filter === 'kept' ? words.emptyKept : words.empty}
                    </p>
                )}
                {shown.length > 0 &&
                    (phone ? (
                        <ul>
                            {shown.map((recording) => (
                                <PhoneRow key={recording.id} {...row(recording)} />
                            ))}
                        </ul>
                    ) : (
                        <div className={table.scroll}>
                            <table className={table.table}>
                                <thead>
                                    <tr>
                                        <th className={table.th}>{words.columns.when}</th>
                                        <th className={table.th}>{words.columns.victim}</th>
                                        <th className={table.th}>{words.columns.killer}</th>
                                        <th className={table.th}>{words.columns.views}</th>
                                        <th className={table.th}>{words.columns.length}</th>
                                        <th className={table.th}>
                                            <span className="sr-only">{words.columns.actions}</span>
                                        </th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {shown.map((recording) => (
                                        <TableRow key={recording.id} {...row(recording)} />
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    ))}
                {list.data !== undefined && (
                    <p className="border-t border-line bg-bg-subtle px-5 py-2.5 text-small text-ink-3 max-md:px-4">
                        {words.retention(list.data.keep)}
                    </p>
                )}
            </Card>
            <Marks onDone={setOutcome} />
            {deleting !== null && (
                <DeleteDialog
                    recording={deleting}
                    onClose={() => setDeleting(null)}
                    onDeleted={(message) => {
                        setDeleting(null);
                        setOutcome({ tone: 'success', message });
                    }}
                />
            )}
        </div>
    );
}

function Loading() {
    const { t } = useI18n();
    return (
        <div className="flex flex-col gap-2 p-5 max-md:p-4" aria-busy="true">
            <span className="sr-only">{t.common.loading}</span>
            <div className="skeleton h-10 rounded-sm" />
            <div className="skeleton h-10 rounded-sm" />
            <div className="skeleton h-10 rounded-sm" />
        </div>
    );
}

type RowProps = {
    recording: Recording;
    canManage: boolean;
    keeping: boolean;
    onKeep: (kept: boolean) => void;
    onDelete: () => void;
};

function Views({ recording }: { recording: Recording }) {
    const { t } = useI18n();
    const words = t.recordings;
    return (
        <span className="flex flex-wrap items-center gap-1">
            {recording.parts.map((role) => (
                <Chip key={role} icon={Video}>
                    {words.roles[role]}
                </Chip>
            ))}
            {!recording.complete && (
                <span title={words.incompleteHint}>
                    <Chip tone="warning" icon={TriangleAlert}>
                        {words.incomplete}
                    </Chip>
                </span>
            )}
        </span>
    );
}

function Actions({ recording, canManage, keeping, onKeep, onDelete }: RowProps) {
    const { t } = useI18n();
    const words = t.recordings;
    const title = titleOf(t, recording);
    return (
        <span className="flex items-center justify-end gap-1">
            {canManage ? (
                <button
                    type="button"
                    aria-pressed={recording.kept}
                    aria-label={words.keepName(title)}
                    title={recording.kept ? words.keptHint : words.keep}
                    disabled={keeping}
                    onClick={() => onKeep(!recording.kept)}
                    className={cn(
                        buttonVariants({ tone: 'ghost', size: 'icon-sm' }),
                        'flex-none',
                        recording.kept ? 'bg-accent-soft text-accent-ink hover:bg-accent-soft' : 'text-ink-3',
                    )}
                >
                    <Pin size={14} strokeWidth={1.5} aria-hidden="true" />
                </button>
            ) : (
                recording.kept && (
                    <span className="grid size-8 place-items-center text-accent-ink" title={words.keptHint}>
                        <Pin size={14} strokeWidth={1.5} aria-hidden="true" />
                        <span className="sr-only">{words.keptHint}</span>
                    </span>
                )
            )}
            <Link
                to="/recordings/$id"
                params={{ id: recording.id }}
                aria-label={words.playName(title)}
                className={buttonVariants({ size: 'sm' })}
            >
                <Play size={14} strokeWidth={1.5} aria-hidden="true" />
                {words.play}
            </Link>
            {canManage && (
                <Menu
                    label={words.more(title)}
                    buttonClassName={cn(
                        buttonVariants({ tone: 'ghost', size: 'icon-sm' }),
                        'flex-none text-ink-3',
                    )}
                    items={[{ label: words.delete, icon: Trash2, danger: true, onSelect: onDelete }]}
                    placement="below-end"
                >
                    <Ellipsis size={16} strokeWidth={1.5} aria-hidden="true" />
                </Menu>
            )}
        </span>
    );
}

function When({ at, children }: { at: string; children?: ReactNode }) {
    const when = useWhen()(at);
    return (
        <>
            <div className={table.mono}>{when.time}</div>
            <div className={table.sub}>
                {when.day}
                {children}
            </div>
        </>
    );
}

function TableRow(props: RowProps) {
    const { t, format } = useI18n();
    const { recording } = props;
    return (
        <tr className={table.row}>
            <td className={table.td}>
                <When at={recording.at} />
            </td>
            <td className={table.td}>
                <div className="text-ink">{nameOf(t, recording.victim)}</div>
            </td>
            <td className={table.td}>
                {recording.killer === null ? (
                    <div className="text-ink-3">{t.recordings.noKiller}</div>
                ) : (
                    <div className="text-ink">{nameOf(t, recording.killer)}</div>
                )}
                {recording.cause !== null && (
                    <div className={cn(table.sub, 'font-mono')}>{recording.cause}</div>
                )}
            </td>
            <td className={table.td}>
                <Views recording={recording} />
            </td>
            <td className={table.td}>
                <div className={table.mono}>{clock(recording.seconds * 1_000_000)}</div>
                <div className={table.sub}>{format.bytes(recording.bytes)}</div>
            </td>
            <td className={table.td}>
                <Actions {...props} />
            </td>
        </tr>
    );
}

function PhoneRow(props: RowProps) {
    const { t } = useI18n();
    const { recording } = props;
    const when = useWhen()(recording.at);
    return (
        <li className="flex flex-col gap-2 border-b border-line px-4 py-3 last:border-b-0">
            <div className="flex items-start gap-3">
                <div className="min-w-0 flex-1">
                    <div className="text-ui text-ink [overflow-wrap:anywhere]">{titleOf(t, recording)}</div>
                    <div className={table.sub}>
                        <span>{when.inline}</span>·<span>{clock(recording.seconds * 1_000_000)}</span>
                    </div>
                </div>
                <Actions {...props} />
            </div>
            <Views recording={recording} />
        </li>
    );
}

function Marks({ onDone }: { onDone: (outcome: Outcome) => void }) {
    const { t } = useI18n();
    const words = t.recordings.marks;
    const me = useMe();
    const phone = useMedia(PHONE);
    const canManage = allows(me, Permission.RecordingsManage);
    const marks = useQuery(marksQuery);
    const unmark = useUnmark(onDone);
    const stop = (mark: RecordingMark) => (
        <Button
            size="sm"
            aria-label={words.stopName(markName(mark))}
            pending={unmark.isPending && unmark.variables.license === mark.license}
            onClick={() => unmark.mutate({ license: mark.license, name: markName(mark) })}
        >
            {phone ? words.stopShort : words.stop}
        </Button>
    );
    return (
        <Card
            id="recordings-marks"
            icon={ScanEye}
            title={words.title}
            meta={marks.data === undefined || phone ? undefined : words.meta(marks.data.length)}
            flush
        >
            {marks.isPending && <Loading />}
            {marks.isError && (
                <div className="p-5 max-md:p-4">
                    <Notice tone="danger">
                        {words.loadFailed} {errorMessage(t, marks.error)}
                    </Notice>
                </div>
            )}
            {marks.isSuccess && marks.data.length === 0 && (
                <p className="px-5 py-6 text-small text-ink-3 max-md:px-4">{words.none}</p>
            )}
            {marks.isSuccess &&
                marks.data.length > 0 &&
                (phone ? (
                    <ul>
                        {marks.data.map((mark) => (
                            <li
                                key={mark.license}
                                className="flex items-start gap-3 border-b border-line px-4 py-3 last:border-b-0"
                            >
                                <div className="min-w-0 flex-1">
                                    <div className="text-ui">
                                        <MarkName mark={mark} />
                                    </div>
                                    <MarkedWhen mark={mark} />
                                    {mark.note !== null && (
                                        <div className="mt-1 text-small text-ink-2 [overflow-wrap:anywhere]">
                                            {mark.note}
                                        </div>
                                    )}
                                </div>
                                {canManage && stop(mark)}
                            </li>
                        ))}
                    </ul>
                ) : (
                    <div className={table.scroll}>
                        <table className={table.table}>
                            <thead>
                                <tr>
                                    <th className={table.th}>{words.player}</th>
                                    <th className={table.th}>{words.marked}</th>
                                    <th className={table.th}>{words.note}</th>
                                    {canManage && (
                                        <th className={table.th}>
                                            <span className="sr-only">{t.recordings.columns.actions}</span>
                                        </th>
                                    )}
                                </tr>
                            </thead>
                            <tbody>
                                {marks.data.map((mark) => (
                                    <tr key={mark.license} className={table.row}>
                                        <td className={table.td}>
                                            <div>
                                                <MarkName mark={mark} />
                                            </div>
                                            <div className={cn(table.sub, 'font-mono')}>
                                                {shortLicence(mark.license)}
                                            </div>
                                        </td>
                                        <td className={table.td}>
                                            <MarkedWhen mark={mark} />
                                        </td>
                                        <td className={cn(table.td, '[overflow-wrap:anywhere]')}>
                                            {mark.note ?? <span className="text-ink-3">—</span>}
                                        </td>
                                        {canManage && (
                                            <td className={cn(table.td, 'text-right')}>{stop(mark)}</td>
                                        )}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                ))}
            <p className="border-t border-line bg-bg-subtle px-5 py-2.5 text-small text-ink-3 max-md:px-4">
                {words.footer}
            </p>
        </Card>
    );
}

const markName = (mark: RecordingMark) => mark.name ?? shortLicence(mark.license);

function MarkName({ mark }: { mark: RecordingMark }) {
    return mark.player === null ? (
        <span className="text-ink">{markName(mark)}</span>
    ) : (
        <Link
            to="/players/$id"
            params={{ id: String(mark.player) }}
            className="text-ink underline-offset-2 hover:underline"
        >
            {markName(mark)}
        </Link>
    );
}

function MarkedWhen({ mark }: { mark: RecordingMark }) {
    const { t } = useI18n();
    const when = useWhen()(mark.markedAt);
    return (
        <>
            <div className="text-ink-2">{when.inline}</div>
            <div className={table.sub}>{t.recordings.marks.by(mark.markedBy)}</div>
        </>
    );
}
