import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Search, Shirt } from 'lucide-react';
import { useDeferredValue, useState } from 'react';

import { searchClothing } from '../api/clothing';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage, AssetsProject } from './AssetImage';

const MOST = 40;

/** A garment found by the server in every resource, by its name, number, file or tags, and opened there. */
export function EverySearch() {
    const { t } = useI18n();
    const words = t.clothing.everySearch;
    const [query, setQuery] = useState('');
    const asked = useDeferredValue(query.trim());
    const asking = asked.length >= 2;
    const results = useQuery({
        queryKey: ['clothing', 'search', asked],
        queryFn: ({ signal }) => searchClothing(asked, MOST, signal),
        enabled: asking,
        placeholderData: (was) => was,
    });
    const found = asking ? (results.data?.hits ?? []) : [];
    const reading = asking && results.isPending;

    return (
        <section aria-label={words.title} className="card flex flex-col gap-3 p-4.5 max-md:p-4">
            <label className="relative flex items-center">
                <Search
                    size={16}
                    className="pointer-events-none absolute left-3 text-ink-3"
                    aria-hidden="true"
                />
                <input
                    type="search"
                    value={query}
                    aria-label={words.title}
                    placeholder={words.placeholder}
                    onChange={(event) => setQuery(event.currentTarget.value)}
                    className={cn(inputClass, 'pl-9')}
                />
            </label>
            {asking &&
                (found.length === 0 ? (
                    <p className="text-small text-ink-3">
                        {reading ? t.common.loading : words.none(query.trim())}
                    </p>
                ) : (
                    <ul aria-label={words.results} className="-mx-1.5 flex max-h-96 flex-col overflow-y-auto">
                        {found.map((hit) => (
                            <li key={`${hit.projectId}-${hit.itemId}`}>
                                <Link
                                    to="/clothing/$id"
                                    params={{ id: hit.projectId }}
                                    search={{ tab: 'garments', item: hit.itemId }}
                                    className="flex items-center gap-2.5 rounded-sm px-1.5 py-1.5 hover:bg-hover"
                                >
                                    <span
                                        aria-hidden="true"
                                        className="grid size-9 flex-none place-items-center overflow-hidden rounded-[7px] border border-line bg-surface-2 text-ink-3"
                                    >
                                        {hit.thumbnail === null ? (
                                            <Shirt size={15} strokeWidth={1.5} />
                                        ) : (
                                            <AssetsProject value={hit.projectId}>
                                                <AssetImage
                                                    digest={hit.thumbnail}
                                                    file="texture.png"
                                                    size={64}
                                                    className="size-full object-cover"
                                                />
                                            </AssetsProject>
                                        )}
                                    </span>
                                    <span className="flex min-w-0 flex-col">
                                        <span className="truncate text-ui text-ink">{hit.label}</span>
                                        <span className="truncate text-meta text-ink-3">
                                            {words.where(
                                                hit.resource,
                                                t.clothing.slots[hit.slot],
                                                hit.position === null
                                                    ? t.clothing.setAside.title.toLowerCase()
                                                    : t.clothing.position(hit.position),
                                                t.clothing.genders[hit.gender],
                                            )}
                                        </span>
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                ))}
            {asking && results.data?.truncated === true && (
                <p className="text-meta text-ink-3">{words.truncated}</p>
            )}
        </section>
    );
}
