import { OctagonX, TimerOff, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import type { AlertCrash } from '../api/generated/AlertCrash';
import type { AlertKind } from '../api/generated/AlertKind';
import type { Messages } from '../i18n/en';

/** An exception in words: the catalog's name for its code, else the analysis's own name in mono. */
export const exceptionWords = (t: Messages, code: string, name: string): ReactNode =>
    Object.hasOwn(t.diagnostics.exceptions, code) ? (
        t.diagnostics.exceptions[code]
    ) : (
        <span className="font-mono">{name}</span>
    );

/** FXServer's main thread by the name the panel uses for it everywhere else. */
export const threadWord = (thread: string | null) =>
    thread === null || thread.includes('svMain') ? 'svMain' : thread;

/** How FXServer ended in words: a signal by its name, or `exit code 0xC0000005`. */
export const exitWords = (t: Messages, exitCode: string | null, signal: number | null) => {
    if (signal !== null) {
        return t.alerts.signals[signal] ?? t.alerts.signal(signal);
    }
    return exitCode === null ? null : t.alerts.exitCode(exitCode);
};

/** The word that names it, never its colour alone, and what happened. */
export type CrashWords = { tone: 'warning' | 'danger'; icon: LucideIcon; chip: string; sentence: ReactNode };

/** A crash or a hang as its alert tells it. */
export const crashWords = (t: Messages, kind: AlertKind, crash: AlertCrash): CrashWords => {
    if (kind === 'hang') {
        const thread = threadWord(crash.thread);
        let sentence: ReactNode = t.alerts.stuck(thread);
        if (crash.busy) {
            sentence = t.alerts.busy(thread);
        } else if (crash.waitingIn !== null) {
            sentence = (
                <>
                    {t.alerts.waitingIn(thread)} <Code>{crash.waitingIn}</Code>
                </>
            );
        } else if (crash.module !== null) {
            sentence = (
                <>
                    {t.alerts.stuckIn(thread)} <Code>{crash.module}</Code>
                </>
            );
        }
        return { tone: 'warning', icon: TimerOff, chip: t.alerts.hang, sentence };
    }
    let sentence: ReactNode = t.alerts.crashed;
    const exit = exitWords(t, crash.exitCode, crash.signal);
    if (crash.exception !== null) {
        const words = exceptionWords(t, crash.exception.code, crash.exception.name);
        sentence =
            crash.module === null ? (
                words
            ) : (
                <>
                    {words} {t.alerts.crashedIn} <Code>{crash.module}</Code>
                </>
            );
    } else if (exit !== null) {
        sentence = t.alerts.exitedWith(exit);
    }
    return { tone: 'danger', icon: OctagonX, chip: t.alerts.crash, sentence };
};

/** A module or a file, as code. */
export function Code({ children }: { children: ReactNode }) {
    return <code className="code-inline [overflow-wrap:anywhere]">{children}</code>;
}
