import { useQueries } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Search, Shirt } from 'lucide-react';
import { useState } from 'react';

import { clothingProjectQuery } from '../api/clothing';
import type { ClothingProjectSummary } from '../api/generated/clothing/ClothingProjectSummary';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage, AssetsProject } from './AssetImage';
import { matches } from './model';
import { positionsOf } from './project';

const MOST = 40;

/** A garment found by its name, number, file or tags, whichever resource holds it, and opened there. */
export function EverySearch({ projects }: { projects: readonly ClothingProjectSummary[] }) {
    const { t } = useI18n();
    const words = t.clothing.everySearch;
    const [query, setQuery] = useState('');
    const asking = query.trim().length >= 2;
    const views = useQueries({
        queries: projects.map((project) => ({ ...clothingProjectQuery(project.id), enabled: asking })),
    });
    const found = asking
        ? views.flatMap((result) => {
              const view = result.data;
              if (view === undefined) {
                  return [];
              }
              const positions = positionsOf(view);
              return view.project.items
                  .filter((item) => item.kind !== 'dummy')
                  .filter((item) => matches(item, t.clothing.position(positions[item.id] ?? 0), query))
                  .map((item) => ({ view, item, position: positions[item.id] }));
          })
        : [];
    const reading = asking && views.some((result) => result.isPending);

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
                        {found.slice(0, MOST).map(({ view, item, position }) => {
                            const picture = item.textures.find((texture) => texture.asset !== null)?.asset;
                            return (
                                <li key={`${view.project.id}-${item.id}`}>
                                    <Link
                                        to="/clothing/$id"
                                        params={{ id: view.project.id }}
                                        search={{ tab: 'garments', item: item.id }}
                                        className="flex items-center gap-2.5 rounded-sm px-1.5 py-1.5 hover:bg-hover"
                                    >
                                        <span
                                            aria-hidden="true"
                                            className="grid size-9 flex-none place-items-center overflow-hidden rounded-[7px] border border-line bg-surface-2 text-ink-3"
                                        >
                                            {picture === undefined || picture === null ? (
                                                <Shirt size={15} strokeWidth={1.5} />
                                            ) : (
                                                <AssetsProject value={view.project.id}>
                                                    <AssetImage
                                                        digest={picture}
                                                        file="texture.png"
                                                        size={64}
                                                        className="size-full object-cover"
                                                    />
                                                </AssetsProject>
                                            )}
                                        </span>
                                        <span className="flex min-w-0 flex-col">
                                            <span className="truncate text-ui text-ink">{item.label}</span>
                                            <span className="truncate text-meta text-ink-3">
                                                {words.where(
                                                    view.project.resource,
                                                    t.clothing.slots[item.slot],
                                                    position === undefined
                                                        ? t.clothing.setAside.title.toLowerCase()
                                                        : t.clothing.position(position),
                                                    t.clothing.genders[item.gender],
                                                )}
                                            </span>
                                        </span>
                                    </Link>
                                </li>
                            );
                        })}
                    </ul>
                ))}
            {found.length > MOST && <p className="text-meta text-ink-3">{words.more(found.length - MOST)}</p>}
        </section>
    );
}
