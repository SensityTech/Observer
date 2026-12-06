import { Check, Lock, RotateCcw, Shirt, Trash2 } from 'lucide-react';

import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Item } from '../api/generated/clothing/Item';
import type { Project } from '../api/generated/clothing/Project';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { AssetImage } from './AssetImage';
import { positionsOf } from './project';

/** One model worn by several garments, and whether someone kept them all on purpose. */
export type DuplicateGroup = { asset: string; items: Item[]; kept: boolean };

/** The models more than one garment wears, in the project's order: what Vestium's duplicates panel lists. */
export function duplicateGroups(project: Project): DuplicateGroup[] {
    const byModel = new Map<string, Item[]>();
    for (const item of project.items) {
        if (item.kind !== 'dummy' && item.asset !== null) {
            byModel.set(item.asset, [...(byModel.get(item.asset) ?? []), item]);
        }
    }
    return [...byModel.entries()]
        .filter(([, items]) => items.length > 1)
        .map(([asset, items]) => ({ asset, items, kept: project.duplicateExclusions.includes(asset) }));
}

/**
 * The garments that wear the same model, by model: each group kept on purpose, or cut down to its
 * first garment, or each garment opened, reserved or deleted. The groups kept can be checked again.
 */
export function DuplicatesView({
    view,
    readOnly,
    onEdit,
    onOpen,
}: {
    view: ClothingProjectView;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
    onOpen: (itemId: string) => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.duplicates;
    const { project } = view;
    const groups = duplicateGroups(project);
    const open = groups.filter((group) => !group.kept);
    const kept = groups.filter((group) => group.kept);
    const exclusions = (assets: string[]) => onEdit([{ kind: 'setDuplicateExclusions', assets }]);

    return (
        <div className="flex flex-col gap-4">
            <p className="max-w-[72ch] text-ui text-pretty text-ink-2">{words.about}</p>
            {open.length === 0 ? (
                <p className="card px-5 py-10 text-center text-body text-ink-2">
                    {kept.length === 0 ? words.none : words.noneLeft}
                </p>
            ) : (
                open.map((group) => (
                    <Group
                        key={group.asset}
                        view={view}
                        group={group}
                        readOnly={readOnly}
                        onEdit={onEdit}
                        onOpen={onOpen}
                    >
                        {!readOnly && (
                            <>
                                <Button
                                    size="sm"
                                    icon={Check}
                                    title={words.keepAllAbout}
                                    onClick={() => exclusions([...project.duplicateExclusions, group.asset])}
                                >
                                    {words.keepAll}
                                </Button>
                                <Button
                                    size="sm"
                                    tone="ghost"
                                    icon={Trash2}
                                    className="text-danger-ink"
                                    onClick={() =>
                                        onEdit([
                                            {
                                                kind: 'removeItems',
                                                ids: group.items.slice(1).map((item) => item.id),
                                            },
                                        ])
                                    }
                                >
                                    {words.keepFirst(group.items.length - 1)}
                                </Button>
                            </>
                        )}
                    </Group>
                ))
            )}
            {kept.length > 0 && (
                <section aria-label={words.keptTitle} className="flex flex-col gap-3">
                    <h2 className="text-card">
                        {words.keptTitle}{' '}
                        <span className="text-small font-normal text-ink-3">
                            {format.number(kept.length)}
                        </span>
                    </h2>
                    {kept.map((group) => (
                        <Group
                            key={group.asset}
                            view={view}
                            group={group}
                            readOnly={readOnly}
                            onEdit={onEdit}
                            onOpen={onOpen}
                        >
                            {!readOnly && (
                                <Button
                                    size="sm"
                                    tone="ghost"
                                    icon={RotateCcw}
                                    onClick={() =>
                                        exclusions(
                                            project.duplicateExclusions.filter(
                                                (asset) => asset !== group.asset,
                                            ),
                                        )
                                    }
                                >
                                    {words.checkAgain}
                                </Button>
                            )}
                        </Group>
                    ))}
                </section>
            )}
        </div>
    );
}

function Group({
    view,
    group,
    readOnly,
    onEdit,
    onOpen,
    children,
}: {
    view: ClothingProjectView;
    group: DuplicateGroup;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
    onOpen: (itemId: string) => void;
    children: React.ReactNode;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.duplicates;
    const positions = positionsOf(view);
    const size = view.facts[group.asset]?.size ?? null;
    const packOf = (item: Item) =>
        view.project.packs.find((pack) => pack.id === item.packId)?.name ?? words.noPack;
    return (
        <section aria-label={words.group(group.items.length)} className="card">
            <header className="flex flex-wrap items-center justify-between gap-2 px-4.5 pt-3.5 pb-2.5">
                <h3 className="flex min-w-0 items-baseline gap-2 text-ui font-semibold">
                    {words.group(group.items.length)}
                    <span className="truncate font-mono text-meta font-normal text-ink-3">
                        {group.asset.slice(0, 12)}
                        {size === null ? '' : ` · ${format.bytes(size)}`}
                    </span>
                </h3>
                <span className="flex flex-wrap gap-1.5">{children}</span>
            </header>
            <ul
                aria-label={words.group(group.items.length)}
                className="flex flex-col border-t border-line px-3 py-1.5"
            >
                {group.items.map((item, index) => {
                    const picture = item.textures.find((texture) => texture.asset !== null)?.asset;
                    return (
                        <li key={item.id} className="flex items-center gap-2.5 px-1.5 py-1.5">
                            <span
                                aria-hidden="true"
                                className="grid size-9 flex-none place-items-center overflow-hidden rounded-[7px] border border-line bg-surface-2 text-ink-3"
                            >
                                {picture === undefined || picture === null ? (
                                    <Shirt size={15} strokeWidth={1.5} />
                                ) : (
                                    <AssetImage
                                        digest={picture}
                                        file="texture.png"
                                        size={64}
                                        className="size-full object-cover"
                                    />
                                )}
                            </span>
                            <button
                                type="button"
                                onClick={() => onOpen(item.id)}
                                className="flex min-w-0 flex-1 flex-col rounded-xs text-left outline-offset-2"
                            >
                                <span className="truncate text-ui text-ink hover:underline">
                                    {item.label}
                                    {index === 0 && (
                                        <span className="ml-2 text-meta text-ink-3">{words.first}</span>
                                    )}
                                </span>
                                <span className="truncate text-meta text-ink-3">
                                    {words.where(
                                        packOf(item),
                                        t.clothing.slots[item.slot],
                                        positions[item.id] === undefined
                                            ? null
                                            : t.clothing.position(positions[item.id] ?? 0),
                                        t.clothing.genders[item.gender],
                                        item.textures.length,
                                    )}
                                </span>
                            </button>
                            {!readOnly && (
                                <span className="flex flex-none">
                                    <Button
                                        size="icon-sm"
                                        tone="ghost"
                                        icon={Lock}
                                        aria-label={words.reserve(item.label)}
                                        title={words.reserve(item.label)}
                                        onClick={() =>
                                            onEdit([{ kind: 'replaceWithDummies', ids: [item.id] }])
                                        }
                                    />
                                    <Button
                                        size="icon-sm"
                                        tone="ghost"
                                        icon={Trash2}
                                        aria-label={words.delete(item.label)}
                                        title={words.delete(item.label)}
                                        className="text-danger-ink"
                                        onClick={() => onEdit([{ kind: 'removeItems', ids: [item.id] }])}
                                    />
                                </span>
                            )}
                        </li>
                    );
                })}
            </ul>
        </section>
    );
}
