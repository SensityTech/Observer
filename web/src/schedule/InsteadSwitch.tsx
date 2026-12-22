import { useId } from 'react';

import { Permission } from '../api/generated/Permission';
import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import { allows, useMe } from '../auth/me';
import { Switch } from '../components/Switch';
import { useI18n } from '../i18n/I18nProvider';
import { useNow } from '../lib/useNow';
import { dueAt, replaceable } from './plan';
import { useZoned } from './useZoned';

/**
 * Whether a single restart takes the place of the schedule's next one, and what becomes of that one
 * either way. Nothing to choose with an interval, which counts from the single restart, or without
 * the right to change the schedule: what will happen is said all the same.
 */
export function InsteadSwitch({
    schedule,
    checked,
    onChange,
}: {
    schedule: ScheduleStatus;
    checked: boolean;
    onChange: (checked: boolean) => void;
}) {
    const { t, format } = useI18n();
    const words = t.schedule.planner;
    const permitted = allows(useMe(), Permission.ScheduleManage);
    const { moment } = useZoned(schedule.zone);
    const now = useNow(60_000);
    const id = useId();
    const next = replaceable(schedule);
    if (next === null) {
        return null;
    }
    const when = moment(dueAt(next), now);
    if (schedule.settings.mode === 'interval') {
        return (
            <p className="text-small text-ink-3">
                {permitted ? words.insteadOfInterval(when) : words.standings.startsOver()}
            </p>
        );
    }
    if (!permitted) {
        const { skipAfterStart } = schedule.settings;
        let said = words.standings.before(when);
        if (schedule.oneOff?.replaces === next.at) {
            said = words.standings.instead(when);
        } else if (skipAfterStart > 0) {
            said = words.beforeUnlessSoon(when, format.duration(skipAfterStart * 60));
        }
        return <p className="text-small text-ink-3">{said}</p>;
    }
    return (
        <label htmlFor={id} className="flex cursor-pointer items-start gap-3">
            <Switch
                id={id}
                checked={checked}
                aria-labelledby={`${id}-name`}
                aria-describedby={`${id}-about`}
                onChange={(event) => onChange(event.target.checked)}
            />
            <span className="flex min-w-0 flex-1 flex-col">
                <span id={`${id}-name`} className="text-ui font-medium text-ink">
                    {words.instead}
                </span>
                <span id={`${id}-about`} className="text-small text-ink-3">
                    {checked ? words.insteadAbout(when) : words.standings.before(when)}
                </span>
            </span>
        </label>
    );
}
