import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';

import { clothingOverviewQuery, clothingProjectQuery } from '../api/clothing';
import type { ClothingLive } from '../api/generated/clothing/ClothingLive';
import { useTopic } from '../live/context';

/** The key of the edits, Undos and Redos moving a project: its head is theirs to tell until they end. */
export const movingKey = (id: string) => ['clothing', id, 'moving'] as const;

/** How often a page reads again while a resource builds and the live link is down. */
const FALLBACK_EVERY_MS = 2000;

/**
 * Follows `server.clothing`: each resource's state is taken as it comes, a project read again only
 * when its head moved, and its deployments and versions with it. While the link is down and a
 * resource builds, the pages read again every two seconds instead.
 */
export function useClothingLive(building: boolean) {
    const client = useQueryClient();
    const [linked, setLinked] = useState(false);

    const take = (data: ClothingLive) => {
        setLinked(true);
        const overview = client.getQueryData(clothingOverviewQuery.queryKey);
        if (overview !== undefined) {
            const known = new Set(overview.projects.map((project) => project.id));
            if (
                data.projects.length !== known.size ||
                data.projects.some((project) => !known.has(project.id))
            ) {
                void client.invalidateQueries({ queryKey: clothingOverviewQuery.queryKey, exact: true });
            } else {
                client.setQueryData(clothingOverviewQuery.queryKey, {
                    ...overview,
                    projects: overview.projects.map((project) => ({
                        ...project,
                        state: data.projects.find((live) => live.id === project.id)?.state ?? project.state,
                    })),
                });
            }
        }
        for (const live of data.projects) {
            const key = clothingProjectQuery(live.id).queryKey;
            const view = client.getQueryData(key);
            if (view === undefined) {
                continue;
            }
            if (view.revision !== live.revision) {
                // A move of this page's own answers with the new head: reading it whole meanwhile is waste.
                if (client.isMutating({ mutationKey: movingKey(live.id) }) === 0) {
                    void client.invalidateQueries({ queryKey: key });
                }
            } else if (JSON.stringify(view.state) !== JSON.stringify(live.state)) {
                client.setQueryData(key, { ...view, state: live.state });
                void client.invalidateQueries({ queryKey: [...key, 'deployments'] });
                void client.invalidateQueries({ queryKey: [...key, 'versions'] });
            }
        }
    };

    useTopic('server.clothing', {
        snapshot: take,
        event: take,
        refused: () => setLinked(false),
        cleared: () => setLinked(false),
    });

    useEffect(() => {
        if (linked || !building) {
            return;
        }
        const timer = setInterval(
            () => void client.invalidateQueries({ queryKey: ['clothing'] }),
            FALLBACK_EVERY_MS,
        );
        return () => clearInterval(timer);
    }, [client, linked, building]);
}
