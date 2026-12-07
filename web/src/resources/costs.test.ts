import { describe, expect, it } from 'vitest';

import type { DebugCosts } from '../api/generated/DebugCosts';
import type { ResourceCost } from '../api/generated/ResourceCost';
import type { ResourceRow } from '../api/generated/ResourceRow';
import { byCost, costOf, type Costs } from './costs';

const row = (name: string, state: ResourceRow['state'] = 'started'): ResourceRow => ({
    name,
    folder: '',
    origin: 'server',
    version: null,
    state,
    failedAt: null,
    warnings: null,
    dependants: [],
    controllable: true,
    last: null,
    asked: null,
});

const costs = (resources: ResourceCost[]): Costs => {
    const data: DebugCosts = {
        status: {
            state: 'counting',
            running: true,
            since: null,
            reporting: resources.length,
            silent: [],
            silentCount: 0,
            refused: null,
            held: null,
        },
        window: '5m',
        seconds: 300,
        capture: null,
        resources,
    };
    return { data, byName: new Map(resources.map((each) => [each.resource, each])) };
};

const cost = (resource: string, threadsUs: number | null, captureUs: number | null = null): ResourceCost => ({
    resource,
    threadsUs,
    paused: false,
    reliable: true,
    captureUs,
});

describe('costOf', () => {
    it("should take the threads' figure when the hook times the resource, the capture's otherwise", () => {
        const measured = costs([cost('garage', 1200, 1500), cost('hud', null, 800), cost('idle', 0)]);

        expect(costOf(row('garage'), measured)).toMatchObject({ us: 1200, source: 'threads' });
        expect(costOf(row('hud'), measured)).toMatchObject({ us: 800, source: 'capture' });
        expect(costOf(row('idle'), measured)).toMatchObject({ us: 0, source: 'threads' });
        expect(costOf(row('unknown'), measured)).toBeNull();
        expect(costOf(row('garage'), null)).toBeNull();
    });

    it('should give no figure to a resource that is not started', () => {
        expect(costOf(row('garage', 'stopped'), costs([cost('garage', 1200)]))).toBeNull();
    });
});

describe('byCost', () => {
    it('should put the costliest first and keep the order of those without a figure', () => {
        const rows = [row('a'), row('b'), row('c', 'stopped'), row('d'), row('e')];
        const measured = costs([cost('b', 10), cost('c', 900), cost('d', null, 40), cost('e', 0)]);

        expect(byCost(rows, measured).map((each) => each.name)).toEqual(['d', 'b', 'e', 'a', 'c']);
    });
});
