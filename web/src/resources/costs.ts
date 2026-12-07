import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useMemo } from 'react';

import { debugCostsQuery, debugStatusQuery } from '../api/debug';
import type { DebugCosts } from '../api/generated/DebugCosts';
import { Permission } from '../api/generated/Permission';
import type { ResourceCost } from '../api/generated/ResourceCost';
import type { ResourceRow } from '../api/generated/ResourceRow';
import { allows, useMe } from '../auth/me';
import { offBy } from '../debug/DebugFrame';

/** What measured a figure: the resource's Lua threads over the window, or the profiler's capture. */
export type CostSource = 'threads' | 'capture';

/** A resource's server time, in microseconds a second, with what measured it. */
export type Cost = { us: number; source: CostSource; of: ResourceCost };

export type Costs = { data: DebugCosts; byName: ReadonlyMap<string, ResourceCost> };

/**
 * The figure a resource shows: its threads' when the hook times them, else the capture's. A
 * resource that is not started costs nothing now, whatever it ran earlier in the window.
 */
export const costOf = (row: ResourceRow, costs: Costs | null): Cost | null => {
    const of = costs?.byName.get(row.name);
    if (of === undefined || row.state !== 'started') {
        return null;
    }
    if (of.threadsUs !== null) {
        return { us: of.threadsUs, source: 'threads', of };
    }
    return of.captureUs === null ? null : { us: of.captureUs, source: 'capture', of };
};

/** The most first; those without a figure after them, in the order they came. */
export const byCost = (rows: readonly ResourceRow[], costs: Costs | null): ResourceRow[] =>
    rows
        .map((row, index) => ({ row, index, us: costOf(row, costs)?.us ?? -1 }))
        .toSorted((a, b) => b.us - a.us || a.index - b.index)
        .map(({ row }) => row);

/**
 * What Debug measured of each resource, for an account that reads the diagnostics, once
 * `/debug/status` says Debug runs: while it is off, nothing is asked but that status. Null until a
 * resource has a figure, so that nothing shows of a cost nobody measured.
 */
export const useCosts = (listed: boolean): Costs | null => {
    const me = useMe();
    const client = useQueryClient();
    const readable = allows(me, Permission.DiagnosticsView);
    const status = useQuery({ ...debugStatusQuery, enabled: readable });
    const runs = status.data !== undefined && status.data.state !== 'off';
    const costs = useQuery({ ...debugCostsQuery, enabled: readable && runs && listed });
    const turnedOff = offBy(costs.error) !== null;

    // Turned off since the status was read: the status is asked again, and says so.
    useEffect(() => {
        if (turnedOff) {
            void client.invalidateQueries({ queryKey: debugStatusQuery.queryKey });
        }
    }, [client, turnedOff]);

    const data = readable && runs && listed && costs.status === 'success' ? costs.data : null;
    return useMemo(
        () =>
            data === null || data.resources.length === 0
                ? null
                : { data, byName: new Map(data.resources.map((row) => [row.resource, row])) },
        [data],
    );
};
