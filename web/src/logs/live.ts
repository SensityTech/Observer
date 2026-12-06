import type { LogBatch } from '../api/generated/LogBatch';
import type { LogsLive } from '../api/generated/LogsLive';
import { useTopic } from '../live/context';

type Handlers = {
    /** The newest line each topic held when it started. */
    latest: (snapshot: LogsLive) => void;
    lines: (batch: LogBatch) => void;
};

/**
 * The lines as they are written, the private channels' too when `private`: they come on a topic of
 * their own, which only that permission opens.
 */
export const useLogLines = ({ latest, lines }: Handlers, withPrivate: boolean) => {
    useTopic('server.logs', { snapshot: latest, event: lines });
    useTopic('server.logs.private', { snapshot: latest, event: lines }, withPrivate);
};
