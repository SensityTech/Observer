import type { VersionInfo } from '../api/generated/clothing/VersionInfo';
import { Sparkline } from '../components/Sparkline';
import { useI18n } from '../i18n/I18nProvider';

/** How a resource grew, version by version: its garments from the oldest version kept to the newest. */
export function Growth({ versions }: { versions: readonly VersionInfo[] }) {
    const { t, format } = useI18n();
    const words = t.clothing.growth;
    const chronological = versions.toSorted((a, b) => a.number - b.number);
    const first = chronological[0];
    const last = chronological.at(-1);
    if (first === undefined || last === undefined || chronological.length < 3) {
        return null;
    }
    return (
        <section
            aria-label={words.title}
            className="card flex flex-wrap items-center gap-x-6 gap-y-3 px-4.5 py-3.5"
        >
            <div className="flex min-w-0 flex-[1_1_14rem] flex-col gap-0.5">
                <h2 className="card-title">{words.title}</h2>
                <p className="text-small text-ink-3">
                    {words.span(
                        first.items,
                        last.items,
                        format.timestamp(first.at, { seconds: false }),
                        chronological.length,
                    )}
                </p>
            </div>
            <Sparkline
                className="h-10 w-64 max-w-full flex-none"
                values={chronological.map((version) => version.items)}
                label={words.label(first.items, last.items)}
            />
        </section>
    );
}
