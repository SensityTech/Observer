import { infiniteQueryOptions } from '@tanstack/react-query';

import { auditSearch } from './audit';
import { getJson } from './client';
import type { NodeAuditFilter } from './generated/NodeAuditFilter';
import type { NodeAuditPage } from './generated/NodeAuditPage';

const PAGE_SIZE = 50;

/** Every node's audit log as the hub keeps it, latest first. */
export const nodeAuditQuery = (filter: NodeAuditFilter) =>
    infiniteQueryOptions({
        queryKey: ['audit', 'nodes', filter],
        queryFn: ({ pageParam, signal }) =>
            getJson<NodeAuditPage>(
                `/audit/nodes${auditSearch({ ...filter, before: pageParam, limit: PAGE_SIZE })}`,
                signal,
            ),
        initialPageParam: undefined as number | undefined,
        getNextPageParam: (page) => page.next ?? undefined,
    });
