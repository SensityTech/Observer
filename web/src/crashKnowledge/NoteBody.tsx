import { ExternalLink } from 'lucide-react';

import type { CrashNote } from '../api/generated/CrashNote';
import { Chip } from '../components/Chip';
import { useI18n } from '../i18n/I18nProvider';
import { describeMatch, safeLink } from './match';
import '../i18n/en/crashKnowledge';

/** How sure the writer is, in a word: a guess reads as a warning. */
export function ConfidenceChip({ note }: { note: CrashNote }) {
    const { t } = useI18n();
    const confidence = note.note.confidence;
    return (
        <Chip tone={confidence === 'confirmed' ? 'success' : confidence === 'likely' ? 'accent' : 'warning'}>
            {t.crashKnowledge.confidences[confidence]}
        </Chip>
    );
}

/** Who wrote an entry and when, and who changed it last. */
export function Byline({ note }: { note: CrashNote }) {
    const { t, format } = useI18n();
    const words = t.crashKnowledge;
    const day = (at: string) => format.dateTime(new Date(at), { dateStyle: 'medium' });
    return (
        <p className="text-meta text-ink-3">
            {[
                t.crashKnowledge.origins[note.origin],
                words.written(note.author, day(note.written)),
                note.editedBy !== null && note.edited !== null
                    ? words.edited(note.editedBy, day(note.edited))
                    : null,
            ]
                .filter((part) => part !== null)
                .join(' · ')}
        </p>
    );
}

/**
 * What an entry says, every word as plain text: the staff or another community wrote it. A link
 * opens only when it is an http or https address, in a new tab that cannot reach this one.
 */
export function NoteBody({ note }: { note: CrashNote }) {
    const { t } = useI18n();
    const words = t.crashKnowledge;
    const texts = [
        [words.cause, note.note.cause],
        [words.playerFix, note.note.playerFix],
        [words.serverFix, note.note.serverFix],
    ].filter(([, text]) => text !== '');
    return (
        <div className="flex min-w-0 flex-col gap-3">
            <dl className="flex flex-col gap-3">
                {texts.map(([term, text]) => (
                    <div key={term} className="flex flex-col gap-0.5">
                        <dt className="text-meta font-medium text-ink-3">{term}</dt>
                        <dd className="text-small whitespace-pre-wrap text-ink [overflow-wrap:anywhere]">
                            {text}
                        </dd>
                    </div>
                ))}
                {note.note.resource !== null && (
                    <div className="flex flex-col gap-0.5">
                        <dt className="text-meta font-medium text-ink-3">{words.blames}</dt>
                        <dd>
                            <code className="code-inline">{note.note.resource}</code>
                        </dd>
                    </div>
                )}
                <div className="flex flex-col gap-0.5">
                    <dt className="text-meta font-medium text-ink-3">{words.matches}</dt>
                    <dd className="font-mono text-small text-ink-2 [overflow-wrap:anywhere]">
                        {describeMatch(words, t.drops.signatures.forms, note.note.match)}
                    </dd>
                </div>
                {note.note.links.length > 0 && (
                    <div className="flex flex-col gap-0.5">
                        <dt className="text-meta font-medium text-ink-3">{words.links}</dt>
                        <dd>
                            <ul className="flex flex-col gap-1">
                                {note.note.links.map((link) => {
                                    const href = safeLink(link);
                                    return (
                                        <li key={link} className="text-small [overflow-wrap:anywhere]">
                                            {href === null ? (
                                                <span className="text-ink-2">{link}</span>
                                            ) : (
                                                <a
                                                    href={href}
                                                    target="_blank"
                                                    rel="noopener noreferrer nofollow"
                                                    className="inline-flex items-start gap-1 text-accent-ink underline-offset-2 hover:underline"
                                                >
                                                    <span>{link}</span>
                                                    <ExternalLink
                                                        size={12}
                                                        strokeWidth={1.5}
                                                        className="mt-1 flex-none"
                                                        aria-hidden="true"
                                                    />
                                                </a>
                                            )}
                                        </li>
                                    );
                                })}
                            </ul>
                        </dd>
                    </div>
                )}
            </dl>
            <Byline note={note} />
        </div>
    );
}
