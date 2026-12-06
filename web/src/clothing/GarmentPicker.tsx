import { Shirt } from 'lucide-react';
import { useState } from 'react';

import type { Item } from '../api/generated/clothing/Item';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage } from './AssetImage';
import { matches } from './model';

const MOST = 80;

/** Picks one garment of the resource, found by name, number or file, as a texture's new home. */
export function GarmentPicker({
    title,
    about,
    garments,
    positions,
    onPick,
    onClose,
}: {
    title: string;
    about?: string;
    garments: readonly Item[];
    positions: Readonly<Record<string, number>>;
    onPick: (id: string) => void;
    onClose: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.picker;
    const [query, setQuery] = useState('');
    const found = garments.filter((item) =>
        matches(item, t.clothing.position(positions[item.id] ?? 0), query),
    );
    return (
        <Dialog
            title={title}
            onClose={onClose}
            footer={
                <Button size="sm" onClick={onClose}>
                    {t.common.cancel}
                </Button>
            }
        >
            <div className="flex flex-col gap-3">
                {about !== undefined && <p className="text-small text-ink-3">{about}</p>}
                <input
                    type="search"
                    value={query}
                    aria-label={words.search}
                    placeholder={words.search}
                    onChange={(event) => setQuery(event.currentTarget.value)}
                    className={cn(inputClass, 'h-9 text-ui')}
                />
                {found.length === 0 ? (
                    <p className="py-6 text-center text-ui text-ink-3">{words.none}</p>
                ) : (
                    <ul aria-label={words.list} className="-mx-1 flex max-h-80 flex-col overflow-y-auto">
                        {found.slice(0, MOST).map((item) => {
                            const picture = item.textures.find((texture) => texture.asset !== null)?.asset;
                            return (
                                <li key={item.id}>
                                    <button
                                        type="button"
                                        onClick={() => onPick(item.id)}
                                        className="flex w-full items-center gap-2.5 rounded-sm px-1 py-1.5 text-left hover:bg-hover"
                                    >
                                        <span
                                            aria-hidden="true"
                                            className="grid size-8 flex-none place-items-center overflow-hidden rounded-[6px] border border-line bg-surface-2 text-ink-3"
                                        >
                                            {picture === undefined || picture === null ? (
                                                <Shirt size={14} strokeWidth={1.5} />
                                            ) : (
                                                <AssetImage
                                                    digest={picture}
                                                    file="texture.png"
                                                    size={64}
                                                    className="size-full object-cover"
                                                />
                                            )}
                                        </span>
                                        <span className="flex min-w-0 flex-col">
                                            <span className="truncate text-ui text-ink">{item.label}</span>
                                            <span className="truncate text-meta text-ink-3">
                                                {words.detail(
                                                    t.clothing.slots[item.slot],
                                                    t.clothing.position(positions[item.id] ?? 0),
                                                    t.clothing.genders[item.gender],
                                                    item.textures.length,
                                                )}
                                            </span>
                                        </span>
                                    </button>
                                </li>
                            );
                        })}
                    </ul>
                )}
                {found.length > MOST && (
                    <p className="text-meta text-ink-3">{words.more(found.length - MOST)}</p>
                )}
            </div>
        </Dialog>
    );
}
