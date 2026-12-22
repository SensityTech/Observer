import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { ChevronRight } from 'lucide-react';
import { useId } from 'react';

import { latestBansQuery } from '../api/bans';
import type { DropPlayer } from '../api/generated/DropPlayer';
import type { OnlinePlayer } from '../api/generated/OnlinePlayer';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useFolded } from '../lib/useFolded';
import { secondsSince } from '../lib/useNow';
import type { PlayerActions } from '../players/actions';
import { useDepartures } from '../players/departures';
import { DROP_ICONS, nameOf } from '../players/words';

/** Where the folding of who just left is kept, per browser. */
export const DEPARTURES_KEY = 'observer.departures';

/**
 * Who just left, at the foot of who plays: why and how long ago, the way to their profile, and a ban
 * for who may ban, while the staff still remembers what they did.
 */
export function Departures({
    online,
    shows,
    ban,
}: {
    online: readonly OnlinePlayer[];
    /** Whether the column's search finds them. */
    shows: (player: DropPlayer) => boolean;
    ban: PlayerActions['ban'];
}) {
    const { t, format } = useI18n();
    const words = t.online.left;
    const me = useMe();
    const departures = useDepartures(online);
    const { now } = departures;
    const left = departures.left.filter(({ player }) => shows(player));
    const bans = useQuery({
        ...latestBansQuery,
        enabled: allows(me, Permission.BansView) && departures.left.length > 0,
    });
    const banned = new Set(bans.data?.bans.map((each) => each.player));
    const [folded, fold] = useFolded(DEPARTURES_KEY);
    const id = useId();
    if (left.length === 0) {
        return null;
    }
    return (
        <section
            aria-labelledby={id}
            className="flex max-h-[min(40%,15rem)] flex-none flex-col border-t border-line"
        >
            <h3>
                <button
                    type="button"
                    className="flex w-full items-center gap-1.5 px-4 py-2 text-ink-3 transition-colors hover:bg-hover hover:text-ink-2 max-md:min-h-11"
                    aria-expanded={!folded}
                    onClick={() => fold(!folded)}
                >
                    <ChevronRight
                        size={12}
                        strokeWidth={2}
                        className={cn('flex-none transition-transform', !folded && 'rotate-90')}
                        aria-hidden="true"
                    />
                    <span id={id} className="eyebrow">
                        {words.title}
                    </span>
                    <span className="ml-auto text-meta tabular-nums">
                        {words.count(format.number(left.length))}
                    </span>
                </button>
            </h3>
            {!folded && (
                <ul className="online-list px-2 pb-1.5">
                    {left.map((departure) => {
                        const { player, category, reason, at } = departure;
                        const Icon = DROP_ICONS[category];
                        const name = nameOf(player.name, player.label) || t.players.noName;
                        const how = words.how[category](format.duration(secondsSince(at, now)));
                        const isBanned = banned.has(player.id);
                        const because = isBanned ? t.bans.profile.banned : reason;
                        const why = because === null ? how : words.reason(how, because);
                        return (
                            <li key={departure.id} className="flex items-center gap-2 py-0.5 pl-2">
                                <Icon
                                    size={14}
                                    strokeWidth={1.5}
                                    className="flex-none text-ink-3"
                                    aria-hidden="true"
                                />
                                <span className="flex min-w-0 flex-1 flex-col">
                                    <Link
                                        to="/players/$id"
                                        params={{ id: String(player.id) }}
                                        className="truncate text-ui text-ink-2 underline-offset-2 hover:text-ink hover:underline"
                                        title={name}
                                    >
                                        {name}
                                    </Link>
                                    <span className="line-clamp-2 text-caption text-ink-3" title={why}>
                                        {why}
                                    </span>
                                </span>
                                {ban !== null && !isBanned && (
                                    <Button
                                        size="sm"
                                        tone="ghost"
                                        className="flex-none"
                                        aria-label={t.bans.dialog.titlePlayer(name)}
                                        onClick={() =>
                                            ban({
                                                id: player.id,
                                                name,
                                                license: player.license,
                                                online: false,
                                            })
                                        }
                                    >
                                        {t.moderation.ban}
                                    </Button>
                                )}
                            </li>
                        );
                    })}
                </ul>
            )}
        </section>
    );
}
