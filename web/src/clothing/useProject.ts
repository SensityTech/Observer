import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { ApiError } from '../api/client';
import {
    clothingCatalogQuery,
    clothingProjectQuery,
    editClothing,
    redoClothing,
    undoClothing,
} from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Edit } from '../api/generated/clothing/Edit';
import type { VersionCause } from '../api/generated/clothing/VersionCause';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { useShortcuts } from './keys';
import { useClothingLive } from './live';

/**
 * A clothing project as a page works on it: the project at its head, the catalog, and the edits,
 * Undo and Redo that move it, Ctrl Z and Ctrl Y included. A batch refused because the head moved
 * reads the project again. `said` tells assistive technology what the last move did.
 */
export function useProject(id: string) {
    const client = useQueryClient();
    const me = useMe();
    const manage = allows(me, Permission.ClothingManage);
    const query = useQuery(clothingProjectQuery(id));
    const catalog = useQuery(clothingCatalogQuery);
    useClothingLive(query.data?.state.state === 'building');

    const { t } = useI18n();
    const [said, setSaid] = useState('');
    const settle = (view: ClothingProjectView) =>
        client.setQueryData(clothingProjectQuery(id).queryKey, view);
    const say = (words: (what: string) => string, cause: VersionCause | null) => {
        if (cause !== null) {
            // The same words twice would not be read again: a trailing space tells them apart.
            setSaid((was) => {
                const next = words(t.clothing.causes(cause));
                return was === next ? `${next} ` : next;
            });
        }
    };
    const edit = useMutation({
        mutationFn: (edits: Edit[]) => editClothing(id, query.data?.revision ?? 0, edits),
        onSuccess: (view) => {
            settle(view);
            say(t.clothing.project.said.done, view.history.undo);
        },
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'conflict') {
                void client.invalidateQueries({ queryKey: ['clothing'] });
            }
        },
        onSettled: () => client.invalidateQueries({ queryKey: ['clothing'], exact: true }),
    });
    const undo = useMutation({
        mutationFn: () => undoClothing(id),
        onSuccess: (view) => {
            settle(view);
            say(t.clothing.project.said.undone, view.history.redo);
        },
    });
    const redo = useMutation({
        mutationFn: () => redoClothing(id),
        onSuccess: (view) => {
            settle(view);
            say(t.clothing.project.said.redone, view.history.undo);
        },
    });
    const history = query.data?.history;
    const canUndo = manage && history?.undo != null && !undo.isPending;
    const canRedo = manage && history?.redo != null && !redo.isPending;

    useShortcuts({
        'mod+z': () => canUndo && undo.mutate(),
        'mod+y': () => canRedo && redo.mutate(),
        'mod+shift+z': () => canRedo && redo.mutate(),
    });

    return {
        query,
        catalog,
        manage,
        deploy: allows(me, Permission.ClothingDeploy),
        edit,
        undo,
        redo,
        canUndo,
        canRedo,
        said,
        /** The last refusal of an edit, an Undo or a Redo. */
        failure: [edit, undo, redo].find((mutation) => mutation.isError)?.error ?? null,
    };
}
