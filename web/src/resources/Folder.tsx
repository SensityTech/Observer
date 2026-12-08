import { ChevronDown, Ellipsis, LoaderCircle, Play, RotateCw, Square, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

import type { ResourceOrigin } from '../api/generated/ResourceOrigin';
import type { ResourceRow } from '../api/generated/ResourceRow';
import type { ResourceState } from '../api/generated/ResourceState';
import type { ResourceVerb } from '../api/resources';
import { Button, buttonVariants } from '../components/Button';
import { chipVariants } from '../components/Chip';
import { Menu } from '../components/Menu';
import { Toggletip } from '../components/Toggletip';
import { useNumbers } from '../debug/parts';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useWhen } from '../lib/useWhen';
import { costOf, type Cost, type Costs } from './costs';
import { didNotStart, type Group } from './list';
import { changeLine, warningLines, type Order } from './words';
import '../i18n/en/resources';

const LEDS = {
    started: 'led-ok',
    starting: 'led-pending',
    stopped: 'led-off',
    stopping: 'led-pending',
    unknown: 'led-off',
} satisfies Record<ResourceState, string>;

const ICONS = { start: Play, stop: Square, restart: RotateCw } satisfies Record<ResourceVerb, typeof Play>;

type Ask = (verb: ResourceVerb, row: ResourceRow) => void;

type RowProps = {
    row: ResourceRow;
    now: number;
    /** What Debug measured, null while it measured nothing: the column shows only then. */
    costs: Costs | null;
    /** The order FXServer has not answered on it: no other is taken meanwhile. */
    order: Order | null;
    /** Null for an account that reads the list without starting or stopping anything. */
    onAsk: Ask | null;
};

/**
 * The orders a resource takes as it stands: a start while it is down, a restart or a stop while it
 * is up. A restart under way keeps its place on a resource FXServer has stopped and not yet started.
 */
const verbsOf = (row: ResourceRow): ResourceVerb[] =>
    row.state === 'started' ? ['restart', 'stop'] : ['start'];

/** Which of a row's buttons waits: the one asked for, or the only one left once the state moved. */
const waits = (verb: ResourceVerb, verbs: ResourceVerb[], order: Order | null) =>
    order !== null && (order.verb === verb || !verbs.includes(order.verb));

function Warnings({ row }: { row: ResourceRow }) {
    const { t } = useI18n();
    const words = t.resources;
    if (row.warnings === null) {
        return null;
    }
    return (
        <Toggletip
            className={cn(chipVariants({ tone: 'warning' }), 'flex-none')}
            tip={
                <>
                    <span className="text-ink">{words.warned(row.warnings.count)}</span>
                    {warningLines(t, row.warnings).map((line) => (
                        <span key={line}>{line}</span>
                    ))}
                </>
            }
        >
            <TriangleAlert size={12} strokeWidth={2} aria-hidden="true" />
            {words.warnings(row.warnings.count)}
        </Toggletip>
    );
}

/** A resource's server time, with what measured it and how in its tip. */
function CostFigure({ cost, costs }: { cost: Cost; costs: Costs }) {
    const { t, format } = useI18n();
    const words = t.resources.cost;
    const numbers = useNumbers(1);
    const when = useWhen();
    const { capture, seconds } = costs.data;
    const lines: string[] = [];
    if (cost.of.threadsUs !== null) {
        lines.push(words.threads(numbers.ms(cost.of.threadsUs), format.elapsed(seconds)));
    }
    if (cost.of.paused) {
        lines.push(words.paused);
    }
    if (!cost.of.reliable) {
        lines.push(words.doubt);
    }
    if (cost.of.captureUs !== null && capture !== null) {
        lines.push(
            words.capture(
                numbers.ms(cost.of.captureUs),
                when(capture.at).inline,
                format.number(capture.ticks),
            ),
        );
    }
    return (
        <span className="flex min-w-0 flex-col items-end max-md:flex-row max-md:items-baseline max-md:gap-1.5">
            <span className="text-meta text-ink-3 md:hidden">{words.label}</span>
            <Toggletip
                className="rounded-xs font-mono text-meta whitespace-nowrap text-ink-2 tabular-nums underline decoration-dotted underline-offset-2"
                tip={
                    <>
                        {lines.map((line) => (
                            <span key={line}>{line}</span>
                        ))}
                    </>
                }
            >
                {words.figure(numbers.ms(cost.us))}
            </Toggletip>
            {cost.source === 'capture' && (
                <span className="font-mono text-micro text-ink-3">{words.fromCapture}</span>
            )}
        </span>
    );
}

function Row({ row, now, costs, order, onAsk }: RowProps) {
    const { t, format } = useI18n();
    const words = t.resources;
    const failed = didNotStart(row);
    const change = changeLine(t, format, row, now, order);
    const verbs = verbsOf(row);
    const cost = costOf(row, costs);
    return (
        <li
            className={cn(
                'relative border-b border-line px-5 last:border-b-0 hover:bg-surface-2 max-md:flex max-md:flex-col max-md:gap-1 max-md:py-2.5 max-md:pr-14 max-md:pl-4',
                'md:grid md:min-h-11 md:items-center md:gap-x-4 md:py-1.5',
                costs === null
                    ? onAsk === null
                        ? 'md:grid-cols-[minmax(0,1fr)_5rem_14.5rem]'
                        : 'md:grid-cols-[minmax(0,1fr)_5rem_14.5rem_10.75rem]'
                    : onAsk === null
                      ? 'md:grid-cols-[minmax(0,1fr)_5rem_6rem_14.5rem]'
                      : 'md:grid-cols-[minmax(0,1fr)_5rem_6rem_14.5rem_10.75rem]',
            )}
        >
            <div className="flex min-w-0 items-center gap-2">
                <span className="truncate font-mono text-small text-ink [font-variant-ligatures:none]">
                    {row.name}
                </span>
                <Warnings row={row} />
            </div>
            <span className="truncate font-mono text-meta text-ink-3 max-md:hidden">{row.version ?? ''}</span>
            {costs !== null &&
                (cost === null ? (
                    <span className="max-md:hidden" />
                ) : (
                    <CostFigure cost={cost} costs={costs} />
                ))}
            <div className="flex min-w-0 flex-col max-md:flex-row max-md:flex-wrap max-md:items-center max-md:gap-x-2">
                <span
                    className={cn(
                        'flex items-center gap-2 text-ui font-medium',
                        failed ? 'text-danger-ink' : 'text-ink',
                    )}
                >
                    <span className={cn('led', failed ? 'led-down' : LEDS[row.state])} aria-hidden="true" />
                    {failed ? words.didNotStart : words.states[row.state]}
                </span>
                {change !== null && (
                    <span className="truncate pl-4 text-meta text-ink-3 max-md:pl-0" title={change}>
                        {change}
                    </span>
                )}
                {row.version !== null && (
                    <span className="truncate font-mono text-meta text-ink-3 md:hidden">v{row.version}</span>
                )}
            </div>
            {onAsk !== null && !row.controllable && (
                <div className="flex justify-end max-md:justify-start">
                    <Toggletip
                        className="text-meta text-ink-3 underline decoration-dotted underline-offset-2"
                        tip={words.consoleOnlyTip}
                    >
                        {words.consoleOnly}
                    </Toggletip>
                </div>
            )}
            {onAsk !== null && row.controllable && (
                <>
                    <div className="flex justify-end gap-1 max-md:hidden">
                        {verbs.map((verb) => (
                            <Button
                                key={verb}
                                size="sm"
                                tone="ghost"
                                icon={ICONS[verb]}
                                pending={waits(verb, verbs, order)}
                                disabled={order !== null}
                                onClick={() => onAsk(verb, row)}
                            >
                                {words.verbs[verb]}
                            </Button>
                        ))}
                    </div>
                    <div className="md:hidden max-md:absolute max-md:top-1.5 max-md:right-2">
                        {order === null ? (
                            <Menu
                                label={words.actionsOn(row.name)}
                                buttonClassName={buttonVariants({ size: 'icon-sm', tone: 'ghost' })}
                                placement="below-end"
                                items={verbs.map((verb) => ({
                                    label: words.verbs[verb],
                                    icon: ICONS[verb],
                                    onSelect: () => onAsk(verb, row),
                                }))}
                            >
                                <Ellipsis size={16} strokeWidth={1.5} aria-hidden="true" />
                            </Menu>
                        ) : (
                            <span className="grid size-11 place-items-center text-ink-3">
                                <LoaderCircle
                                    size={16}
                                    strokeWidth={1.5}
                                    className="animate-spin"
                                    aria-hidden="true"
                                />
                            </span>
                        )}
                    </div>
                </>
            )}
        </li>
    );
}

type FolderProps = {
    group: Group;
    now: number;
    costs: Costs | null;
    folded: boolean;
    onFold: (folded: boolean) => void;
    orderOf: (row: ResourceRow) => Order | null;
    onAsk: Ask | null;
};

/**
 * The resources of one folder, under a line that folds them and counts those started among all it
 * holds, whatever the filters show.
 */
export function Folder({ group, now, costs, folded, onFold, orderOf, onAsk }: FolderProps) {
    const { t } = useI18n();
    return (
        <FolderCard
            group={group}
            count={t.resources.folder.started(group.started, group.total)}
            folded={folded}
            onFold={onFold}
        >
            {group.rows.map((row) => (
                <Row key={row.name} row={row} now={now} costs={costs} order={orderOf(row)} onAsk={onAsk} />
            ))}
        </FolderCard>
    );
}

/** A folder's card: the line that names it, folds it and counts, then its rows unless folded. */
export function FolderCard({
    group,
    count,
    folded,
    onFold,
    children,
}: {
    group: { folder: string; origin: ResourceOrigin };
    count: string;
    folded: boolean;
    onFold: (folded: boolean) => void;
    children: ReactNode;
}) {
    const { t } = useI18n();
    const words = t.resources;
    return (
        <section className="card overflow-hidden">
            <h2>
                <button
                    type="button"
                    aria-expanded={!folded}
                    className={cn(
                        'flex min-h-11 w-full items-center gap-2.5 px-5 text-left focus-visible:-outline-offset-2 max-md:px-4',
                        !folded && 'border-b border-line',
                    )}
                    onClick={() => onFold(!folded)}
                >
                    <ChevronDown
                        size={14}
                        strokeWidth={2}
                        className={cn('flex-none text-ink-3 transition-transform', folded && '-rotate-90')}
                        aria-hidden="true"
                    />
                    <span className="truncate font-mono text-small font-medium text-ink [font-variant-ligatures:none]">
                        {group.folder}
                    </span>
                    {group.origin === 'build' && (
                        <span className="flex-none text-meta text-ink-3 max-md:hidden">
                            {words.folder.build}
                        </span>
                    )}
                    <span className="ml-auto flex-none text-meta text-ink-3">{count}</span>
                </button>
            </h2>
            {!folded && <ul>{children}</ul>}
        </section>
    );
}

type RankedProps = {
    /** Those the filters keep, the costliest first. */
    rows: ResourceRow[];
    /** Of every resource, whatever is shown. */
    started: number;
    total: number;
    now: number;
    costs: Costs;
    orderOf: (row: ResourceRow) => Order | null;
    onAsk: Ask | null;
};

/** Every folder's resources in one list, by what they cost the server. */
export function Ranked({ rows, started, total, now, costs, orderOf, onAsk }: RankedProps) {
    const { t } = useI18n();
    const words = t.resources;
    return (
        <section className="card overflow-hidden">
            <h2 className="flex min-h-11 items-center gap-2.5 border-b border-line px-5 text-small font-medium text-ink max-md:px-4">
                {words.cost.ranked}
                <span className="ml-auto flex-none text-meta font-normal text-ink-3">
                    {words.folder.started(started, total)}
                </span>
            </h2>
            <ul>
                {rows.map((row) => (
                    <Row
                        key={row.name}
                        row={row}
                        now={now}
                        costs={costs}
                        order={orderOf(row)}
                        onAsk={onAsk}
                    />
                ))}
            </ul>
        </section>
    );
}
