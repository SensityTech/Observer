import { useMutation } from '@tanstack/react-query';
import { RotateCw } from 'lucide-react';
import { useId, useState } from 'react';

import { Permission } from '../api/generated/Permission';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import { restartOnce } from '../api/schedule';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { InsteadSwitch } from './InsteadSwitch';
import { replacing } from './plan';
import { ReasonField } from './ReasonField';
import { minuteOf } from './times';

const PRESETS = [5, 10, 15, 30];
const MAX_MINUTES = 1440;

/** What was typed and chosen before the dialog opened; null leaves what the one planned has. */
export type Begun = { reason: string | null; instead: boolean | null };

const AFRESH: Begun = { reason: null, instead: null };

/** Plans a single restart at a time of one's own, in place of the schedule's next one or besides it. */
export function OnceDialog({
    schedule,
    begun = AFRESH,
    onClose,
    onPlanned,
}: {
    schedule: ScheduleStatus;
    begun?: Begun;
    onClose: () => void;
    onPlanned?: (status: ScheduleStatus) => void;
}) {
    const { t } = useI18n();
    const permitted = allows(useMe(), Permission.ScheduleManage);
    const [mode, setMode] = useState<'in' | 'at'>('in');
    const [minutes, setMinutes] = useState('15');
    const [time, setTime] = useState('');
    // One planned besides the schedule's next restart stays so until told otherwise.
    const [instead, setInstead] = useState(
        begun.instead ?? (schedule.oneOff === null || schedule.oneOff.replaces !== null),
    );
    const [reason, setReason] = useState(begun.reason);
    const [problem, setProblem] = useState<string | null>(null);
    const hint = useId();
    const plan = useMutation({
        mutationFn: () =>
            restartOnce({
                ...(mode === 'in' ? { inMinutes: Number(minutes) } : { at: time.slice(0, 5) }),
                ...replacing(schedule, instead, permitted),
                ...(reason === null ? {} : { message: reason }),
            }),
        onSuccess: (status) => {
            onPlanned?.(status);
            onClose();
        },
    });

    return (
        <Dialog
            title={t.schedule.onceTitle}
            onClose={onClose}
            closeOnBackdrop={false}
            onSubmit={() => {
                // Said here, by the field: Observer would refuse these as a malformed request.
                const count = Number(minutes);
                if (
                    mode === 'in' &&
                    (minutes.trim() === '' || !Number.isInteger(count) || count < 1 || count > MAX_MINUTES)
                ) {
                    setProblem(t.schedule.onceRange);
                } else if (mode === 'at' && minuteOf(time.slice(0, 5)) === null) {
                    setProblem(t.schedule.onceTimeRequired);
                } else {
                    plan.mutate();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" icon={RotateCw} pending={plan.isPending}>
                        {t.schedule.onceSubmit}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-4">
                <Segmented
                    legend={t.schedule.onceWhen}
                    name="once-mode"
                    options={[
                        { value: 'in', label: t.schedule.onceIn },
                        { value: 'at', label: t.schedule.onceAt },
                    ]}
                    value={mode}
                    onChange={(next) => {
                        setMode(next);
                        setProblem(null);
                    }}
                />
                {mode === 'in' ? (
                    <div className="flex flex-col gap-2">
                        <TextField
                            label={t.schedule.onceMinutes}
                            describedBy={hint}
                            type="number"
                            inputMode="numeric"
                            min={1}
                            max={MAX_MINUTES}
                            value={minutes}
                            error={problem ?? undefined}
                            onChange={(event) => {
                                setMinutes(event.target.value);
                                setProblem(null);
                            }}
                        />
                        <div className="flex flex-wrap gap-2">
                            {PRESETS.map((preset) => (
                                <Button
                                    key={preset}
                                    size="sm"
                                    tone={String(preset) === minutes ? 'ink' : 'secondary'}
                                    aria-pressed={String(preset) === minutes}
                                    className="max-md:flex-1"
                                    onClick={() => {
                                        setMinutes(String(preset));
                                        setProblem(null);
                                    }}
                                >
                                    {t.schedule.onceMinutesShort(preset)}
                                </Button>
                            ))}
                        </div>
                    </div>
                ) : (
                    <TextField
                        label={t.schedule.onceTime}
                        describedBy={hint}
                        hint={schedule.zone}
                        type="time"
                        className="max-w-48"
                        inputClassName="font-mono"
                        value={time}
                        error={problem ?? undefined}
                        onChange={(event) => {
                            setTime(event.target.value);
                            setProblem(null);
                        }}
                    />
                )}
                <ReasonField value={reason ?? schedule.oneOff?.message ?? ''} onChange={setReason} />
                <InsteadSwitch schedule={schedule} checked={instead} onChange={setInstead} />
                <p id={hint} className="text-small text-ink-3">
                    {t.schedule.onceHint}
                </p>
                {plan.isError && <Notice tone="danger">{errorMessage(t, plan.error)}</Notice>}
            </div>
        </Dialog>
    );
}

function Segmented<T extends string>({
    legend,
    name,
    options,
    value,
    onChange,
}: {
    legend: string;
    name: string;
    options: { value: T; label: string }[];
    value: T;
    onChange: (value: T) => void;
}) {
    return (
        <fieldset className="flex min-w-0 flex-col">
            <legend className="mb-1.5 text-ui font-medium text-ink">{legend}</legend>
            <div className="inline-flex max-w-full gap-0.5 self-start rounded-control border border-line bg-surface-2 p-0.75">
                {options.map((option) => (
                    <label
                        key={option.value}
                        className="inline-flex h-6.5 cursor-pointer items-center justify-center rounded-[7px] px-2.5 text-small font-medium text-ink-3 transition-colors hover:text-ink has-checked:bg-raise has-checked:text-ink has-checked:shadow-[var(--elev-sm),0_0_0_1px_var(--line)] has-focus-visible:outline-2 has-focus-visible:outline-offset-1 has-focus-visible:outline-accent max-md:h-11 max-md:min-w-11 max-md:px-3.5"
                    >
                        <input
                            type="radio"
                            name={name}
                            value={option.value}
                            className="sr-only"
                            checked={value === option.value}
                            onChange={() => onChange(option.value)}
                        />
                        {option.label}
                    </label>
                ))}
            </div>
        </fieldset>
    );
}
