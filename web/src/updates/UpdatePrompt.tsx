import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Download } from 'lucide-react';
import { useState } from 'react';

import type { Release } from '../api/generated/Release';
import type { UpdateJob } from '../api/generated/UpdateJob';
import type { UpdatesView } from '../api/generated/UpdatesView';
import type { UpdateWhen } from '../api/generated/UpdateWhen';
import { changeUpdateSettings, declineUpdate, installUpdate, updatesQuery } from '../api/updates';
import { Button } from '../components/Button';
import { CheckRow } from '../components/CheckRow';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useServerStatus } from '../server/context';
import { isRunning } from '../server/state';
import { ReleaseFacts, ReleaseNotes, useRestartTime } from './UpdatesCard';

/** The release whose window the owner put off, until the panel is opened again. */
const LATER = 'observer.updatePrompt.later';
/** The release the owner read once it installs by itself, which needs nothing more of them. */
const SEEN = 'observer.updatePrompt.seen';

const kept = (storage: Storage, key: string) => {
    try {
        return storage.getItem(key);
    } catch {
        return null;
    }
};

const keep = (storage: Storage, key: string, version: string) => {
    try {
        storage.setItem(key, version);
    } catch {
        // Storage refused: the window comes back at the next visit, which is harmless.
    }
};

/**
 * For the owner, over any page: a newer release with what it changes, to install now or at the next
 * scheduled restart, to put off, or to decline for good. One that installs by itself says when.
 */
export function UpdatePrompt() {
    const updates = useQuery(updatesQuery);
    const [closed, setClosed] = useState<string | null>(null);
    const view = updates.data;
    const release = view?.available ?? null;
    if (view === undefined || release === null || closed === release.version) {
        return null;
    }
    const version = release.version;
    const job = view.job?.state === 'running' ? view.job : null;
    const offered =
        view.blocked === null &&
        release.asset !== null &&
        release.signed &&
        view.heldBack?.version !== version &&
        (job === null || (job.automatic && job.version === version));
    if (!offered || kept(sessionStorage, LATER) === version) {
        return null;
    }
    if (job !== null && kept(localStorage, SEEN) === version) {
        return null;
    }
    return job === null ? (
        <Offer view={view} release={release} onClose={() => setClosed(version)} />
    ) : (
        <Planned view={view} release={release} job={job} onClose={() => setClosed(version)} />
    );
}

type PromptProps = { view: UpdatesView; release: Release; onClose: () => void };

function useDecline(version: string, onClose: () => void) {
    const client = useQueryClient();
    return useMutation({
        mutationFn: () => declineUpdate({ version }),
        onSuccess: (next) => {
            client.setQueryData(updatesQuery.queryKey, next);
            onClose();
        },
    });
}

function Offer({ view, release, onClose }: PromptProps) {
    const { t } = useI18n();
    const words = t.updates.prompt;
    const client = useQueryClient();
    const { status } = useServerStatus();
    const restartTime = useRestartTime();
    const running = status !== null && isRunning(status.state);
    const restartAt = running ? view.nextRestartAt : null;
    const choices: UpdateWhen[] = restartAt === null ? ['now'] : ['scheduledRestart', 'now'];
    const [chosen, setChosen] = useState<UpdateWhen>('scheduledRestart');
    const when = choices.includes(chosen) ? chosen : 'now';
    const [alsoAuto, setAlsoAuto] = useState(false);
    const version = release.version;
    const install = useMutation({
        mutationFn: async () => {
            const installed = await installUpdate({ version, when });
            return alsoAuto ? changeUpdateSettings({ autoInstall: true }) : installed;
        },
        onSuccess: (next) => {
            client.setQueryData(updatesQuery.queryKey, next);
            onClose();
        },
    });
    const decline = useDecline(version, onClose);
    const later = () => {
        keep(sessionStorage, LATER, version);
        onClose();
    };
    const about = !running
        ? t.updates.whenAbout.stopped
        : when === 'scheduledRestart' && restartAt !== null
          ? t.updates.whenAbout.scheduledRestart(restartTime(restartAt))
          : t.updates.whenAbout.now;
    const failed = install.error ?? decline.error;

    return (
        <Dialog
            title={words.title(version)}
            className="max-w-2xl"
            closeOnBackdrop={false}
            focusField={false}
            onClose={later}
            onSubmit={() => install.mutate()}
            footer={
                <>
                    <Button tone="ghost" onClick={later}>
                        {words.later}
                    </Button>
                    <Button pending={decline.isPending} onClick={() => decline.mutate()}>
                        {words.decline}
                    </Button>
                    <Button type="submit" tone="ink" icon={Download} pending={install.isPending}>
                        {t.updates.install(version)}
                    </Button>
                </>
            }
        >
            <p>{words.intro(view.current, version)}</p>
            <ReleaseFacts release={release} current={view.current} />
            <ReleaseNotes release={release} />
            {running && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                    <span className="text-meta text-ink-3">{t.updates.when}</span>
                    <Segmented
                        label={t.updates.when}
                        choices={choices}
                        value={when}
                        words={t.updates.whenWords}
                        onChange={setChosen}
                    />
                </div>
            )}
            <p className="text-small text-ink-2">{about}</p>
            {running && restartAt === null && <p className="text-small text-ink-3">{t.updates.noRestart}</p>}
            {!view.autoInstall && (
                <CheckRow
                    label={words.alsoAuto}
                    description={t.settings.items.autoInstall.about}
                    checked={alsoAuto}
                    onChange={setAlsoAuto}
                />
            )}
            <p className="text-small text-ink-3">{t.updates.rollbackNote}</p>
            {failed !== null && <Notice tone="danger">{errorMessage(t, failed)}</Notice>}
        </Dialog>
    );
}

function Planned({ view, release, job, onClose }: PromptProps & { job: UpdateJob }) {
    const { t } = useI18n();
    const words = t.updates.prompt;
    const restartTime = useRestartTime();
    const decline = useDecline(release.version, onClose);
    const seen = () => {
        keep(localStorage, SEEN, release.version);
        onClose();
    };
    return (
        <Dialog
            title={words.title(release.version)}
            className="max-w-2xl"
            closeOnBackdrop={false}
            focusField={false}
            onClose={seen}
            footer={
                <>
                    <Button pending={decline.isPending} onClick={() => decline.mutate()}>
                        {words.decline}
                    </Button>
                    <Button tone="ink" onClick={seen}>
                        {words.ok}
                    </Button>
                </>
            }
        >
            <p>
                {job.restartAt === null
                    ? words.byItselfNone(release.version)
                    : words.byItself(release.version, restartTime(job.restartAt))}
            </p>
            <ReleaseFacts release={release} current={view.current} />
            <ReleaseNotes release={release} />
            <p className="text-small text-ink-3">{t.updates.rollbackNote}</p>
            {decline.isError && <Notice tone="danger">{errorMessage(t, decline.error)}</Notice>}
        </Dialog>
    );
}
