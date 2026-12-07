import { useQuery } from '@tanstack/react-query';
import { ArrowRight } from 'lucide-react';
import { useState } from 'react';

import { clothingVersionQuery } from '../api/clothing';
import type { VersionInfo } from '../api/generated/clothing/VersionInfo';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { compareVersions } from './compare';

const MOST = 120;

/** Two versions of a resource side by side: each garment added, taken out, or changed, field by field. */
export function CompareVersions({
    project,
    versions,
}: {
    project: string;
    versions: readonly VersionInfo[];
}) {
    const { t, format } = useI18n();
    const words = t.clothing.compare;
    const head = versions.find((version) => version.head) ?? versions[0];
    const before = versions.find((version) => version.number < (head?.number ?? 0));
    const [from, setFrom] = useState(before?.number ?? head?.number ?? 0);
    const [to, setTo] = useState(head?.number ?? 0);
    const older = useQuery({ ...clothingVersionQuery(project, from), enabled: versions.length > 1 });
    const newer = useQuery({ ...clothingVersionQuery(project, to), enabled: versions.length > 1 });
    if (versions.length < 2) {
        return null;
    }
    const changes =
        older.data !== undefined && newer.data !== undefined ? compareVersions(older.data, newer.data) : null;
    const failure = older.error ?? newer.error;
    const pick = (label: string, value: number, onChange: (value: number) => void) => (
        <label className="flex min-w-0 flex-col gap-1.5">
            <span className="text-small font-medium">{label}</span>
            <select
                className={cn(inputClass, 'max-w-full')}
                value={value}
                onChange={(event) => onChange(Number(event.currentTarget.value))}
            >
                {versions.map((version) => (
                    <option key={version.number} value={version.number}>
                        {words.version(
                            version.number,
                            format.timestamp(version.at, { seconds: false }),
                            t.clothing.causes(version.cause),
                        )}
                    </option>
                ))}
            </select>
        </label>
    );

    return (
        <section aria-label={words.title} className="card">
            <div className="flex flex-col gap-3 border-b border-line px-4.5 py-3.5">
                <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                    <h2 className="card-title">{words.title}</h2>
                    <span className="text-small text-ink-3">{words.about}</span>
                </div>
                <div className="flex flex-wrap items-end gap-3">
                    {pick(words.from, from, setFrom)}
                    <ArrowRight size={16} className="mb-3 text-ink-3 max-md:hidden" aria-hidden="true" />
                    {pick(words.to, to, setTo)}
                </div>
            </div>
            {failure !== null ? (
                <div className="p-4">
                    <Notice tone="danger">{errorMessage(t, failure)}</Notice>
                </div>
            ) : changes === null ? (
                <div className="skeleton m-4 h-24 rounded-box" aria-busy="true" />
            ) : changes.length === 0 ? (
                <p className="px-4.5 py-6 text-center text-ui text-ink-3">{words.same}</p>
            ) : (
                <>
                    <p className="px-4.5 pt-3 text-small text-ink-2">
                        {words.summary(
                            changes.filter((change) => change.kind === 'added').length,
                            changes.filter((change) => change.kind === 'changed').length,
                            changes.filter((change) => change.kind === 'removed').length,
                        )}
                    </p>
                    <ul aria-label={words.title} className="flex flex-col py-1.5">
                        {changes.slice(0, MOST).map((change) => (
                            <li
                                key={`${change.kind}-${change.id}`}
                                className="flex flex-wrap items-start gap-x-3 gap-y-1 border-t border-line px-4.5 py-2 first:border-t-0"
                            >
                                <Chip
                                    tone={
                                        change.kind === 'added'
                                            ? 'success'
                                            : change.kind === 'removed'
                                              ? 'danger'
                                              : 'accent'
                                    }
                                >
                                    {words.kinds[change.kind]}
                                </Chip>
                                <span className="min-w-0 flex-1">
                                    <span className="text-ui font-medium">{change.label}</span>
                                    {change.changes.length > 0 && (
                                        <ul className="mt-1 flex flex-col gap-0.5">
                                            {change.changes.map((field) => (
                                                <li
                                                    key={field.field}
                                                    className="flex flex-wrap items-baseline gap-x-2 text-small"
                                                >
                                                    <span className="w-20 flex-none text-ink-3">
                                                        {words.fields[field.field]}
                                                    </span>
                                                    <span className="font-mono text-caption text-ink-3 line-through [overflow-wrap:anywhere]">
                                                        {field.before === '' ? words.empty : field.before}
                                                    </span>
                                                    <ArrowRight
                                                        size={12}
                                                        className="text-ink-3"
                                                        aria-hidden="true"
                                                    />
                                                    <span className="font-mono text-caption text-ink [overflow-wrap:anywhere]">
                                                        {field.after === '' ? words.empty : field.after}
                                                    </span>
                                                </li>
                                            ))}
                                        </ul>
                                    )}
                                </span>
                            </li>
                        ))}
                    </ul>
                    {changes.length > MOST && (
                        <p className="px-4.5 pb-3 text-meta text-ink-3">
                            {words.more(changes.length - MOST)}
                        </p>
                    )}
                </>
            )}
        </section>
    );
}
