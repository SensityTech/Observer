import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useMemo, useRef } from 'react';

import { departuresQuery, LEFT_FOR_MS } from '../api/drops';
import type { DropCategory } from '../api/generated/DropCategory';
import type { DropLogRow } from '../api/generated/DropLogRow';
import type { DropPlayer } from '../api/generated/DropPlayer';
import type { OnlinePlayer } from '../api/generated/OnlinePlayer';
import { useNow } from '../lib/useNow';

/** How long after a departure Observer has written it, which it does every second. */
const WRITTEN_AFTER_MS = 1_500;

/** How a player leaves by themselves: a stop or a crash of FXServer drops them all. */
export type Leaving = Exclude<DropCategory, 'serverStop' | 'serverCrash'>;

export type Departure = Omit<DropLogRow, 'player' | 'category'> & {
    player: DropPlayer;
    category: Leaving;
};

/**
 * Who left within the last half hour and is not back, the latest first, out of the drop log's rows:
 * each player by their last departure, and none of those FXServer itself dropped as it ended, nor of
 * those Observer lost track of as it ended itself.
 */
export const departed = (
    rows: readonly DropLogRow[],
    online: readonly OnlinePlayer[],
    now: number,
): Departure[] => {
    const seen = new Set(online.map((player) => player.license));
    const left: Departure[] = [];
    for (const row of rows) {
        const { player, category, kind } = row;
        if (now - Date.parse(row.at) >= LEFT_FOR_MS) {
            break;
        }
        if (player === null || seen.has(player.license)) {
            continue;
        }
        seen.add(player.license);
        if (category !== 'serverStop' && category !== 'serverCrash' && kind !== 'lost') {
            left.push({ ...row, player, category });
        }
    }
    return left;
};

/**
 * Who just left, and the time their departures are counted to. Read again as soon as the list of who
 * plays loses someone, so that they pass from one to the other.
 */
export function useDepartures(online: readonly OnlinePlayer[]) {
    const client = useQueryClient();
    const { data: rows } = useQuery(departuresQuery);
    const now = useNow(10_000);
    const before = useRef(online);
    useEffect(() => {
        const still = new Set(online.map((player) => player.netId));
        const lost = before.current.some((player) => !still.has(player.netId));
        before.current = online;
        if (lost) {
            const read = () => void client.invalidateQueries(departuresQuery);
            read();
            setTimeout(read, WRITTEN_AFTER_MS);
        }
    }, [online, client]);
    const left = useMemo(() => departed(rows ?? [], online, now), [rows, online, now]);
    return { left, now };
}
