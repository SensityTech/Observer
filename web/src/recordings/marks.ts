import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';

import { Permission } from '../api/generated/Permission';
import { marksQuery, recordingsSettingsQuery } from '../api/recordings';
import { allows, useMe } from '../auth/me';
import { useRecordingsLive } from './live';

/**
 * The marked players by licence, for an account that may see them; null while unknown, as when the
 * recordings are off, so that nothing offers to mark anyone.
 */
export function useMarks() {
    const me = useMe();
    const allowed = allows(me, Permission.RecordingsView);
    const marks = useQuery({ ...marksQuery, enabled: allowed });
    useRecordingsLive(allowed);
    return useMemo(
        () => (marks.data === undefined ? null : new Map(marks.data.map((mark) => [mark.license, mark]))),
        [marks.data],
    );
}

/** How many minutes a marked player's game keeps, when the account may read the settings. */
export function useKeptMinutes() {
    const me = useMe();
    const settings = useQuery({ ...recordingsSettingsQuery, enabled: allows(me, Permission.SettingsView) });
    return settings.data?.minutes ?? null;
}
