import { Plus, X } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import type { AudioPreset } from '../api/generated/clothing/AudioPreset';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Item } from '../api/generated/clothing/Item';
import { Checkbox } from '../components/Checkbox';
import { inputClass } from '../components/Field';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { FlagChoice } from './GarmentPanel';

/** Items gathered by what an edit gives each, so that one batch holds one edit per outcome. */
const byOutcome = <V,>(
    items: readonly Item[],
    outcome: (item: Item) => V,
    edit: (ids: string[], value: V) => Edit,
) => {
    const groups = new Map<string, { value: V; ids: string[] }>();
    for (const item of items) {
        const value = outcome(item);
        const key = JSON.stringify(value);
        const group = groups.get(key) ?? { value, ids: [] };
        group.ids.push(item.id);
        groups.set(key, group);
    }
    return [...groups.values()].map((group) => edit(group.ids, group.value));
};

/**
 * What a selection of garments takes at once beyond their skin and place: a tag added or taken off
 * each, the shops, the sound, a flag, the creator. Each choice is one batch, which Undo takes back.
 */
export function BatchMore({
    items,
    sounds,
    flags,
    onEdit,
}: {
    items: readonly Item[];
    sounds: readonly AudioPreset[];
    flags: readonly FlagChoice[];
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.batch;
    const garments = items.filter((item) => item.kind !== 'dummy');
    const ids = garments.map((item) => item.id);
    const [tag, setTag] = useState('');
    const [creator, setCreator] = useState('');
    const [link, setLink] = useState('');
    if (garments.length === 0) {
        return null;
    }
    const tags = [...new Set(garments.flatMap((item) => item.tags))].toSorted();
    const hidden = garments.every((item) => item.shopHidden)
        ? 'hidden'
        : garments.every((item) => !item.shopHidden)
          ? 'offered'
          : null;
    const sound = garments.every((item) => item.audioPreset === garments[0]?.audioPreset)
        ? (garments[0]?.audioPreset ?? '')
        : null;
    const addTag = () => {
        const added = tag.trim().toLowerCase();
        setTag('');
        if (added !== '') {
            onEdit(
                byOutcome(
                    garments,
                    (item) => (item.tags.includes(added) ? item.tags : [...item.tags, added]),
                    (group, value) => ({ kind: 'setTags', ids: group, tags: value }),
                ),
            );
        }
    };

    return (
        <div className="flex flex-col gap-3 border-t border-line pt-4">
            <Row label={words.tags}>
                <div className="flex flex-wrap items-center gap-1.5">
                    {tags.map((name) => (
                        <span
                            key={name}
                            className="inline-flex h-6.5 items-center gap-1 rounded-pill border border-line bg-surface-2 pr-1 pl-2.5 text-small text-ink-2"
                        >
                            {name}
                            <span className="text-meta text-ink-3">
                                {words.on(
                                    garments.filter((item) => item.tags.includes(name)).length,
                                    garments.length,
                                )}
                            </span>
                            <button
                                type="button"
                                aria-label={words.removeTag(name)}
                                onClick={() =>
                                    onEdit(
                                        byOutcome(
                                            garments,
                                            (item) => item.tags.filter((other) => other !== name),
                                            (group, value) => ({ kind: 'setTags', ids: group, tags: value }),
                                        ),
                                    )
                                }
                                className="grid size-5 place-items-center rounded-pill text-ink-3 hover:bg-hover hover:text-ink"
                            >
                                <X size={12} />
                            </button>
                        </span>
                    ))}
                    <span className="inline-flex items-center gap-1">
                        <Plus size={14} className="text-ink-3" aria-hidden="true" />
                        <input
                            value={tag}
                            aria-label={words.addTag}
                            placeholder={words.addTag}
                            onChange={(event) => setTag(event.currentTarget.value)}
                            onKeyDown={(event) => {
                                if (event.key === 'Enter') {
                                    event.preventDefault();
                                    addTag();
                                }
                            }}
                            onBlur={addTag}
                            className="h-6.5 w-36 rounded-xs bg-transparent px-1 text-small outline-hidden placeholder:text-ink-3 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent"
                        />
                    </span>
                </div>
            </Row>
            <Row label={words.shops}>
                <Segmented
                    label={words.shops}
                    choices={['offered', 'hidden'] as const}
                    value={hidden ?? 'offered'}
                    words={words.shopChoices}
                    onChange={(choice) =>
                        onEdit([{ kind: 'setShopHidden', ids, value: choice === 'hidden' }])
                    }
                />
                {hidden === null && <span className="text-meta text-ink-3">{t.clothing.editor.mixed}</span>}
            </Row>
            <Row label={t.clothing.panel.sound}>
                <select
                    aria-label={t.clothing.panel.sound}
                    value={sound ?? 'mixed'}
                    onChange={(event) => {
                        const value = event.currentTarget.value;
                        if (value !== 'mixed') {
                            onEdit([{ kind: 'setAudioPreset', ids, value: value === '' ? null : value }]);
                        }
                    }}
                    className={cn(inputClass, 'h-8 w-auto max-w-full font-mono text-small')}
                >
                    {sound === null && (
                        <option value="mixed" disabled>
                            {t.clothing.editor.mixed}
                        </option>
                    )}
                    <option value="">{t.clothing.panel.soundNone}</option>
                    {sounds.map((preset) => (
                        <option key={preset.name} value={preset.name}>
                            {preset.name}
                        </option>
                    ))}
                </select>
            </Row>
            {flags.length > 0 && (
                <Row label={t.clothing.panel.flags}>
                    <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 max-md:grid-cols-1">
                        {flags.map((flag) => {
                            const holding = garments.filter(
                                (item) => (item.behaviourFlags & flag.bit) !== 0,
                            ).length;
                            const all = holding === garments.length;
                            return (
                                <label key={flag.key} className="flex items-center gap-2.5 text-ui">
                                    <Checkbox
                                        checked={all}
                                        indeterminate={holding > 0 && !all}
                                        onChange={() =>
                                            onEdit(
                                                byOutcome(
                                                    garments,
                                                    (item) =>
                                                        all
                                                            ? item.behaviourFlags & ~flag.bit
                                                            : item.behaviourFlags | flag.bit,
                                                    (group, value) => ({
                                                        kind: 'setBehaviourFlags',
                                                        ids: group,
                                                        value,
                                                    }),
                                                ),
                                            )
                                        }
                                    />
                                    {t.clothing.flags[flag.key] ?? flag.key}
                                </label>
                            );
                        })}
                    </div>
                </Row>
            )}
            <Row label={t.clothing.panel.creator}>
                <form
                    className="flex w-full flex-wrap gap-1.5"
                    onSubmit={(event) => {
                        event.preventDefault();
                        onEdit([
                            {
                                kind: 'setCreator',
                                ids,
                                creator: creator.trim() === '' ? null : creator.trim(),
                                url: link.trim() === '' ? null : link.trim(),
                            },
                        ]);
                    }}
                >
                    <input
                        aria-label={t.clothing.panel.creatorName}
                        placeholder={t.clothing.panel.creatorNameHint}
                        value={creator}
                        onChange={(event) => setCreator(event.currentTarget.value)}
                        className={cn(inputClass, 'h-8 min-w-0 flex-[1_1_9rem] text-ui')}
                    />
                    <input
                        type="url"
                        aria-label={t.clothing.panel.creatorUrl}
                        placeholder="https://"
                        value={link}
                        onChange={(event) => setLink(event.currentTarget.value)}
                        className={cn(inputClass, 'h-8 min-w-0 flex-[1_1_9rem] text-ui')}
                    />
                    <button
                        type="submit"
                        className="inline-flex h-8 items-center rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2"
                    >
                        {words.setCreator}
                    </button>
                </form>
            </Row>
        </div>
    );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div className="flex flex-wrap items-start gap-3">
            <span className="w-28 flex-none pt-1.5 text-small text-ink-3">{label}</span>
            <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2">{children}</div>
        </div>
    );
}
