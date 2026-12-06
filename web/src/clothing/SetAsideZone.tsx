import { Inbox, MoveRight, Shirt, Trash2 } from 'lucide-react';

import type { Edit } from '../api/generated/clothing/Edit';
import type { Item } from '../api/generated/clothing/Item';
import type { Project } from '../api/generated/clothing/Project';
import type { SetAsideReason } from '../api/generated/clothing/SetAsideReason';
import { Button } from '../components/Button';
import { Menu } from '../components/Menu';
import { useI18n } from '../i18n/I18nProvider';
import { AssetImage } from './AssetImage';

type Reason = SetAsideReason | 'packGone';
const REASONS: readonly Reason[] = [
    'slot-overflow',
    'gen9-locked',
    'duplicate-position',
    'collection-conflict',
    'packGone',
];

const MENU_BUTTON =
    'inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2';

/** The garments that wait outside every pack, or in a pack that is gone: the build leaves them out. */
export const setAsideOf = (project: Project) =>
    project.items.filter(
        (item) =>
            item.setAside !== null ||
            item.packId === null ||
            !project.packs.some((pack) => pack.id === item.packId),
    );

const reasonOf = (item: Item): Reason => item.setAside ?? 'packGone';

/**
 * Vestium's zone of a bundle for what found no place: the garments set aside, by why, each moved
 * into a pack or deleted, or all of them at once.
 */
export function SetAsideZone({
    project,
    readOnly,
    onEdit,
}: {
    project: Project;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.setAside;
    const waiting = setAsideOf(project);
    if (waiting.length === 0) {
        return null;
    }
    const frozen = project.options.frozen;
    const movable = !readOnly && !frozen && project.packs.length > 0;
    const moves = (ids: string[]) =>
        project.packs.map((pack) => ({
            label: t.clothing.panel.moveTo(pack.name),
            icon: MoveRight,
            onSelect: () => onEdit([{ kind: 'moveToPack', ids, packId: pack.id }]),
        }));

    return (
        <section aria-label={words.title} className="card">
            <header className="flex flex-wrap items-start justify-between gap-3 px-4.5 pt-3.5 pb-3">
                <div className="flex min-w-0 flex-[1_1_320px] flex-col gap-1">
                    <h2 className="flex items-center gap-2 text-card">
                        <Inbox size={17} className="text-warning" aria-hidden="true" />
                        {words.title}
                        <span className="text-small font-normal text-ink-3">
                            {words.count(waiting.length)}
                        </span>
                    </h2>
                    <p className="text-small text-pretty text-ink-3">
                        {frozen && !readOnly ? words.frozen : words.about}
                    </p>
                </div>
                {movable && waiting.length > 1 && (
                    <Menu
                        label={words.moveAll}
                        buttonClassName={MENU_BUTTON}
                        placement="below-end"
                        items={moves(waiting.map((item) => item.id))}
                    >
                        <MoveRight size={16} aria-hidden="true" />
                        {words.moveAll}
                    </Menu>
                )}
            </header>
            {REASONS.map((reason) => {
                const items = waiting.filter((item) => reasonOf(item) === reason);
                if (items.length === 0) {
                    return null;
                }
                return (
                    <div key={reason} className="border-t border-line">
                        <h3 className="px-4.5 pt-2.5 text-small font-medium text-ink-2">
                            {words.reasons[reason]}
                        </h3>
                        <ul aria-label={words.reasons[reason]} className="flex flex-col px-3 pt-1 pb-2">
                            {items.map((item) => {
                                const picture = item.textures.find(
                                    (texture) => texture.asset !== null,
                                )?.asset;
                                return (
                                    <li
                                        key={item.id}
                                        className="flex items-center gap-2.5 rounded-sm px-1.5 py-1.5"
                                    >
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
                                        <span className="flex min-w-0 flex-1 flex-col">
                                            <span className="truncate text-ui text-ink">{item.label}</span>
                                            <span className="truncate text-meta text-ink-3">
                                                {words.detail(
                                                    t.clothing.slots[item.slot],
                                                    item.slot,
                                                    t.clothing.genders[item.gender],
                                                    item.textures.length,
                                                )}
                                            </span>
                                        </span>
                                        {movable && (
                                            <Menu
                                                label={words.moveOne(item.label)}
                                                buttonClassName={MENU_BUTTON}
                                                placement="below-end"
                                                items={moves([item.id])}
                                            >
                                                <MoveRight size={16} aria-hidden="true" />
                                                <span className="max-md:sr-only">
                                                    {t.clothing.panel.move}
                                                </span>
                                            </Menu>
                                        )}
                                        {!readOnly && (
                                            <Button
                                                size="icon-sm"
                                                tone="ghost"
                                                icon={Trash2}
                                                aria-label={words.delete(item.label)}
                                                title={words.delete(item.label)}
                                                className="text-danger-ink"
                                                onClick={() =>
                                                    onEdit([{ kind: 'removeItems', ids: [item.id] }])
                                                }
                                            />
                                        )}
                                    </li>
                                );
                            })}
                        </ul>
                    </div>
                );
            })}
        </section>
    );
}
