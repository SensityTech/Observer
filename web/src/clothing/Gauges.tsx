import { cn } from '../lib/cn';

/** A budget the game sets, as one gauge: how much is used of how much, and what that means. */
export type Gauge = {
    label: string;
    value: string;
    of: string;
    share: number;
    note: string;
    tone: 'ok' | 'warn' | 'over';
};

/** The budgets of a pack side by side: four a row, two on a phone, one alone on its row taking the whole of it. */
export function Gauges({ gauges }: { gauges: readonly Gauge[] }) {
    return (
        <dl className="card grid grid-cols-4 max-md:grid-cols-2">
            {gauges.map((gauge, index) => (
                <div
                    key={gauge.label}
                    className={cn(
                        'flex min-w-0 flex-col gap-1.5 border-line px-4 py-3.5 max-md:px-3.5 max-md:py-3',
                        index % 4 > 0 && 'border-l',
                        index >= 4 && 'border-t',
                        index % 2 === 0 && 'max-md:border-l-0',
                        index % 2 === 1 && 'max-md:border-l',
                        index >= 2 && 'max-md:border-t',
                        // Alone on its row, a gauge takes the whole of it.
                        index === gauges.length - 1 && index % 4 === 0 && index > 0 && 'col-span-4',
                        index === gauges.length - 1 && index % 2 === 0 && index > 0 && 'max-md:col-span-2',
                    )}
                >
                    <dt className="text-meta text-ink-3">{gauge.label}</dt>
                    <dd className="flex items-baseline gap-1.5 text-figure-sm">
                        {gauge.value}
                        <span className="text-small font-normal text-ink-3">{gauge.of}</span>
                    </dd>
                    <dd aria-hidden="true" className="h-1.5 overflow-hidden rounded-pill bg-surface-3">
                        <span
                            className={cn(
                                'block h-full rounded-pill bg-chart-muted',
                                gauge.tone === 'warn' && 'bg-warning-fill',
                                gauge.tone === 'over' && 'bg-danger',
                            )}
                            style={{ width: `${Math.min(100, Math.max(0, gauge.share * 100))}%` }}
                        />
                    </dd>
                    <dd
                        className={cn(
                            'truncate text-meta text-ink-3',
                            gauge.tone === 'warn' && 'text-warning',
                            gauge.tone === 'over' && 'text-danger-ink',
                        )}
                        title={gauge.note}
                    >
                        {gauge.note}
                    </dd>
                </div>
            ))}
        </dl>
    );
}

/** The tone of a share of a limit: past 86 % it warns, past the limit it is over. */
export const toneOf = (used: number, cap: number): Gauge['tone'] =>
    used > cap ? 'over' : cap > 0 && used / cap > 0.86 ? 'warn' : 'ok';
