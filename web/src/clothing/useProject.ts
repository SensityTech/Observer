import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { ApiError } from '../api/client';
import {
    clothingCatalogQuery,
    clothingProjectQuery,
    editClothingDelta,
    stepClothingDelta,
} from '../api/clothing';
import type { ClothingProjectDelta } from '../api/generated/clothing/ClothingProjectDelta';
import type { Edit } from '../api/generated/clothing/Edit';
import type { VersionCause } from '../api/generated/clothing/VersionCause';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { applyDelta } from './delta';
import { useShortcuts } from './keys';
import { movingKey, useClothingLive } from './live';

/**
 * A clothing project as a page works on it: the project at its head, the catalog, and the edits,
 * Undo and Redo that move it, Ctrl Z and Ctrl Y included. A batch refused because the head moved
 * reads the project again. Each move is answered with what it changed, applied to the view held;
 * the view is read whole only when that does not fit. `said` tells assistive technology what the
 * last move did.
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
    const key = clothingProjectQuery(id).queryKey;
    const settle = (delta: ClothingProjectDelta) => {
        const held = client.getQueryData(key);
        const view = held === undefined ? null : applyDelta(held, delta);
        if (view === null) {
            void client.invalidateQueries({ queryKey: key, exact: true });
        } else {
            client.setQueryData(key, view);
        }
    };
    const say = (words: (what: string) => string, cause: VersionCause | null) => {
        if (cause !== null) {
            // The same words twice would not be read again: a trailing space tells them apart.
            setSaid((was) => {
                const next = words(t.clothing.causes(cause));
                return was === next ? `${next} ` : next;
            });
        }
    };
    // Someone else moved the head meanwhile, which the live topic left to this move: read it whole.
    const moved = (error: Error) => {
        if (error instanceof ApiError && error.code === 'clothing_revision_moved') {
            void client.invalidateQueries({ queryKey: key });
        }
    };
    const revision = query.data?.revision ?? 0;
    const edit = useMutation({
        mutationKey: movingKey(id),
        mutationFn: (edits: Edit[]) => editClothingDelta(id, revision, edits),
        onSuccess: (delta) => {
            settle(delta);
            say(t.clothing.project.said.done, delta.history.undo);
        },
        onError: moved,
        onSettled: () => client.invalidateQueries({ queryKey: ['clothing'], exact: true }),
    });
    const undo = useMutation({
        mutationKey: movingKey(id),
        mutationFn: () => stepClothingDelta(id, true, revision),
        onSuccess: (delta) => {
            settle(delta);
            say(t.clothing.project.said.undone, delta.history.redo);
        },
        onError: moved,
    });
    const redo = useMutation({
        mutationKey: movingKey(id),
        mutationFn: () => stepClothingDelta(id, false, revision),
        onSuccess: (delta) => {
            settle(delta);
            say(t.clothing.project.said.redone, delta.history.undo);
        },
        onError: moved,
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
