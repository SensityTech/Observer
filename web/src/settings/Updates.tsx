import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useState } from 'react';

import { ApiError } from '../api/client';
import type { UpdateSettings } from '../api/generated/UpdateSettings';
import type { UpdatesView } from '../api/generated/UpdatesView';
import { changeUpdateSettings, updatesQuery } from '../api/updates';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useRestartTime } from '../updates/UpdatesCard';
import { useDraft } from './draft';
import { keyboardLeft, SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLoading, GroupNotice, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

const LINK = 'font-medium text-ink underline-offset-2 hover:underline';

/**
 * How Observer's own releases install: by the owner's hand on the About page, or by themselves at
 * the next scheduled restart, with what that plans now.
 */
export function UpdateSettings() {
    const { t } = useI18n();
    const words = t.settings.updates;
    const updates = useQuery(updatesQuery);
    const off = updates.error instanceof ApiError && updates.error.code === 'feature_disabled';

    return (
        <>
            <CategoryHead category="updates" />
            {off && (
                <Notice>
                    {words.off}{' '}
                    <Link to="/settings/$category" params={{ category: 'features' }} className={LINK}>
                        {words.turnOn}
                    </Link>
                </Notice>
            )}
            {updates.isError && !off && (
                <Notice tone="danger">
                    {words.loadFailed} {errorMessage(t, updates.error)}
                </Notice>
            )}
            {updates.isPending && <CategoryLoading />}
            {updates.data && (
                <SettingsForm>
                    <AutoInstallForm view={updates.data} />
                </SettingsForm>
            )}
        </>
    );
}

function AutoInstallForm({ view }: { view: UpdatesView }) {
    const { t } = useI18n();
    const words = t.settings.updates;
    const client = useQueryClient();
    const { draft, setDraft, discard, kept } = useDraft({ autoInstall: view.autoInstall });
    const { autoInstall } = draft;
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [asking, setAsking] = useState(false);
    const save = useMutation({
        mutationFn: (sent: UpdateSettings) => changeUpdateSettings(sent),
        onMutate: () => setOutcome(null),
        onSuccess: (next, sent) => {
            setAsking(false);
            client.setQueryData(updatesQuery.queryKey, next);
            kept(sent, { autoInstall: next.autoInstall });
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => {
            setAsking(false);
            setOutcome({ tone: 'danger', message: errorMessage(t, error) });
        },
    });
    const changed = autoInstall !== view.autoInstall;
    // Turned on, releases replace Observer's executable without a click: the owner reads that first.
    useSection({
        changed: changed ? ['autoInstall'] : [],
        pending: save.isPending,
        save: () => (autoInstall ? setAsking(true) : save.mutate(draft)),
        discard: () => {
            discard();
            if (keyboardLeft()) {
                setOutcome({ tone: 'success', message: words.discarded });
            }
        },
    });

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={words.group}>
                {view.blocked !== null && (
                    <GroupNotice>
                        <Notice tone="warning" live={false}>
                            {t.updates.blocked[view.blocked]}
                        </Notice>
                    </GroupNotice>
                )}
                <SettingRow id="autoInstall" field changed={changed}>
                    {(ids) => (
                        <>
                            <Switch
                                id={ids.control}
                                aria-describedby={ids.about}
                                checked={autoInstall}
                                onChange={(event) => setDraft({ autoInstall: event.target.checked })}
                            />
                            {view.autoInstall && !changed && <Planned view={view} />}
                        </>
                    )}
                </SettingRow>
            </SettingsGroup>
            {asking && (
                <Dialog
                    title={words.confirmTitle}
                    role="alertdialog"
                    onClose={() => setAsking(false)}
                    footer={
                        <>
                            <Button onClick={() => setAsking(false)}>{t.common.cancel}</Button>
                            <Button tone="ink" pending={save.isPending} onClick={() => save.mutate(draft)}>
                                {words.confirm}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-pretty text-ink-2">{t.settings.items.autoInstall.about}</p>
                    <p className="text-small text-pretty text-ink-3">{words.confirmNote}</p>
                </Dialog>
            )}
        </div>
    );
}

/** What turning it on plans now: the install under way, the restart a release would wait for, or the release left to the owner. */
function Planned({ view }: { view: UpdatesView }) {
    const { t } = useI18n();
    const words = t.settings.updates;
    const restartTime = useRestartTime();
    const job = view.job?.state === 'running' && view.job.automatic ? view.job : null;
    const held =
        view.heldBack !== null && view.available?.version === view.heldBack.version ? view.heldBack : null;
    const said =
        job !== null
            ? job.step !== 'wait'
                ? words.underWay(job.version)
                : job.restartAt === null
                  ? words.plannedNoRestart(job.version)
                  : words.planned(job.version, restartTime(job.restartAt))
            : held !== null
              ? t.updates.auto.heldBack[held.reason](held.version)
              : view.nextRestartAt === null
                ? words.noRestart
                : words.nextRestart(restartTime(view.nextRestartAt));
    return (
        <p className="text-small text-pretty text-ink-2">
            {said}
            {(job !== null || held !== null) && (
                <>
                    {' '}
                    <Link to="/about" hash="updates" className={LINK}>
                        {words.seeIt}
                    </Link>
                </>
            )}
        </p>
    );
}
