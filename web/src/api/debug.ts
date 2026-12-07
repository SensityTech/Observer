import { queryOptions, type Query } from '@tanstack/react-query';

import { getJson, send } from './client';
import type { DebugBags } from './generated/DebugBags';
import type { DebugCosts } from './generated/DebugCosts';
import type { DebugEvents } from './generated/DebugEvents';
import type { DebugHttp } from './generated/DebugHttp';
import type { DebugProfiler } from './generated/DebugProfiler';
import type { DebugStatus } from './generated/DebugStatus';
import type { DebugThreads } from './generated/DebugThreads';
import type { DebugWindow } from './generated/DebugWindow';
import type { KnownHost } from './generated/KnownHost';
import type { ProfileDetail } from './generated/ProfileDetail';
import type { ProfileRequest } from './generated/ProfileRequest';
import { serverPath } from '../servers/current';

/** The resources report every second, and Observer totals them in slices of five. */
const EVERY_MS = 2_000;

/** A page asks again while it is live, and stops once its feature answers that it is off. */
const every =
    (live: boolean) =>
    ({ state }: Pick<Query, 'state'>) =>
        live && state.status !== 'error' ? EVERY_MS : false;

const COSTS_EVERY_MS = 5_000;

/** While Debug is off, how often a page asks again whether someone turned it on. */
const OFF_EVERY_MS = 10_000;

/** Whether Debug runs: the only Debug route that answers while it is off, so a page asks it first. */
export const debugStatusQuery = queryOptions({
    queryKey: ['debug', 'status'],
    queryFn: ({ signal }) => getJson<DebugStatus>(serverPath('/debug/status'), signal),
    refetchInterval: ({ state }) => (state.data?.state === 'off' ? OFF_EVERY_MS : false),
});

export const debugEventsQuery = (window: DebugWindow, live: boolean) =>
    queryOptions({
        queryKey: ['debug', 'events', window],
        queryFn: ({ signal }) => getJson<DebugEvents>(serverPath(`/debug/events?window=${window}`), signal),
        refetchInterval: every(live),
    });

export const debugBagsQuery = (window: DebugWindow, live: boolean) =>
    queryOptions({
        queryKey: ['debug', 'bags', window],
        queryFn: ({ signal }) => getJson<DebugBags>(serverPath(`/debug/bags?window=${window}`), signal),
        refetchInterval: every(live),
    });

export const debugHttpQuery = (window: DebugWindow, live: boolean) =>
    queryOptions({
        queryKey: ['debug', 'http', window],
        queryFn: ({ signal }) => getJson<DebugHttp>(serverPath(`/debug/http?window=${window}`), signal),
        refetchInterval: every(live),
    });

export const debugThreadsQuery = (window: DebugWindow, live: boolean) =>
    queryOptions({
        queryKey: ['debug', 'threads', window],
        queryFn: ({ signal }) => getJson<DebugThreads>(serverPath(`/debug/threads?window=${window}`), signal),
        refetchInterval: every(live),
    });

/** What each resource costs, beside the Resources page's list: once a slice of five seconds closes. */
export const debugCostsQuery = queryOptions({
    queryKey: ['debug', 'costs'],
    queryFn: ({ signal }) => getJson<DebugCosts>(serverPath('/debug/costs'), signal),
    refetchInterval: ({ state }) => (state.status === 'error' ? false : COSTS_EVERY_MS),
});

/** A capture under way is followed closely; otherwise new captures, someone else's too, show soon. */
export const debugProfilerQuery = queryOptions({
    queryKey: ['debug', 'profiler'],
    queryFn: ({ signal }) => getJson<DebugProfiler>(serverPath('/debug/profiler'), signal),
    refetchInterval: ({ state }) =>
        state.status === 'error' ? false : state.data?.capture != null ? 1_000 : 5_000,
});

/** A capture never changes once made. */
export const profileQuery = (id: number) =>
    queryOptions({
        queryKey: ['debug', 'profiler', id],
        queryFn: ({ signal }) => getJson<ProfileDetail>(serverPath(`/debug/profiler/${id}`), signal),
        staleTime: Infinity,
    });

export const startCapture = (request: ProfileRequest) =>
    send<DebugProfiler>('POST', serverPath('/debug/profiler'), request);

/** The owner knows why this resource calls this host: it stops showing as new. */
export const knowHost = (known: KnownHost) => send('POST', serverPath('/debug/http/known'), known);
