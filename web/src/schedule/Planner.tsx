import { useMutation } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { ArrowRight, ChevronDown, SkipForward, Undo2, X } from 'lucide-react';
import { useRef, useState, type ComponentProps, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import type { OneOffRequest } from '../api/generated/OneOffRequest';
import { Permission } from '../api/generated/Permission';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import { cancelOnce, delayNext, restartOnce, restoreSkipped, skipNext } from '../api/schedule';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { Popover } from '../components/Popover';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { secondsUntil, useNow } from '../lib/useNow';
import { useServerStatus } from '../server/context';
import { InsteadSwitch } from './InsteadSwitch';
import { OnceDialog, type Begun } from './OnceDialog';
import { dueAt, onceBlocked, replacing, skippedByHand, standingOf } from './plan';
import { ReasonField } from './ReasonField';
import { useZoned } from './useZoned';

const IN_MINUTES = [5, 10, 15, 30, 60];
const LATER_MINUTES = [5, 15, 30, 60];
const MEGABYTE = 1024 * 1024;

/** Five amounts on a line; on a phone, three and two, wide enough for a thumb and for French. */
const AMOUNTS = 'grid grid-cols-5 gap-1.5 max-md:flex max-md:flex-wrap max-md:gap-2';
const AMOUNT = 'px-0 max-md:flex-[1_1_30%]';

type Asked = {
    key: string;
    call: () => Promise<ScheduleStatus>;
    /** What it did, for who does not see the panel change. */
    done: (status: ScheduleStatus) => string;
};

/** Keeps the focus while what it asked for is on its way, which a disabled button would drop. */
function Press({
    busy,
    className,
    onClick,
    ...props
}: Omit<ComponentProps<typeof Button>, 'size' | 'pending' | 'disabled'> & { busy: boolean }) {
    return (
        <Button
            size="sm"
            aria-disabled={busy || undefined}
            className={cn(busy && 'opacity-45', className)}
            onClick={busy ? undefined : onClick}
            {...props}
        />
    );
}

/**
 * Restarts FXServer in a few minutes, or moves the schedule's next restart, in one press each. What
 * is planned comes first, with how it stands with the schedule and the way back.
 */
function RestartPlanner({
    schedule,
    onLeave,
    onAnotherTime,
}: {
    schedule: ScheduleStatus;
    onLeave: () => void;
    /** With what the dialog that asks the time starts from. */
    onAnotherTime: (begun: Begun) => void;
}) {
    const { t, format } = useI18n();
    const words = t.schedule.planner;
    const me = useMe();
    const { status: server } = useServerStatus();
    const now = useNow();
    const { moment, note, elsewhere } = useZoned(schedule.zone);
    const [instead, setInstead] = useState(true);
    /** The reason as typed; null until then, for that of the one planned. */
    const [typed, setTyped] = useState<string | null>(null);
    const [said, setSaid] = useState('');
    const action = useMutation({
        mutationFn: ({ call }: Asked) => call(),
        onMutate: () => setSaid(''),
        onSuccess: (status, { done }) => setSaid(done(status)),
    });
    const pending = (key: string) => action.isPending && action.variables?.key === key;

    const canPlan = allows(me, Permission.ScheduleManage);
    const canRestart = allows(me, Permission.ServerControl);
    const blocked = onceBlocked(t, server, canRestart);
    const { next, oneOff, settings } = schedule;
    const skipped = skippedByHand(schedule);
    const standing = standingOf(schedule);
    const planned = ({ oneOff: one }: ScheduleStatus) =>
        one === null ? '' : t.schedule.planned(moment(one.at, now));
    const reasonChanged = oneOff !== null && typed !== null && typed.trim() !== (oneOff.message ?? '');
    // Kept by Observer, it is nothing typed any more: the field shows what anyone makes of it next.
    if (oneOff !== null && typed !== null && typed === (oneOff.message ?? '')) {
        setTyped(null);
    }

    const plan = async (request: OneOffRequest) => {
        const status = await restartOnce({ ...request, ...(typed === null ? {} : { message: typed }) });
        // As Observer keeps it, for the field to match the restart planned.
        setTyped(status.oneOff?.message ?? '');
        return status;
    };
    const restartIn = (minutes: number) =>
        action.mutate({
            key: `in ${minutes}`,
            // Planned again, it keeps the place of the one it had.
            call: () =>
                plan({
                    inMinutes: minutes,
                    ...(oneOff === null ? replacing(schedule, instead, canPlan) : {}),
                }),
            done: planned,
        });
    const saveReason = () =>
        action.mutate({ key: 'reason', call: () => plan({}), done: () => t.schedule.reasonSaved });
    const later = (minutes: number) =>
        action.mutate({
            key: `later ${minutes}`,
            call: () => delayNext(minutes),
            done: (status) => t.schedule.delayed(status.next === null ? '' : moment(status.next.at, now)),
        });
    const skip = (when: string) =>
        action.mutate({ key: 'skip', call: skipNext, done: () => t.schedule.skipped(when) });
    const restore = (when: string) =>
        action.mutate({ key: 'restore', call: restoreSkipped, done: () => t.schedule.restored(when) });

    let other = null;
    if (standing !== null) {
        const when = moment(dueAt(standing.other), now);
        const offered = canPlan && standing.standing !== 'startsOver';
        other = {
            text: words.standings[standing.standing](when),
            control:
                offered && standing.standing === 'instead' ? (
                    <Press icon={Undo2} busy={pending('restore')} onClick={() => restore(when)}>
                        {words.restore(when)}
                    </Press>
                ) : offered && skipped === undefined ? (
                    <Press icon={SkipForward} busy={pending('skip')} onClick={() => skip(when)}>
                        {words.skip(when)}
                    </Press>
                ) : null,
        };
    }

    return (
        <div className="flex flex-col gap-3.5">
            <output className="sr-only">{said}</output>
            {oneOff !== null && (
                <div className="flex flex-col gap-2.5 border-b border-line pb-3.5">
                    <div className="flex flex-col gap-0.5">
                        <p className="flex items-baseline gap-2.5 tabular-nums">
                            <span className="font-mono text-state text-ink">{moment(oneOff.at, now)}</span>
                            <span className="text-ui text-ink-2">
                                {t.status.inTime(format.elapsed(secondsUntil(oneOff.at, now)))}
                            </span>
                        </p>
                        <p className="text-small text-ink-3">
                            {oneOff.memory === null
                                ? t.schedule.oneOff(oneOff.by)
                                : t.schedule.oneOffMemory(
                                      format.bytes(oneOff.memory.bytes),
                                      format.bytes(oneOff.memory.limitMb * MEGABYTE),
                                  )}{' '}
                            {other?.text}
                        </p>
                        {blocked !== null && oneOff.message !== null && (
                            <p className="text-small wrap-anywhere text-ink-2">
                                {t.schedule.reasonGiven(oneOff.message)}
                            </p>
                        )}
                    </div>
                    {(canRestart || other?.control) && (
                        <div className="flex flex-wrap gap-2">
                            {canRestart && (
                                <Press
                                    icon={X}
                                    busy={pending('cancel')}
                                    onClick={() =>
                                        action.mutate({
                                            key: 'cancel',
                                            call: cancelOnce,
                                            done: () => t.schedule.cancelled,
                                        })
                                    }
                                >
                                    {words.cancel}
                                </Press>
                            )}
                            {other?.control}
                        </div>
                    )}
                </div>
            )}
            {blocked === null && (
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        if (reasonChanged && !pending('reason')) {
                            saveReason();
                        }
                    }}
                >
                    <ReasonField
                        value={typed ?? oneOff?.message ?? ''}
                        onChange={setTyped}
                        // Never undefined: the field would be laid out anew, and lose the focus as one types.
                        beside={
                            reasonChanged && (
                                <Press type="submit" busy={pending('reason')}>
                                    {t.schedule.reasonSave}
                                </Press>
                            )
                        }
                    />
                </form>
            )}
            {blocked === null ? (
                <fieldset className="flex min-w-0 flex-col gap-2.5">
                    <legend className="sr-only">{oneOff === null ? words.restartIn : words.changeTo}</legend>
                    <div className="flex items-baseline justify-between gap-3">
                        <span className="text-ui font-medium text-ink" aria-hidden="true">
                            {oneOff === null ? words.restartIn : words.changeTo}
                        </span>
                        <button
                            type="button"
                            className="rounded-sm text-small text-ink-2 underline-offset-2 hover:text-ink hover:underline max-md:min-h-11"
                            onClick={() =>
                                onAnotherTime({ reason: typed, instead: oneOff === null ? instead : null })
                            }
                        >
                            {words.anotherTime}
                        </button>
                    </div>
                    <div className={AMOUNTS}>
                        {IN_MINUTES.map((minutes) => (
                            <Press
                                key={minutes}
                                className={AMOUNT}
                                busy={pending(`in ${minutes}`)}
                                onClick={() => restartIn(minutes)}
                            >
                                {format.duration(minutes * 60)}
                            </Press>
                        ))}
                    </div>
                    {oneOff === null && (
                        <InsteadSwitch schedule={schedule} checked={instead} onChange={setInstead} />
                    )}
                </fieldset>
            ) : (
                <p className="text-small text-ink-3">{blocked}</p>
            )}
            {canPlan && oneOff === null && (
                <ScheduledNext
                    schedule={schedule}
                    now={now}
                    pending={pending}
                    onLater={later}
                    onSkip={skip}
                    onRestore={restore}
                />
            )}
            {action.isError && <Notice tone="danger">{errorMessage(t, action.error)}</Notice>}
            <div className="flex flex-col gap-1.5 border-t border-line pt-3 text-small text-ink-3">
                {(next !== null || oneOff !== null || blocked === null) && (
                    <p>{settings.warnings.length === 0 ? words.untold : words.told(settings.warnings)}</p>
                )}
                {elsewhere(now) && <p>{note(now)}</p>}
                <Link
                    to="/schedule"
                    className="inline-flex items-center gap-1.5 self-start font-medium text-ink underline-offset-2 hover:underline max-md:min-h-11"
                    onClick={onLeave}
                >
                    {words.all}
                    <ArrowRight size={14} strokeWidth={1.5} aria-hidden="true" />
                </Link>
            </div>
        </div>
    );
}

/** The schedule's own next restart: later, skipped, or back once it was skipped. */
function ScheduledNext({
    schedule,
    now,
    pending,
    onLater,
    onSkip,
    onRestore,
}: {
    schedule: ScheduleStatus;
    now: number;
    pending: (key: string) => boolean;
    onLater: (minutes: number) => void;
    onSkip: (when: string) => void;
    onRestore: (when: string) => void;
}) {
    const { t, format } = useI18n();
    const words = t.schedule.planner;
    const { moment } = useZoned(schedule.zone);
    const skipped = skippedByHand(schedule);
    const back = skipped === undefined ? null : moment(dueAt(skipped), now);
    const next = schedule.next === null ? null : moment(schedule.next.at, now);

    return (
        <>
            {back !== null && (
                <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2 border-t border-line pt-3.5">
                    <p className="text-small text-ink-2">{t.schedule.skipped(back)}</p>
                    <Press icon={Undo2} busy={pending('restore')} onClick={() => onRestore(back)}>
                        {t.schedule.restore}
                    </Press>
                </div>
            )}
            {next !== null && (
                <fieldset className="flex min-w-0 flex-col gap-2 border-t border-line pt-3.5">
                    <legend className="sr-only">{words.scheduledFor(next)}</legend>
                    <span className="text-ui font-medium text-ink" aria-hidden="true">
                        {words.scheduledFor(next)}
                    </span>
                    <div className={AMOUNTS}>
                        {LATER_MINUTES.map((minutes) => (
                            <Press
                                key={minutes}
                                className={AMOUNT}
                                busy={pending(`later ${minutes}`)}
                                onClick={() => onLater(minutes)}
                            >
                                {words.later(format.duration(minutes * 60))}
                            </Press>
                        ))}
                        {back === null && (
                            <Press className={AMOUNT} busy={pending('skip')} onClick={() => onSkip(next)}>
                                {t.schedule.skip}
                            </Press>
                        )}
                    </div>
                </fieldset>
            )}
        </>
    );
}

/** The next restart of the status card, `children`, as the button that opens the planner under it. */
export function PlannerButton({ schedule, children }: { schedule: ScheduleStatus; children: ReactNode }) {
    const { t } = useI18n();
    const [choosing, setChoosing] = useState<Begun | null>(null);
    const panel = useRef<HTMLDialogElement>(null);
    return (
        <>
            <Popover
                panel={panel}
                label={t.schedule.planner.title}
                width={392}
                buttonClassName="-mx-1.5 inline-flex h-7 items-center gap-1.5 rounded-sm px-1.5 transition-colors hover:bg-hover aria-expanded:bg-hover"
                trigger={
                    <>
                        <span>{children}</span>
                        <span className="sr-only">, {t.schedule.planner.open}</span>
                        <ChevronDown size={14} strokeWidth={1.5} className="text-ink-3" aria-hidden="true" />
                    </>
                }
            >
                <RestartPlanner
                    schedule={schedule}
                    onLeave={() => panel.current?.hidePopover()}
                    onAnotherTime={(begun) => {
                        panel.current?.hidePopover();
                        setChoosing(begun);
                    }}
                />
            </Popover>
            {/* Out of the status card, whose type and spacing it would take. */}
            {choosing !== null &&
                createPortal(
                    <OnceDialog schedule={schedule} begun={choosing} onClose={() => setChoosing(null)} />,
                    document.body,
                )}
        </>
    );
}

/** The planner as a dialog, from the phone's menu of actions. */
export function PlannerDialog({ schedule, onClose }: { schedule: ScheduleStatus; onClose: () => void }) {
    const { t } = useI18n();
    const [choosing, setChoosing] = useState<Begun | null>(null);
    if (choosing !== null) {
        return <OnceDialog schedule={schedule} begun={choosing} onClose={onClose} />;
    }
    return (
        <Dialog
            title={t.schedule.planner.title}
            onClose={onClose}
            focusField={false}
            footer={
                <Button tone="ghost" onClick={onClose}>
                    {t.common.close}
                </Button>
            }
        >
            <RestartPlanner schedule={schedule} onLeave={onClose} onAnotherTime={setChoosing} />
        </Dialog>
    );
}
