import { useQueryClient } from '@tanstack/react-query';

import { allRecordings } from '../api/recordings';
import { useTopic } from '../live/context';

/** Reads the recordings and the marks again whenever `server.recordings` says they changed. */
export function useRecordingsLive(enabled = true) {
    const client = useQueryClient();
    useTopic(
        'server.recordings',
        {
            event: () => void client.invalidateQueries(allRecordings),
        },
        enabled,
    );
}
