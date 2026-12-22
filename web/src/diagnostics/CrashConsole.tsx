import { useQuery } from '@tanstack/react-query';
import { Check, Copy } from 'lucide-react';
import { useId, useLayoutEffect, useMemo, useRef } from 'react';

import { crashConsoleQuery } from '../api/diagnostics';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { clock, ConsoleRow } from '../console/ConsoleRow';
import { toRow, type LineRow } from '../console/store';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { useCopy } from '../lib/useCopy';

const BEFORE = { stdout: '', stderr: '', command: '> ', observer: '[Observer] ' };

/** The lines to paste elsewhere: no colours, nor who typed a command. */
const pasted = (rows: LineRow[]) =>
    rows
        .map(({ at, kind, spans }) => `${clock(at)} ${BEFORE[kind]}${spans.map(({ text }) => text).join('')}`)
        .join('\n');

/** The last lines the console showed before a crash, open on the last of them. */
export function CrashConsole({ crash }: { crash: number }) {
    const { t } = useI18n();
    const words = t.diagnostics.crashes.console;
    const title = useId();
    const box = useRef<HTMLElement>(null);
    const { data, error } = useQuery(crashConsoleQuery(crash));
    const rows = useMemo(() => data?.lines.map(toRow) ?? [], [data]);
    const { state, copy } = useCopy();

    useLayoutEffect(() => {
        if (rows.length > 0 && box.current !== null) {
            box.current.scrollTop = box.current.scrollHeight;
        }
    }, [rows]);

    if (error !== null && data === undefined) {
        return <Notice tone="danger">{errorMessage(t, error)}</Notice>;
    }
    return (
        <div>
            <div className="mb-1.5 flex flex-wrap items-center gap-x-3 gap-y-1">
                <p id={title} className="eyebrow">
                    {words.title}
                </p>
                {rows.length > 0 && <span className="text-meta text-ink-3">{words.lines(rows.length)}</span>}
                <Button
                    size="sm"
                    tone="ghost"
                    icon={state === 'copied' ? Check : Copy}
                    disabled={rows.length === 0}
                    onClick={async () => {
                        // Where the browser refuses, the lines are selected instead.
                        if (!(await copy(pasted(rows))) && box.current !== null) {
                            window.getSelection()?.selectAllChildren(box.current);
                        }
                    }}
                >
                    {state === 'copied' ? t.common.copied : words.copy}
                </Button>
                {state === 'blocked' && (
                    <output className="text-meta text-ink-3">{t.common.copyBlocked}</output>
                )}
            </div>
            <section
                ref={box}
                className="console-out h-auto max-h-80 min-h-0 rounded-box border border-line"
                aria-labelledby={title}
                aria-busy={data === undefined}
                // The browser scrolls it with the keyboard once it can take the focus.
                // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
                tabIndex={0}
            >
                {rows.map((row) => (
                    <ConsoleRow key={row.seq} row={row} />
                ))}
            </section>
        </div>
    );
}
