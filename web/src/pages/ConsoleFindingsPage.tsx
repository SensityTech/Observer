import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { ChevronRight, Logs } from 'lucide-react';
import { useState } from 'react';

import type { ConsoleFinding } from '../api/generated/ConsoleFinding';
import type { ConsoleFindings } from '../api/generated/ConsoleFindings';
import type { FindingResource } from '../api/generated/FindingResource';
import type { FindingSeverity } from '../api/generated/FindingSeverity';
import { consoleFindingsQuery } from '../api/server';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { Find, Tile, Tiles } from '../debug/parts';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { channelName } from '../logs/words';
import { PHONE, useMedia } from '../lib/useMedia';
import { useWhen } from '../lib/useWhen';
import { useServerStatus } from '../server/context';
import { ListingHelp, unreached } from '../server/ListingHelp';
import '../i18n/en/findings';

const SEVERITIES = ['error', 'warning', 'notice'] as const satisfies readonly FindingSeverity[];
const SHOWS = ['all', ...SEVERITIES] as const;
type Show = (typeof SHOWS)[number];

const TONES = { error: 'danger', warning: 'warning', notice: 'neutral' } as const satisfies Record<
    FindingSeverity,
    string
>;

/** The tracker keeps one finding per rule, resource and subject. */
const keyOf = (finding: ConsoleFinding) =>
    `${finding.rule}\n${finding.resource ?? ''}\n${finding.subject ?? ''}`;

const matches = (finding: ConsoleFinding, needle: string) =>
    needle === '' ||
    [finding.resource, finding.subject, finding.detail].some((part) => part?.toLowerCase().includes(needle));

/** Console findings: what the console of the latest start showed that points at a fault. */
export function ConsoleFindingsPage() {
    const { t } = useI18n();
    const words = t.findings;
    const findings = useQuery(consoleFindingsQuery);
    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">{words.title}</h1>
            </div>
            {findings.isPending && (
                <div className="skeleton h-40 rounded-card" aria-busy="true">
                    <span className="sr-only">{t.common.loading}</span>
                </div>
            )}
            {findings.isError && <Notice tone="danger">{errorMessage(t, findings.error)}</Notice>}
            {findings.data !== undefined && <Findings data={findings.data} />}
        </div>
    );
}

function Findings({ data }: { data: ConsoleFindings }) {
    const { t } = useI18n();
    const words = t.findings;
    const when = useWhen();
    const { status } = useServerStatus();
    const [find, setFind] = useState('');
    const startedAt = status?.generation === data.generation ? status.startedAt : null;
    return (
        <>
            <div className="-mt-2 flex max-w-3xl flex-col gap-1.5">
                <p className="text-body text-pretty text-ink-2">{words.lead}</p>
                {startedAt !== null && data.generation > 0 && (
                    <p className="font-mono text-meta text-ink-3">{words.since(when(startedAt).inline)}</p>
                )}
            </div>
            {data.generation === 0 ? (
                <Notice>{words.noStart}</Notice>
            ) : data.findings.length === 0 ? (
                <Notice>{words.none}</Notice>
            ) : (
                <>
                    {data.truncated && (
                        <Notice tone="warning">{words.truncated(data.findings.length)}</Notice>
                    )}
                    <Totals findings={data.findings} resources={data.resources.length} />
                    {data.resources.length > 0 && <Resources resources={data.resources} onPick={setFind} />}
                    <List findings={data.findings} find={find} onFind={setFind} />
                </>
            )}
            <p className="-mt-2 max-w-3xl text-meta text-pretty text-ink-3">{words.footnote}</p>
        </>
    );
}

function Totals({ findings, resources }: { findings: ConsoleFinding[]; resources: number }) {
    const { t, format } = useI18n();
    const words = t.findings.tiles;
    const of = (severity: FindingSeverity) => findings.filter((finding) => finding.severity === severity);
    const tile = (severity: FindingSeverity, label: string) => {
        const shown = of(severity);
        return (
            <Tile
                label={label}
                value={format.number(shown.length)}
                unit={words.findings(shown.length)}
                about={words.seen(shown.reduce((lines, finding) => lines + finding.count, 0))}
                warning={severity === 'error' && shown.length > 0}
            />
        );
    };
    return (
        <Tiles label={t.findings.title}>
            {tile('error', words.errors)}
            {tile('warning', words.warnings)}
            {tile('notice', words.notices)}
            <Tile
                label={words.resources}
                value={format.number(resources)}
                unit={words.resourcesUnit(resources)}
                about={words.resourcesAbout}
            />
        </Tiles>
    );
}

function Resources({
    resources,
    onPick,
}: {
    resources: FindingResource[];
    onPick: (resource: string) => void;
}) {
    const { t } = useI18n();
    const words = t.findings;
    const counted = { error: 'errors', warning: 'warnings', notice: 'notices' } as const;
    return (
        <section className="card min-w-0" aria-label={words.byResource}>
            <div className="border-b border-line px-5 py-4 max-md:px-4">
                <h2 className="card-title">{words.byResource}</h2>
            </div>
            <ul className="flex flex-col">
                {resources.map((row) => (
                    <li
                        key={row.resource}
                        className="flex flex-wrap items-center gap-2 border-b border-line px-5 py-2.5 last:border-b-0 max-md:px-4"
                    >
                        <button
                            type="button"
                            className="mr-auto rounded-xs font-mono text-small text-ink underline-offset-2 hover:underline [overflow-wrap:anywhere]"
                            onClick={() => onPick(row.resource)}
                        >
                            {row.resource}
                        </button>
                        {SEVERITIES.map((severity) => {
                            const findings = row[counted[severity]];
                            return (
                                findings > 0 && (
                                    <Chip key={severity} tone={TONES[severity]}>
                                        {words.counts[severity](findings)}
                                    </Chip>
                                )
                            );
                        })}
                    </li>
                ))}
            </ul>
        </section>
    );
}

function List({
    findings,
    find,
    onFind,
}: {
    findings: ConsoleFinding[];
    find: string;
    onFind: (find: string) => void;
}) {
    const { t, format } = useI18n();
    const words = t.findings;
    const phone = useMedia(PHONE);
    const [show, setShow] = useState<Show>('all');
    const [open, setOpen] = useState<string | null>(null);
    const needle = find.trim().toLowerCase();
    const rows = findings.filter(
        (finding) => (show === 'all' || finding.severity === show) && matches(finding, needle),
    );
    const counts = Object.fromEntries(
        SHOWS.map((choice) => [
            choice,
            format.number(
                findings.filter((finding) => choice === 'all' || finding.severity === choice).length,
            ),
        ]),
    ) as Record<Show, string>;
    return (
        <>
            <div className="flex flex-wrap items-center gap-2.5">
                <Segmented
                    label={words.show}
                    choices={SHOWS}
                    value={show}
                    words={words.shows}
                    counts={phone ? undefined : counts}
                    onChange={setShow}
                />
                <Find label={words.find} value={find} onChange={onFind} />
            </div>
            <section className="card min-w-0" aria-label={words.list}>
                {rows.length === 0 ? (
                    <p className="px-5 py-4 text-small text-ink-3 max-md:px-4">{words.noMatch}</p>
                ) : (
                    <ol className="flex flex-col">
                        {rows.map((finding) => {
                            const key = keyOf(finding);
                            return (
                                <Row
                                    key={key}
                                    finding={finding}
                                    open={open === key}
                                    onOpen={() => setOpen(open === key ? null : key)}
                                />
                            );
                        })}
                    </ol>
                )}
            </section>
        </>
    );
}

function Row({ finding, open, onOpen }: { finding: ConsoleFinding; open: boolean; onOpen: () => void }) {
    const { t } = useI18n();
    const words = t.findings;
    const when = useWhen();
    const rule = words.rules[finding.rule];
    // A log alert's channel, whose lines stay on the Logs page under their own permissions.
    const channel = finding.rule === 'logAlert' ? finding.detail : null;
    return (
        <li
            className={cn(
                'flex flex-col gap-1.5 border-b border-line px-5 py-3.5 last:rounded-b-card last:border-b-0 max-md:px-4',
                open && 'bg-surface-2',
            )}
        >
            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
                <Chip tone={TONES[finding.severity]}>{words.severities[finding.severity]}</Chip>
                <span className="text-small font-semibold text-ink">{rule.name}</span>
                <span className="font-mono text-meta text-ink-3 [overflow-wrap:anywhere]">
                    {finding.resource ?? words.engine}
                </span>
                <span className="ml-auto flex items-baseline gap-2 font-mono text-meta text-ink-3 max-md:ml-0">
                    <span className={cn(finding.count > 1 && 'text-ink-2')}>
                        {words.times(finding.count)}
                    </span>
                    <span aria-hidden="true">·</span>
                    <span>{words.last(when(finding.lastAt).time)}</span>
                </span>
            </div>
            {(finding.subject !== null || finding.detail !== null) && (
                <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                    {finding.subject !== null && (
                        <span className="font-mono text-small text-ink [overflow-wrap:anywhere]">
                            {finding.subject}
                        </span>
                    )}
                    {finding.detail !== null && (
                        <span className="text-small text-ink-2 [overflow-wrap:anywhere]">
                            {channel === null ? finding.detail : channelName(t, channel)}
                        </span>
                    )}
                </div>
            )}
            <p className="text-meta text-pretty text-ink-3">{rule.about}</p>
            {finding.rule === 'listingUnreachable' && unreached(finding.detail) && <ListingHelp />}
            {channel !== null ? (
                <Link
                    to="/logs"
                    search={{ channel }}
                    className="flex items-center gap-1 self-start rounded-xs text-meta font-medium text-accent-ink underline-offset-2 hover:underline"
                >
                    <Logs size={12} strokeWidth={2} aria-hidden="true" />
                    {words.openChannel}
                </Link>
            ) : (
                <button
                    type="button"
                    aria-expanded={open}
                    className="flex items-center gap-1 self-start rounded-xs text-meta font-medium text-ink-2 hover:text-ink"
                    onClick={onOpen}
                >
                    <ChevronRight
                        size={12}
                        strokeWidth={2}
                        className={cn('transition-transform', open && 'rotate-90')}
                        aria-hidden="true"
                    />
                    {words.showLine}
                </button>
            )}
            {open && channel === null && (
                <pre className="rounded-box border border-line bg-bg px-3 py-2 font-mono text-meta whitespace-pre-wrap text-ink-2 [overflow-wrap:anywhere]">
                    {finding.line}
                </pre>
            )}
        </li>
    );
}
