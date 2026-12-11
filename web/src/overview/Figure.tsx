import { Link, type LinkProps } from '@tanstack/react-router';
import { useId, type ReactNode } from 'react';

/**
 * One key figure of the Overview: its label, which opens the page that details it, the figure and
 * its unit, a chip that tells more on demand, and a line or two that put it in context. The label's
 * link covers the card, the chip stays above it.
 */
export function Figure({
    label,
    to,
    search,
    value,
    unit,
    chip,
    lines,
}: {
    label: string;
    to: LinkProps['to'];
    search?: LinkProps['search'];
    value: string;
    unit?: string;
    chip?: ReactNode;
    lines: readonly string[];
}) {
    const labelId = useId();
    return (
        <section
            aria-labelledby={labelId}
            className="card relative flex min-w-0 flex-col items-start gap-1.5 px-4 pt-3.5 pb-3 transition-colors hover:bg-surface-2 max-md:px-3.25 max-md:py-3"
        >
            <Link
                id={labelId}
                to={to}
                search={search}
                className="eyebrow underline-offset-2 after:absolute after:inset-0 after:rounded-card hover:text-ink-2"
            >
                {label}
            </Link>
            <p className="flex flex-wrap items-baseline gap-x-1.25 text-figure text-ink tabular-nums">
                <span className="whitespace-nowrap">{value}</span>
                {unit !== undefined && (
                    <span className="text-body font-normal tracking-normal whitespace-nowrap text-ink-3">
                        {unit}
                    </span>
                )}
            </p>
            {chip !== undefined && <div className="relative z-1 max-w-full">{chip}</div>}
            {lines.map((line) => (
                <p key={line} className="text-small text-pretty text-ink-3">
                    {line}
                </p>
            ))}
        </section>
    );
}

/** A row of key figures under its name, four wide, two on a phone. */
export function FigureRow({ id, title, children }: { id: string; title: string; children: ReactNode }) {
    return (
        <section className="flex flex-col gap-2.5" aria-labelledby={id}>
            <h2 id={id} className="eyebrow">
                {title}
            </h2>
            <div className="grid grid-cols-2 gap-2.5 lg:grid-cols-4 lg:gap-3">{children}</div>
        </section>
    );
}
