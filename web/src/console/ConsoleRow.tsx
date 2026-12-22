import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { Tone } from './sgr';
import type { LineRow } from './store';

const TONE = {
    red: 'text-term-red',
    green: 'text-term-green',
    yellow: 'text-term-yellow',
    blue: 'text-term-blue',
    magenta: 'text-term-magenta',
    cyan: 'text-term-cyan',
    bright: 'text-ink',
    dim: 'text-term-dim',
} satisfies Record<Tone, string>;

const pad = (value: number) => String(value).padStart(2, '0');

/** The time of a line as the console shows it: `21:04:09`. */
export const clock = (at: number) => {
    const date = new Date(at);
    return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
};

/** The spans with where each starts in the line, which keys them. */
const spans = (row: LineRow) => {
    let at = 0;
    return row.spans.map((span) => {
        const start = at;
        at += span.text.length;
        return { span, at: start };
    });
};

export function ConsoleRow({ row }: { row: LineRow }) {
    const { t } = useI18n();
    const tag =
        row.kind === 'observer' ? (
            <span className="tag tag-observer">{t.console.observerTag}</span>
        ) : row.kind === 'command' ? (
            <span className="tag tag-cmd">{row.actor}</span>
        ) : row.kind === 'stderr' ? (
            <span className="tag tag-err">{t.console.stderrTag}</span>
        ) : null;
    return (
        <div className="ln" data-kind={row.kind}>
            <span className="ln-time">{clock(row.at)}</span>
            <span className="ln-tag">{tag}</span>
            <span className="ln-text">
                {row.kind === 'command' && <span className="ln-prompt">&gt; </span>}
                {spans(row).map(({ span, at }) => (
                    <span key={at} className={cn(span.tone && TONE[span.tone], span.bold && 'font-medium')}>
                        {span.text}
                    </span>
                ))}
            </span>
        </div>
    );
}
