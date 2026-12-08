import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ConsoleFinding } from '../api/generated/ConsoleFinding';
import type { ConsoleFindings } from '../api/generated/ConsoleFindings';
import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { ConsoleFindingsPage } from './ConsoleFindingsPage';

const words = en.findings;

const finding = (
    extra: Partial<ConsoleFinding> & Pick<ConsoleFinding, 'rule' | 'severity'>,
): ConsoleFinding => ({
    resource: null,
    subject: null,
    detail: null,
    count: 1,
    firstAt: '2026-12-06T14:02:11Z',
    lastAt: '2026-12-06T14:02:26Z',
    line: '',
    ...extra,
});

const FINDINGS: ConsoleFindings = {
    generation: 3,
    findings: [
        finding({
            rule: 'scriptError',
            severity: 'error',
            resource: 'Sensity',
            subject: 'src/objects/server/Accounts.lua:385',
            detail: "attempt to index a nil value (local 'player')",
            count: 14,
            line: "[14:31:07] [critical] [         Sensity] @sensity/src/objects/server/Accounts.lua:385: attempt to index a nil value (local 'player')",
        }),
        finding({ rule: 'resourceStartFailed', severity: 'error', resource: 'broken-dealer' }),
        finding({ rule: 'commandTaken', severity: 'warning', subject: 'kick', count: 2 }),
        finding({ rule: 'streamFolder', severity: 'notice', resource: 'Sensity' }),
    ],
    resources: [
        { resource: 'Sensity', errors: 1, warnings: 0, notices: 1 },
        { resource: 'broken-dealer', errors: 1, warnings: 0, notices: 0 },
    ],
    truncated: false,
};

const answer = (data: unknown, status = 200) => Response.json(data, { status });

const serve = (findings: ConsoleFindings) =>
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string) =>
            String(input).startsWith('/api/servers/default/console/findings')
                ? answer(findings)
                : answer({ code: 'not_found', params: {} }, 404),
        ),
    );

const open = () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <ConsoleFindingsPage />
            </QueryClientProvider>
        </I18nProvider>,
    );
};

const rules = (list: HTMLElement) =>
    within(list)
        .getAllByRole('listitem')
        .map((row) => Object.values(words.rules).find((rule) => row.textContent?.includes(rule.name))?.name);

describe('ConsoleFindingsPage', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('should count the findings by severity and list them as the server sorted them', async () => {
        serve(FINDINGS);
        const { findByRole, getByLabelText, getByText } = open();

        const list = await findByRole('region', { name: words.list });
        const totals = getByLabelText(words.title);
        expect(within(totals).getByText(words.tiles.seen(15))).not.toBeNull();
        expect(within(totals).getByText(words.tiles.resourcesAbout)).not.toBeNull();
        expect(rules(list)).toEqual([
            words.rules.scriptError.name,
            words.rules.resourceStartFailed.name,
            words.rules.commandTaken.name,
            words.rules.streamFolder.name,
        ]);
        expect(within(list).getByText(words.times(14))).not.toBeNull();
        expect(within(list).getAllByText(words.engine)).toHaveLength(1);
        expect(getByText(words.counts.notice(1))).not.toBeNull();
    });

    it('should fold what to check under the server list that cannot reach the server', async () => {
        serve({
            ...FINDINGS,
            findings: [
                finding({
                    rule: 'listingUnreachable',
                    severity: 'error',
                    detail: 'Cfx failed to reach the server at 203.0.113.10:30120',
                    count: 32,
                }),
            ],
            resources: [],
        });
        const { findByRole } = open();
        const list = await findByRole('region', { name: words.list });

        fireEvent.click(within(list).getByRole('button', { name: en.alerts.listing.show }));

        within(list).getByText(en.alerts.listing.firewall(null));
        within(list).getByText(en.alerts.listing.override);
    });

    it('should fold no help under a server list error that is this host failing to reach the list', async () => {
        serve({
            ...FINDINGS,
            findings: [
                finding({
                    rule: 'listingUnreachable',
                    severity: 'error',
                    detail: "Couldn't resolve host name",
                }),
            ],
            resources: [],
        });
        const { findByRole } = open();
        const list = await findByRole('region', { name: words.list });

        expect(within(list).queryByRole('button', { name: en.alerts.listing.show })).toBeNull();
    });

    it('should keep one severity, or the findings of the resource picked', async () => {
        serve(FINDINGS);
        const { findByRole, getByRole } = open();
        const list = await findByRole('region', { name: words.list });

        fireEvent.click(
            within(getByRole('group', { name: words.show })).getByRole('button', { name: /Warnings/ }),
        );
        expect(rules(list)).toEqual([words.rules.commandTaken.name]);

        fireEvent.click(
            within(getByRole('group', { name: words.show })).getByRole('button', { name: /All/ }),
        );
        fireEvent.click(
            within(getByRole('region', { name: words.byResource })).getByRole('button', {
                name: 'broken-dealer',
            }),
        );
        expect((getByRole('searchbox', { name: words.find }) as HTMLInputElement).value).toBe(
            'broken-dealer',
        );
        expect(rules(list)).toEqual([words.rules.resourceStartFailed.name]);

        fireEvent.change(getByRole('searchbox', { name: words.find }), {
            target: { value: 'nothing like it' },
        });
        expect(within(list).getByText(words.noMatch)).not.toBeNull();
    });

    it('should show the line a finding was read from on demand', async () => {
        serve(FINDINGS);
        const { findByRole } = open();
        const list = await findByRole('region', { name: words.list });
        const [first] = within(list).getAllByRole('button', { name: words.showLine });

        expect(within(list).queryByText(/Accounts\.lua:385: attempt/)).toBeNull();
        fireEvent.click(first as HTMLElement);

        expect(first?.getAttribute('aria-expanded')).toBe('true');
        expect(within(list).getByText(/Accounts\.lua:385: attempt/)).not.toBeNull();
    });

    it('should say when nothing started yet, when nothing was found, and when findings were left out', async () => {
        serve({ ...FINDINGS, generation: 0, findings: [], resources: [] });
        const first = open();
        expect(await first.findByText(words.noStart)).not.toBeNull();
        cleanup();

        serve({ ...FINDINGS, findings: [], resources: [] });
        const second = open();
        expect(await second.findByText(words.none)).not.toBeNull();
        expect(second.queryByRole('region', { name: words.list })).toBeNull();
        cleanup();

        serve({ ...FINDINGS, truncated: true });
        const third = open();
        expect(await third.findByText(words.truncated(4))).not.toBeNull();
    });
});
