import { createContext, use, useState, type ReactNode } from 'react';

import type { ScheduleStatus } from '../api/generated/ScheduleStatus';
import { useTopic } from '../live/context';

type ScheduleState = {
    /** Null until the topic's snapshot, and while the link is down. */
    schedule: ScheduleStatus | null;
    /** The last one known, for a window open on it to stay up while the link is down. */
    last: ScheduleStatus | null;
    /** The account holds none of the permissions the topic needs. */
    refused: boolean;
    /**
     * The zone server times read in, kept while the link is down so that they do not move; null
     * before the first snapshot and without the topic.
     */
    zone: string | null;
};

const NONE: ScheduleState = { schedule: null, last: null, refused: false, zone: null };

const known = (schedule: ScheduleStatus): ScheduleState => ({
    schedule,
    last: schedule,
    refused: false,
    zone: schedule.zone,
});

const ScheduleContext = createContext(NONE);

/** Follows `server.schedule` once for the whole shell, as the server's state is followed. */
export function ScheduleProvider({ children }: { children: ReactNode }) {
    const [state, setState] = useState(NONE);
    useTopic('server.schedule', {
        snapshot: (schedule) => setState(known(schedule)),
        event: (schedule) => setState(known(schedule)),
        refused: () => setState({ ...NONE, refused: true }),
        cleared: () => setState((current) => ({ ...current, schedule: null })),
    });
    return <ScheduleContext value={state}>{children}</ScheduleContext>;
}

export const useSchedule = () => use(ScheduleContext);
