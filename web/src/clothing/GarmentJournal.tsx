import { useQuery } from '@tanstack/react-query';

import { clothingVersionsQuery } from '../api/clothing';
import { useI18n } from '../i18n/I18nProvider';

const MOST = 12;

/** What happened to one garment, version by version: who changed it, when and how, newest first. */
export function GarmentJournal({ project, itemId }: { project: string; itemId: string }) {
    const { t, format } = useI18n();
    const words = t.clothing.journal;
    const versions = useQuery(clothingVersionsQuery(project));
    const mine = (versions.data ?? []).filter((version) => version.touched.includes(itemId));
    return (
        <section className="mt-3 flex flex-col gap-2.5 border-t border-line px-4.5 py-3.5">
            <h3 className="flex items-center gap-2 text-ui font-semibold">
                {words.title}
                {mine.length > 0 && (
                    <span className="text-small font-normal text-ink-3">{format.number(mine.length)}</span>
                )}
            </h3>
            {versions.isPending ? (
                <p className="text-meta text-ink-3">{t.common.loading}</p>
            ) : mine.length === 0 ? (
                <p className="text-meta text-ink-3">{words.none}</p>
            ) : (
                <ol aria-label={words.title} className="flex flex-col gap-1.5">
                    {mine.slice(0, MOST).map((version) => (
                        <li key={version.number} className="flex flex-wrap items-baseline gap-x-2 text-small">
                            <span className="w-9 flex-none font-mono text-caption font-semibold text-ink-2">
                                v{version.number}
                            </span>
                            <span className="min-w-0 flex-1 text-ink">
                                {t.clothing.causes(version.cause)}
                            </span>
                            <span className="text-meta text-ink-3">
                                {words.by(version.by, format.timestamp(version.at, { seconds: false }))}
                            </span>
                        </li>
                    ))}
                </ol>
            )}
            {mine.length > MOST && <p className="text-meta text-ink-3">{words.more(mine.length - MOST)}</p>}
        </section>
    );
}
