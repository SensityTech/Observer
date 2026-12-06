import { Copy, CopyPlus, Lock, MoveRight, Trash2 } from 'lucide-react';

import type { Edit } from '../api/generated/clothing/Edit';
import type { Project } from '../api/generated/clothing/Project';
import type { MenuItem } from '../components/Menu';
import type { Messages } from '../i18n/en';

/** What a right click on garments offers, as Vestium's menu: each entry one edit on all of them. */
export function garmentActions(
    t: Messages,
    project: Project,
    ids: readonly string[],
    onEdit: (edits: Edit[]) => void,
): MenuItem[] {
    const words = t.clothing.menu;
    const items = project.items.filter((item) => ids.includes(item.id));
    if (items.length === 0) {
        return [];
    }
    const all = items.map((item) => item.id);
    const garments = items.filter((item) => item.kind !== 'dummy').map((item) => item.id);
    const packs = new Set(items.map((item) => item.packId));
    const moves =
        project.options.frozen || project.packs.length < 2
            ? []
            : project.packs
                  .filter((pack) => packs.size > 1 || !packs.has(pack.id))
                  .map((pack): MenuItem => ({
                      label: t.clothing.panel.moveTo(pack.name),
                      icon: MoveRight,
                      onSelect: () => onEdit([{ kind: 'moveToPack', ids: all, packId: pack.id }]),
                  }));
    return [
        ...(garments.length === 0
            ? []
            : [
                  {
                      label: words.copyToOther(garments.length),
                      icon: Copy,
                      onSelect: () =>
                          onEdit([{ kind: 'duplicateItems', ids: garments, toOtherGender: true }]),
                  },
                  {
                      label: words.duplicate(garments.length),
                      icon: CopyPlus,
                      onSelect: () =>
                          onEdit([{ kind: 'duplicateItems', ids: garments, toOtherGender: false }]),
                  },
              ]),
        ...moves,
        ...(garments.length === 0
            ? []
            : [
                  {
                      label: words.reserve(garments.length),
                      icon: Lock,
                      onSelect: () => onEdit([{ kind: 'replaceWithDummies', ids: garments }]),
                  },
              ]),
        {
            label: words.delete(all.length),
            icon: Trash2,
            danger: true,
            onSelect: () => onEdit([{ kind: 'removeItems', ids: all }]),
        },
    ];
}
