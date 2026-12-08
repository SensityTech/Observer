import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { ChevronDown, Clock, Filter } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { auditSearch } from '../api/audit';
import type { ActorKind } from '../api/generated/ActorKind';
import type { AuditAction } from '../api/generated/AuditAction';
import type { NodeAuditEntry } from '../api/generated/NodeAuditEntry';
import type { NodeAuditFilter } from '../api/generated/NodeAuditFilter';
import type { NodeList } from '../api/generated/NodeList';
import type { Outcome } from '../api/generated/Outcome';
import { nodeAuditQuery } from '../api/nodeAudit';
import { nodesQuery } from '../api/nodes';
import { auditDetails } from '../audit/details';
import { AuditSources, FilterField, OUTCOME_TONE, Select } from '../audit/parts';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import type { Messages } from '../i18n/en';
import { cn } from '../lib/cn';
import { fold } from '../lib/fold';

type Draft = {
    node: string;
    server: string;
    actor: string;
    action: AuditAction | '';
    outcome: Outcome | '';
    from: string;
    to: string;
};

const EMPTY: Draft = { node: '', server: '', actor: '', action: '', outcome: '', from: '', to: '' };

const toFilter = (draft: Draft): NodeAuditFilter => ({
    node: draft.node || undefined,
    server: (draft.node && draft.server) || undefined,
    actor: draft.actor.trim() || undefined,
    action: draft.action || undefined,
    outcome: draft.outcome || undefined,
    from: draft.from ? new Date(draft.from).toISOString() : undefined,
    to: draft.to ? new Date(draft.to).toISOString() : undefined,
});

/** Every node's audit log, as the hub keeps the copies each node sends it. */
export function NodeAuditPage() {
    const { t } = useI18n();
    const [draft, setDraft] = useState<Draft>(EMPTY);
    const [filter, setFilter] = useState<NodeAuditFilter>({});
    const audit = useInfiniteQuery(nodeAuditQuery(filter));
    const nodes = useQuery(nodesQuery).data ?? null;
    const entries = audit.data?.pages.flatMap((page) => page.entries) ?? [];
    const chosen = nodes?.nodes.find((node) => node.id === draft.node);

    const show = (next: NodeAuditFilter) =>
        setFilter((current) => (auditSearch(current) === auditSearch(next) ? current : next));

    const apply = (event: FormEvent) => {
        event.preventDefault();
        show(toFilter(draft));
    };

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">
                    {t.audit.title} <span className="gloss">{t.audit.nodesGloss}</span>
                </h1>
                <div className="flex flex-wrap items-center gap-3 max-md:w-full">
                    <AuditSources shown="nodes" />
                    <span className="inline-flex items-center gap-1.5 text-ui text-ink-3">
                        <Clock size={14} strokeWidth={1.5} aria-hidden="true" />
                        {t.audit.timeNote}
                    </span>
                </div>
            </div>
            <p className="text-ui text-ink-3">{t.audit.nodesTimeNote}</p>

            <section className="card" aria-labelledby="node-audit-filters">
                <form className="flex flex-wrap items-end gap-3 p-5 max-md:p-4" onSubmit={apply}>
                    <h2 id="node-audit-filters" className="sr-only">
                        {t.audit.filters}
                    </h2>
                    <FilterField label={t.audit.node} className="w-44 max-md:w-full">
                        {(id) => (
                            <Select
                                id={id}
                                value={draft.node}
                                onChange={(node) => setDraft({ ...draft, node, server: '' })}
                                options={[
                                    ['', t.audit.anyNode],
                                    ...(nodes?.nodes ?? []).map((node): [string, string] => [
                                        node.id,
                                        node.name,
                                    ]),
                                ]}
                            />
                        )}
                    </FilterField>
                    {chosen !== undefined && chosen.servers.length > 0 && (
                        <FilterField label={t.audit.server} className="w-44 max-md:w-full">
                            {(id) => (
                                <Select
                                    id={id}
                                    value={draft.server}
                                    onChange={(server) => setDraft({ ...draft, server })}
                                    options={[
                                        ['', t.audit.anyServer],
                                        ...chosen.servers.map((server): [string, string] => [
                                            server.id,
                                            server.name,
                                        ]),
                                    ]}
                                />
                            )}
                        </FilterField>
                    )}
                    <FilterField label={t.audit.actor} className="w-44 max-md:w-full">
                        {(id) => (
                            <input
                                id={id}
                                className={inputClass}
                                value={draft.actor}
                                autoCapitalize="none"
                                spellCheck={false}
                                onChange={(event) => setDraft({ ...draft, actor: event.target.value })}
                            />
                        )}
                    </FilterField>
                    <FilterField label={t.audit.action} className="w-52 max-md:w-full">
                        {(id) => (
                            <Select
                                id={id}
                                value={draft.action}
                                onChange={(action) =>
                                    setDraft({ ...draft, action: action as Draft['action'] })
                                }
                                options={[
                                    ['', t.audit.anyAction],
                                    ...Object.entries(t.audit.actions).toSorted(([, a], [, b]) =>
                                        a.localeCompare(b),
                                    ),
                                ]}
                            />
                        )}
                    </FilterField>
                    <FilterField label={t.audit.outcome} className="w-40 max-md:w-full">
                        {(id) => (
                            <Select
                                id={id}
                                value={draft.outcome}
                                onChange={(outcome) =>
                                    setDraft({ ...draft, outcome: outcome as Draft['outcome'] })
                                }
                                options={[['', t.audit.anyOutcome], ...Object.entries(t.audit.outcomes)]}
                            />
                        )}
                    </FilterField>
                    <FilterField label={t.audit.from} className="w-52 max-md:w-full">
                        {(id) => (
                            <input
                                id={id}
                                type="datetime-local"
                                className={cn(inputClass, 'font-mono text-ui')}
                                value={draft.from}
                                onChange={(event) => setDraft({ ...draft, from: event.target.value })}
                            />
                        )}
                    </FilterField>
                    <FilterField label={t.audit.to} className="w-52 max-md:w-full">
                        {(id) => (
                            <input
                                id={id}
                                type="datetime-local"
                                className={cn(inputClass, 'font-mono text-ui')}
                                value={draft.to}
                                onChange={(event) => setDraft({ ...draft, to: event.target.value })}
                            />
                        )}
                    </FilterField>
                    <div className="flex gap-2 max-md:w-full max-md:[&>button]:flex-1">
                        <Button type="submit" tone="ink" icon={Filter}>
                            {t.audit.apply}
                        </Button>
                        <Button
                            tone="ghost"
                            onClick={() => {
                                setDraft(EMPTY);
                                show({});
                            }}
                        >
                            {t.audit.clear}
                        </Button>
                    </div>
                </form>
            </section>

            <section
                className="card flex flex-col"
                aria-labelledby="node-audit-entries"
                aria-busy={audit.isFetching}
            >
                <h2 id="node-audit-entries" className="sr-only">
                    {t.audit.nodesCaption}
                </h2>
                {audit.isPending && (
                    <div className="flex flex-col gap-3 p-5">
                        <span className="sr-only">{t.common.loading}</span>
                        <span className="skeleton w-3/4" />
                        <span className="skeleton w-2/3" />
                        <span className="skeleton w-1/2" />
                    </div>
                )}
                {audit.isError && (
                    <div className="p-5 max-md:p-4">
                        <Notice tone="danger">
                            {t.audit.nodesLoadFailed} {errorMessage(t, audit.error)}
                        </Notice>
                    </div>
                )}
                {audit.isSuccess && entries.length === 0 && (
                    <p className="px-4 py-6 text-center text-ui text-ink-3">{t.audit.nodesEmpty}</p>
                )}
                {entries.length > 0 && (
                    <>
                        <div className={table.scroll}>
                            <table className={table.table}>
                                <caption className="sr-only">{t.audit.nodesCaption}</caption>
                                <thead>
                                    <tr>
                                        <th scope="col" className={table.th}>
                                            {t.audit.time}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {t.audit.node}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {t.audit.actorColumn}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {t.audit.action}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {t.audit.outcome}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {t.audit.details}
                                        </th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {entries.map((entry) => (
                                        <EntryRow key={entry.id} entry={entry} nodes={nodes} />
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <div className="flex flex-wrap items-center gap-2 rounded-b-card border-t border-line bg-bg-subtle py-2 pr-3 pl-5 text-meta text-ink-3 max-md:pl-4">
                            <output className="mr-auto">
                                {audit.hasNextPage
                                    ? t.audit.shown(entries.length)
                                    : t.audit.allShown(entries.length)}
                            </output>
                            {audit.hasNextPage && (
                                <Button
                                    tone="ghost"
                                    size="sm"
                                    icon={ChevronDown}
                                    pending={audit.isFetchingNextPage}
                                    onClick={() => void audit.fetchNextPage()}
                                >
                                    {t.audit.loadMore}
                                </Button>
                            )}
                        </div>
                    </>
                )}
            </section>
        </div>
    );
}

/** A copy names its action and its actor as the node wrote them: a word this hub does not know shows as is. */
const actionWord = (t: Messages, action: string) => t.audit.actions[action as AuditAction] ?? action;
const actorWord = (t: Messages, kind: string) => t.audit.actors[kind as ActorKind] ?? kind;
const outcomeOf = (outcome: string): Outcome =>
    outcome === 'failure' || outcome === 'denied' ? outcome : 'success';

function EntryRow({ entry, nodes }: { entry: NodeAuditEntry; nodes: NodeList | null }) {
    const { t, format } = useI18n();
    const node = nodes?.nodes.find((each) => each.id === entry.node);
    const server = node?.servers.find((each) => each.id === entry.server);
    const outcome = outcomeOf(entry.outcome);
    return (
        <tr className={table.row}>
            <td className={cn(table.td, table.mono)}>{format.timestamp(entry.at)}</td>
            <td className={table.td}>
                <span className="font-medium whitespace-nowrap text-ink">{node?.name ?? entry.node}</span>
                {entry.server !== null && (
                    <div className={table.sub}>
                        <span className="sr-only">{t.audit.server}: </span>
                        {server?.name ?? entry.server}
                    </div>
                )}
            </td>
            <td className={table.td}>
                <span className="font-medium whitespace-nowrap text-ink">
                    {entry.actorName ?? actorWord(t, entry.actorKind)}
                </span>
                {entry.actorKind !== 'user' && entry.actorName !== null && (
                    <div className={table.sub}>{actorWord(t, entry.actorKind)}</div>
                )}
                {entry.ip !== null && (
                    <div className={cn(table.sub, 'font-mono')}>
                        <span className="sr-only">{t.audit.address}: </span>
                        {entry.ip}
                    </div>
                )}
            </td>
            <td className={table.td}>
                <span className="whitespace-nowrap">{actionWord(t, entry.action)}</span>
                {entry.target !== null && (
                    <div className={table.sub}>
                        <span className="sr-only">{t.audit.target}: </span>
                        <span className="font-mono">{entry.target}</span>
                    </div>
                )}
            </td>
            <td className={table.td}>
                <Chip tone={OUTCOME_TONE[outcome]}>{t.audit.outcomes[outcome]}</Chip>
            </td>
            <td className={cn(table.td, 'min-w-60 font-mono text-meta text-ink-3 [overflow-wrap:anywhere]')}>
                {fold(auditDetails(t, format, entry.details, entry.action as AuditAction))}
            </td>
        </tr>
    );
}
