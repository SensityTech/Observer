import { useQueryClient } from '@tanstack/react-query';
import { createContext, use, useRef, useState, type ReactNode } from 'react';

import { catalogQuery } from '../api/artifacts';
import type { ArtifactsStatus } from '../api/generated/ArtifactsStatus';
import type { ServerProgram } from '../api/generated/ServerProgram';
import { ProgramWords } from '../i18n/program';
import { useTopic } from '../live/context';

type ArtifactsState = {
    /** Null until the topic's snapshot, and while the link is down. */
    status: ArtifactsStatus | null;
    /** The account holds none of the permissions the topic needs. */
    refused: boolean;
};

const ArtifactsContext = createContext<ArtifactsState>({ status: null, refused: false });

/**
 * Follows `server.artifacts` once for the whole shell, as the schedule is followed. A status of
 * another server program makes the catalog of the last one stale, and the words name it.
 */
export function ArtifactsProvider({ children }: { children: ReactNode }) {
    const queryClient = useQueryClient();
    const [state, setState] = useState<ArtifactsState>({ status: null, refused: false });
    const program = useRef<ServerProgram | null>(null);
    const take = (status: ArtifactsStatus) => {
        if (program.current !== null && program.current !== status.program) {
            void queryClient.invalidateQueries({ queryKey: catalogQuery.queryKey });
        }
        program.current = status.program;
        setState({ status, refused: false });
    };
    useTopic('server.artifacts', {
        snapshot: take,
        event: take,
        refused: () => setState({ status: null, refused: true }),
        cleared: () => setState((current) => ({ ...current, status: null })),
    });
    return (
        <ArtifactsContext value={state}>
            <ProgramWords program={state.status?.program ?? null}>{children}</ProgramWords>
        </ArtifactsContext>
    );
}

export const useArtifacts = () => use(ArtifactsContext);
