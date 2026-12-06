import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { ChevronDown, ChevronRight, ExternalLink, ScanSearch, Search } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';

import type { ReadinessFinding } from '../api/generated/ReadinessFinding';
import type { ReadinessReport } from '../api/generated/ReadinessReport';
import type { ReadinessRule } from '../api/generated/ReadinessRule';
import type { ReadinessSeverity } from '../api/generated/ReadinessSeverity';
import { readinessQuery, readReadiness } from '../api/tools';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

/** Resources listed before "Show more". */
const PAGE = 40;
/** Places a finding lists before its "more". */
const PLACES = 4;
const SEVERITIES: ReadinessSeverity[] = ['blocking', 'convert', 'check'];
const FILTERS = ['all', ...SEVERITIES] as const;
type Filter = (typeof FILTERS)[number];

const TONE = { blocking: 'danger', convert: 'warning', check: 'neutral' } as const;
const LED = { blocking: 'led-down', convert: 'led-warning', check: '' } as const;

const CHANGED = 'https://docs.fivem.net/docs/developers/legacy-vs-enhanced/';
const NUI = 'https://docs.fivem.net/docs/scripting-manual/nui-development/nui-callbacks/';
/**
 * Where each rule comes from: a section of Cfx.re's page, or null for what was measured on a real
 * cfx-server (its log of 4 December 2026).
 */
const SOURCES = {
    streamFolder: `${CHANGED}#stream_enhanced-folder`,
    escrowed: `${CHANGED}#removed-features`,
    csharpScript: `${CHANGED}#mono-to-net`,
    builder: `${CHANGED}#resource-builders`,
    needsBuilder: `${CHANGED}#resource-builders`,
    kvpScript: `${CHANGED}#key-value-db-files`,
    mumbleNative: `${CHANGED}#removed-features`,
    nuiCallbacks: `${NUI}#nui-callback-strict-mode`,
    nuiOtherResource: `${NUI}#cross-resource-communication`,
    deprecatedNative: null,
    audioDataFile: null,
    kvpDatabase: `${CHANGED}#key-value-db-files`,
    onesyncMode: `${CHANGED}#removed-features`,
    endpoints: `${CHANGED}#endpoints`,
    removedConvar: `${CHANGED}#removed-features`,
    noEffectConvar: `${CHANGED}#deprecated--compatibility-variables`,
    replacedConvar: `${CHANGED}#deprecated--compatibility-variables`,
    devMode: `${CHANGED}#developer-mode`,
    commandNotFound: null,
    poolNotAllowed: null,
    gameBuild: `${CHANGED}#gamebuilds`,
} satisfies Record<ReadinessRule, string | null>;

const rank = (severity: ReadinessSeverity) => SEVERITIES.indexOf(severity);

/** The findings of one rule and severity, in the report's order. */
type Group = { key: string; first: ReadinessFinding; findings: ReadinessFinding[] };

function byRule(findings: ReadinessFinding[]): Group[] {
    const groups = new Map<string, Group>();
    for (const finding of findings) {
        const key = `${finding.rule}/${finding.severity}`;
        const group = groups.get(key);
        if (group === undefined) {
            groups.set(key, { key, first: finding, findings: [finding] });
        } else {
            group.findings.push(finding);
        }
    }
    return [...groups.values()].toSorted((a, b) => rank(a.first.severity) - rank(b.first.severity));
}

function tally(findings: ReadinessFinding[]): Record<ReadinessSeverity, number> {
    const counts = { blocking: 0, convert: 0, check: 0 };
    for (const finding of findings) {
        counts[finding.severity] += 1;
    }
    return counts;
}

/**
 * What in the server's resources and cfg will not pass as is on FiveM for GTAV Enhanced, and what to
 * do about each. The report is read on the server; the page shows the latest and reads it again on
 * request, or when none was read since Observer started.
 */
export function ReadinessPage() {
    const { t, format } = useI18n();
    const words = t.tools.readiness;
    const client = useQueryClient();
    const report = useQuery(readinessQuery);
    const read = useMutation({
        mutationFn: readReadiness,
        onSuccess: (fresh) => client.setQueryData(readinessQuery.queryKey, fresh),
    });
    const asked = useRef(false);
    useEffect(() => {
        if (report.data === null && !asked.current) {
            asked.current = true;
            read.mutate();
        }
    }, [report.data, read]);
    const data = report.data ?? null;
    const enhanced = data?.edition === 'fivemEnhanced';
    const title = enhanced ? words.titleEnhanced : words.title;

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <nav
                aria-label={t.tools.hub.breadcrumb}
                className="flex items-center gap-2 text-small text-ink-3"
            >
                <Link
                    to="/tools"
                    className="font-medium text-ink-2 underline-offset-2 hover:text-ink hover:underline"
                >
                    {t.tools.title}
                </Link>
                <span aria-hidden="true">/</span>
                <span>{title}</span>
            </nav>
            <div className="page-head">
                <h1 className="page-title">{title}</h1>
                <Button
                    size="sm"
                    icon={ScanSearch}
                    pending={read.isPending}
                    onClick={() => read.mutate()}
                    className="ml-auto"
                >
                    {words.readAgain}
                </Button>
            </div>
            <p className="-mt-2 max-w-3xl text-body text-ink-2">
                {enhanced ? words.leadEnhanced : words.lead}
            </p>
            {data !== null && (
                <p className="-mt-2 text-meta text-ink-3 tabular-nums">
                    {words.read(
                        format.timestamp(data.generatedAt),
                        data.resources.length,
                        data.filesRead,
                        format.milliseconds(Number(data.elapsedMs)),
                    )}
                </p>
            )}
            {report.isError && <Notice tone="danger">{errorMessage(t, report.error)}</Notice>}
            {read.isError && <Notice tone="danger">{errorMessage(t, read.error)}</Notice>}
            {data === null && read.isPending && <Notice>{words.reading}</Notice>}
            {data !== null && <Report report={data} />}
            <Unchecked />
        </div>
    );
}

function Report({ report }: { report: ReadinessReport }) {
    const { t, format } = useI18n();
    const words = t.tools.readiness;
    const server = report.findings.filter((finding) => finding.resource === null);
    return (
        <>
            <div className="grid grid-cols-1 gap-3 md:grid-cols-3 max-md:gap-2">
                {SEVERITIES.map((severity) => (
                    <div
                        key={severity}
                        className="card flex flex-col gap-1.5 px-4.5 py-4 max-md:flex-row max-md:items-center max-md:gap-2.5 max-md:px-3.5 max-md:py-3"
                    >
                        <span className="flex items-center gap-2 text-small font-medium text-ink-2">
                            <span className={cn('led flex-none', LED[severity])} aria-hidden="true" />
                            {words.severities[severity]}
                        </span>
                        <span className="text-figure text-ink tabular-nums max-md:order-3 max-md:ml-auto">
                            {format.number(report.counts[severity])}
                        </span>
                        <span className="text-meta text-ink-3 max-md:hidden">
                            {words.severityHints[severity]}
                        </span>
                    </div>
                ))}
            </div>
            {report.notes.length > 0 && <Notes report={report} />}
            <section className="card" aria-labelledby="readiness-server">
                <div className="card-head flex-wrap">
                    <h2 id="readiness-server" className="card-title">
                        {words.server}
                    </h2>
                    <span className="text-small text-ink-3">{words.serverMeta}</span>
                </div>
                {server.length === 0 ? (
                    <p className="p-5 text-small text-ink-3 max-md:p-4">{words.serverNone}</p>
                ) : (
                    byRule(server).map((group) => <RuleRow key={group.key} group={group} root={null} />)
                )}
            </section>
            <Resources report={report} />
        </>
    );
}

function Notes({ report }: { report: ReadinessReport }) {
    const { t } = useI18n();
    const words = t.tools.readiness;
    const kinds = [...new Set(report.notes.map((note) => note.kind))];
    return (
        <Notice>
            <span className="flex flex-col gap-1">
                <span className="font-medium text-ink">{words.notesTitle(report.notesTotal)}</span>
                {kinds.map((kind) => (
                    <span key={kind}>{words.notes[kind]}</span>
                ))}
            </span>
        </Notice>
    );
}

function Resources({ report }: { report: ReadinessReport }) {
    const { t, format } = useI18n();
    const words = t.tools.readiness;
    const [filter, setFilter] = useState<Filter>('all');
    const [rule, setRule] = useState<ReadinessRule | 'all'>('all');
    const [startedOnly, setStartedOnly] = useState(true);
    const [query, setQuery] = useState('');
    const [limit, setLimit] = useState(PAGE);
    const [open, setOpen] = useState<Set<string> | null>(null);
    const titleId = useId();
    const ruleId = useId();

    const info = new Map(report.resources.map((resource) => [resource.name, resource]));
    const ofResources = report.findings.filter((finding) => finding.resource !== null);
    const rules = [...new Set(ofResources.map((finding) => finding.rule))];
    const needle = query.trim().toLowerCase();
    const kept = ofResources.filter(
        (finding) =>
            (filter === 'all' || finding.severity === filter) &&
            (rule === 'all' || finding.rule === rule) &&
            (!startedOnly || info.get(finding.resource ?? '')?.started !== false) &&
            (needle === '' ||
                `${finding.resource ?? ''}/${finding.file ?? ''}/${finding.subject ?? ''}`
                    .toLowerCase()
                    .includes(needle)),
    );
    const grouped = new Map<string, ReadinessFinding[]>();
    for (const finding of kept) {
        const name = finding.resource ?? '';
        grouped.set(name, [...(grouped.get(name) ?? []), finding]);
    }
    const ordered = [...grouped.entries()].toSorted(
        ([a, left], [b, right]) =>
            tally(right).blocking - tally(left).blocking ||
            tally(right).convert - tally(left).convert ||
            a.localeCompare(b),
    );
    const counts = tally(ofResources);
    const expanded = open ?? new Set(ordered.slice(0, 1).map(([name]) => name));
    const toggle = (name: string) => {
        const next = new Set(expanded);
        if (!next.delete(name)) {
            next.add(name);
        }
        setOpen(next);
    };

    return (
        <section className="card" aria-labelledby={titleId}>
            <div className="card-head flex-wrap">
                <h2 id={titleId} className="card-title">
                    {words.resources}
                </h2>
                <span className="text-small text-ink-3 tabular-nums">
                    {words.resourcesMeta(report.counts.resources, report.resources.length)}
                </span>
            </div>
            <div className="flex flex-wrap items-center gap-x-3.5 gap-y-2.5 border-b border-line px-5 py-3 max-md:px-4">
                <Segmented
                    label={words.show}
                    choices={FILTERS}
                    value={filter}
                    words={{ all: words.all, ...words.severities }}
                    counts={{
                        all: format.number(counts.blocking + counts.convert + counts.check),
                        blocking: format.number(counts.blocking),
                        convert: format.number(counts.convert),
                        check: format.number(counts.check),
                    }}
                    onChange={(next) => {
                        setFilter(next);
                        setLimit(PAGE);
                    }}
                />
                <div className="relative max-md:w-full">
                    <label htmlFor={ruleId} className="sr-only">
                        {words.rule}
                    </label>
                    <select
                        id={ruleId}
                        value={rule}
                        className={cn(
                            inputClass,
                            'h-8 w-auto appearance-none pr-9 text-small max-md:h-11 max-md:w-full',
                        )}
                        onChange={(event) => {
                            setRule(event.target.value as ReadinessRule | 'all');
                            setLimit(PAGE);
                        }}
                    >
                        <option value="all">{words.allRules}</option>
                        {rules.map((each) => (
                            <option key={each} value={each}>
                                {words.rules[each].title}
                            </option>
                        ))}
                    </select>
                    <ChevronDown
                        size={14}
                        strokeWidth={1.5}
                        className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-ink-3"
                        aria-hidden="true"
                    />
                </div>
                <label className="flex items-center gap-2 text-small text-ink-2 max-md:min-h-11">
                    <Switch
                        checked={startedOnly}
                        onChange={(event) => setStartedOnly(event.target.checked)}
                    />
                    {words.startedOnly}
                </label>
                <div className="relative ml-auto max-md:ml-0 max-md:w-full">
                    <Search
                        size={14}
                        strokeWidth={1.5}
                        className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-ink-3"
                        aria-hidden="true"
                    />
                    <input
                        type="search"
                        aria-label={words.search}
                        placeholder={words.search}
                        value={query}
                        className={cn(inputClass, 'h-8 w-56 pl-8 text-small max-md:h-11 max-md:w-full')}
                        onChange={(event) => {
                            setQuery(event.target.value);
                            setLimit(PAGE);
                        }}
                    />
                </div>
            </div>
            {ordered.length === 0 ? (
                <p className="p-5 text-small text-ink-3 max-md:p-4">
                    {ofResources.length === 0 ? words.none : words.noMatch}
                </p>
            ) : (
                <ul>
                    {ordered.slice(0, limit).map(([name, findings]) => (
                        <ResourceRow
                            key={name}
                            name={name}
                            path={info.get(name)?.path ?? ''}
                            started={info.get(name)?.started !== false}
                            findings={findings}
                            open={expanded.has(name)}
                            onToggle={() => toggle(name)}
                        />
                    ))}
                </ul>
            )}
            {ordered.length > limit && (
                <div className="border-t border-line px-5 py-3 max-md:px-4">
                    <button
                        type="button"
                        className="text-small font-medium text-ink underline-offset-2 hover:underline max-md:min-h-11"
                        onClick={() => setLimit(limit + PAGE)}
                    >
                        {words.more(ordered.length - limit)}
                    </button>
                </div>
            )}
        </section>
    );
}

function ResourceRow({
    name,
    path,
    started,
    findings,
    open,
    onToggle,
}: {
    name: string;
    path: string;
    started: boolean;
    findings: ReadinessFinding[];
    open: boolean;
    onToggle: () => void;
}) {
    const { t } = useI18n();
    const words = t.tools.readiness;
    const counts = tally(findings);
    const Chevron = open ? ChevronDown : ChevronRight;
    return (
        <li className="border-b border-line last:border-b-0">
            <button
                type="button"
                aria-expanded={open}
                onClick={onToggle}
                className="flex w-full flex-wrap items-center gap-x-2.5 gap-y-1 px-5 py-2.75 text-left hover:bg-hover max-md:px-4 max-md:py-3"
            >
                <Chevron size={14} strokeWidth={1.5} className="flex-none text-ink-3" aria-hidden="true" />
                <span className="text-ui font-semibold text-ink">{name}</span>
                <span className="min-w-0 flex-1 truncate font-mono text-meta text-ink-3 max-md:order-5 max-md:basis-full max-md:pl-6">
                    {path}
                </span>
                {!started && <span className="text-meta text-ink-3">{words.notStarted}</span>}
                <span className="ml-auto flex flex-wrap gap-1.5">
                    {SEVERITIES.filter((severity) => counts[severity] > 0).map((severity) => (
                        <Chip key={severity} tone={TONE[severity]}>
                            {words.chipCount(counts[severity], words.severities[severity])}
                        </Chip>
                    ))}
                </span>
            </button>
            {open && byRule(findings).map((group) => <RuleRow key={group.key} group={group} root={path} />)}
        </li>
    );
}

/** One rule's findings: what it is, what to do, where, and where the rule comes from. */
function RuleRow({ group, root }: { group: Group; root: string | null }) {
    const { t, format } = useI18n();
    const words = t.tools.readiness;
    const [all, setAll] = useState(false);
    const { first, findings } = group;
    const rule = words.rules[first.rule];
    const source = SOURCES[first.rule];
    const shown = all ? findings : findings.slice(0, PLACES);
    const todo =
        first.rule === 'needsBuilder' && first.subject === 'webpack_config'
            ? words.webpackConfig
            : first.rule === 'replacedConvar'
              ? (words.replaced(first.subject) ?? rule.todo)
              : rule.todo;
    const place = (finding: ReadinessFinding) => {
        if (finding.file === null) {
            return words.launchSettings;
        }
        if (root !== null && finding.file === root) {
            return words.resourceFolder;
        }
        const file =
            root !== null && finding.file.startsWith(`${root}/`)
                ? finding.file.slice(root.length + 1)
                : finding.file;
        return finding.line === null
            ? file
            : `${file}:${format.number(finding.line, { useGrouping: false })}`;
    };
    return (
        <div
            className={cn(
                'grid grid-cols-[5.75rem_minmax(0,1fr)] gap-x-3 gap-y-1 border-t border-line bg-bg-subtle py-2.5 pr-5 max-md:grid-cols-1 max-md:px-4 max-md:py-3',
                root === null ? 'pl-5' : 'pl-11',
            )}
        >
            <div>
                <Chip tone={TONE[first.severity]}>{words.severities[first.severity]}</Chip>
            </div>
            <div className="flex min-w-0 flex-col gap-1">
                <p className="text-ui font-medium text-ink">
                    {rule.title}
                    {findings.length === 1 && first.subject !== null && (
                        <span className="font-mono text-small font-normal text-ink-2"> {first.subject}</span>
                    )}
                    {findings.length > 1 && (
                        <span className="text-meta font-normal text-ink-3 tabular-nums">
                            {' '}
                            {format.number(findings.length)}
                        </span>
                    )}
                </p>
                <p className="max-w-[60ch] text-small text-ink-2">{todo}</p>
                <ul className="flex flex-wrap gap-x-1.5 gap-y-1">
                    {shown.map((finding) => (
                        <li
                            key={`${finding.file ?? ''}:${finding.line ?? ''}:${finding.subject ?? ''}`}
                            className="inline-flex h-5.5 max-w-full items-baseline gap-1.5 overflow-hidden rounded-[6px] border border-line bg-surface px-1.75 text-meta whitespace-nowrap"
                        >
                            <span className="truncate font-mono text-ink-2">{place(finding)}</span>
                            {findings.length > 1 && finding.subject !== null && (
                                <span className="font-mono text-ink-3">{finding.subject}</span>
                            )}
                            {finding.count > 1 && (
                                <span className="text-ink-3 tabular-nums">
                                    × {format.number(finding.count)}
                                </span>
                            )}
                        </li>
                    ))}
                    {findings.length > PLACES && (
                        <li>
                            <button
                                type="button"
                                className="inline-flex h-5.5 items-center rounded-[6px] border border-line bg-surface px-1.75 text-meta font-medium text-ink max-md:h-8"
                                onClick={() => setAll(!all)}
                            >
                                {all ? words.fewerPlaces : words.morePlaces(findings.length - PLACES)}
                            </button>
                        </li>
                    )}
                </ul>
                <p className="text-meta text-ink-3">
                    {source !== null ? (
                        <a
                            href={source}
                            target="_blank"
                            rel="noreferrer"
                            className="inline-flex items-center gap-1 font-medium text-accent-ink underline-offset-2 hover:underline max-md:min-h-8"
                        >
                            {words.docs}
                            <ExternalLink size={12} strokeWidth={1.5} aria-hidden="true" />
                        </a>
                    ) : first.rule === 'audioDataFile' && first.severity === 'check' ? (
                        words.notMeasured
                    ) : (
                        words.measured
                    )}
                </p>
            </div>
        </div>
    );
}

function Unchecked() {
    const { t } = useI18n();
    const words = t.tools.readiness.unchecked;
    const titleId = useId();
    return (
        <section className="card flex flex-col gap-2 p-5 max-md:p-4" aria-labelledby={titleId}>
            <h2 id={titleId} className="card-title">
                {words.title}
            </h2>
            <ul className="flex list-disc flex-col gap-1 pl-4.5 text-small text-ink-2">
                {words.items.map((item) => (
                    <li key={item}>{item}</li>
                ))}
            </ul>
            <p className="text-small text-ink-3">
                {words.said}{' '}
                <a
                    href={CHANGED}
                    target="_blank"
                    rel="noreferrer"
                    className="font-medium text-accent-ink underline-offset-2 hover:underline"
                >
                    {words.page}
                </a>
                .
            </p>
        </section>
    );
}
