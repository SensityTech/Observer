import { useQuery } from '@tanstack/react-query';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { ArrowLeft, Pin, Trash2 } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { ApiError } from '../api/client';
import { Permission } from '../api/generated/Permission';
import { recordingQuery, type Recording } from '../api/recordings';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useWhen } from '../lib/useWhen';
import { DeleteDialog, useKeep, type Outcome } from '../recordings/actions';
import { useRecordingsLive } from '../recordings/live';
import { RecordingPlayer } from '../recordings/Player';
import { clock, titleOf } from '../recordings/words';

/** One recording: its views played on one clock, and keeping or deleting it. */
export function RecordingPage() {
    const { t } = useI18n();
    const words = t.recordings.player;
    const params = useParams({ strict: false });
    const id = params.id ?? '';
    const recording = useQuery(recordingQuery(id));
    useRecordingsLive();
    const gone = recording.error instanceof ApiError && recording.error.code === 'recording_not_found';

    let body: ReactNode;
    if (gone) {
        body = <Notice>{words.gone}</Notice>;
    } else if (recording.isPending) {
        body = (
            <div className="flex flex-col gap-5" aria-busy="true" aria-label={words.loading}>
                <div className="skeleton h-7 w-72" />
                <div className="skeleton h-96 w-full rounded-card" />
            </div>
        );
    } else if (recording.isError) {
        body = (
            <Notice tone="danger">
                {t.recordings.loadFailed} {errorMessage(t, recording.error)}
            </Notice>
        );
    } else {
        body = <Shown recording={recording.data} />;
    }

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <Link
                to="/recordings"
                className="inline-flex items-center gap-1.5 self-start rounded-xs text-ui text-ink-3 hover:text-ink max-md:min-h-11"
            >
                <ArrowLeft size={14} strokeWidth={1.5} aria-hidden="true" />
                {words.back}
            </Link>
            {body}
        </div>
    );
}

function Shown({ recording }: { recording: Recording }) {
    const { t, format } = useI18n();
    const words = t.recordings;
    const me = useMe();
    const navigate = useNavigate();
    const when = useWhen()(recording.at);
    const canManage = allows(me, Permission.RecordingsManage);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [deleting, setDeleting] = useState(false);
    const keep = useKeep(setOutcome);
    return (
        <>
            <div className="page-head">
                <h1 className="page-title [overflow-wrap:anywhere]">{titleOf(t, recording)}</h1>
                {canManage && (
                    <div className="flex flex-wrap items-center gap-3 max-md:w-full">
                        <Button
                            icon={Pin}
                            aria-pressed={recording.kept}
                            title={recording.kept ? words.keptHint : undefined}
                            pending={keep.isPending}
                            className={cn(
                                'max-md:flex-1',
                                recording.kept &&
                                    'border-transparent bg-accent-soft text-accent-ink hover:bg-accent-soft',
                            )}
                            onClick={() => keep.mutate({ recording, kept: !recording.kept })}
                        >
                            {words.keep}
                        </Button>
                        <Button icon={Trash2} className="max-md:flex-1" onClick={() => setDeleting(true)}>
                            {words.deleteSubmit}
                        </Button>
                    </div>
                )}
            </div>
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <dl className="flex flex-wrap gap-x-8 gap-y-2">
                <Fact term={words.player.facts.when}>{when.both}</Fact>
                {recording.cause !== null && <Fact term={words.player.facts.cause}>{recording.cause}</Fact>}
                <Fact term={words.player.facts.length}>{clock(recording.seconds * 1_000_000)}</Fact>
                <Fact term={words.player.facts.size}>{format.bytes(recording.bytes)}</Fact>
            </dl>
            {!recording.complete && <Notice tone="warning">{words.incompleteHint}</Notice>}
            <RecordingPlayer recording={recording} />
            <p className="text-meta text-ink-3">{words.player.privacy}</p>
            {deleting && (
                <DeleteDialog
                    recording={recording}
                    onClose={() => setDeleting(false)}
                    onDeleted={() => void navigate({ to: '/recordings' })}
                />
            )}
        </>
    );
}

function Fact({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex min-w-0 flex-col gap-0.5">
            <dt className="text-meta text-ink-3">{term}</dt>
            <dd className="font-mono text-small text-ink [overflow-wrap:anywhere]">{children}</dd>
        </div>
    );
}
