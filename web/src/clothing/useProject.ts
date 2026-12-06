import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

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
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useShortcuts } from './keys';
import { useClothingLive } from './live';

/**
 * A clothing project as a page works on it: the project at its head, the catalog, and the edits,
 * Undo and Redo that move it, Ctrl Z and Ctrl Y included. A batch refused because the head moved
 * reads the project again.
 */
export function useProject(id: string) {
    const client = useQueryClient();
    const me = useMe();
    const manage = allows(me, Permission.ClothingManage);
    const query = useQuery(clothingProjectQuery(id));
    const catalog = useQuery(clothingCatalogQuery);
    useClothingLive(query.data?.state.state === 'building');

    const settle = (view: ClothingProjectView) =>
        client.setQueryData(clothingProjectQuery(id).queryKey, view);
    const edit = useMutation({
        mutationFn: (edits: Edit[]) => editClothing(id, query.data?.revision ?? 0, edits),
        onSuccess: settle,
        onError: (error) => {
            if (error instanceof ApiError && error.code === 'conflict') {
                void client.invalidateQueries({ queryKey: ['clothing'] });
            }
        },
        onSettled: () => client.invalidateQueries({ queryKey: ['clothing'], exact: true }),
    });
    const undo = useMutation({ mutationFn: () => undoClothing(id), onSuccess: settle });
    const redo = useMutation({ mutationFn: () => redoClothing(id), onSuccess: settle });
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
        /** The last refusal of an edit, an Undo or a Redo. */
        failure: [edit, undo, redo].find((mutation) => mutation.isError)?.error ?? null,
    };
}
