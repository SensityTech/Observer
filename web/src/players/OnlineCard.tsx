import { useQuery } from '@tanstack/react-query';
import { Radio } from 'lucide-react';
import type { ReactNode } from 'react';

import type { OnlinePlayer } from '../api/generated/OnlinePlayer';
import { onlineQuery, shortLicence } from '../api/players';
import { Card } from '../components/Card';
import { CopyValue } from '../components/CopyValue';
import type { MenuItem } from '../components/Menu';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { WatchButton } from '../views/WatchButton';
import { PlayerMenu, usePlayerActions, type NamedPlayer } from './actions';
import { nameOf, ShownName } from './words';

/** Who is connected now: a confirmed player by name and licence, the others by their state only. */
export function OnlineCard() {
    const { t } = useI18n();
    const words = t.players.now;
    const online = useQuery(onlineQuery);
    const { menuFor, dialog } = usePlayerActions();
    const players = (online.data?.players ?? []).map((player) => {
        const named = namedOf(player, words.serverId);
        return { player, named, actions: menuFor(named) };
    });
    const canAct = players.some(({ actions }) => actions.length > 0);
    return (
        <Card
            id="players-online"
            icon={Radio}
            title={words.title}
            meta={online.data === undefined ? undefined : words.meta(players.length)}
            flush
        >
            {online.isPending && (
                <div className="flex flex-col gap-3 p-5 max-md:p-4" aria-busy="true">
                    <span className="sr-only">{words.loading}</span>
                    <span className="skeleton w-1/2" />
                    <span className="skeleton w-1/3" />
                </div>
            )}
            {online.isError && online.data === undefined && (
                <div className="p-5 max-md:p-4">
                    <Notice tone="danger">{words.failed}</Notice>
                </div>
            )}
            {online.data !== undefined && players.length === 0 && (
                <p className="px-6 py-4 text-center text-ui text-ink-3">{words.empty}</p>
            )}
            {players.length > 0 && (
                <>
                    <div className={cn(table.scroll, 'max-md:hidden')}>
                        <table className={table.table}>
                            <caption className="sr-only">{words.caption}</caption>
                            <thead>
                                <tr>
                                    <th scope="col" className={table.th}>
                                        {words.player}
                                    </th>
                                    <th scope="col" className={table.th}>
                                        {words.licence}
                                    </th>
                                    <th scope="col" className={cn(table.th, 'text-right')}>
                                        {words.session}
                                    </th>
                                    <th scope="col" className={cn(table.th, 'text-right')}>
                                        {words.total}
                                    </th>
                                    {canAct && (
                                        <th scope="col" className={table.th}>
                                            <span className="sr-only">{words.actions}</span>
                                        </th>
                                    )}
                                </tr>
                            </thead>
                            <tbody>
                                {players.map((row) => (
                                    <OnlineRow key={row.player.netId} {...row} canAct={canAct} />
                                ))}
                            </tbody>
                        </table>
                    </div>
                    <ul className="flex flex-col md:hidden">
                        {players.map((row) => (
                            <OnlineItem key={row.player.netId} {...row} />
                        ))}
                    </ul>
                </>
            )}
            {dialog}
        </Card>
    );
}

/**
 * A confirmed player by name, or by the label the server's resources gave them, opening their
 * profile once it is written (a first visit waits for the next write); a player not confirmed by
 * their state alone.
 */
function Who({ player }: { player: OnlinePlayer }) {
    const { t } = useI18n();
    const words = t.players.now;
    if (player.confirmation === 'confirmed') {
        return <ShownName name={player.name ?? ''} label={player.label} player={player.player} />;
    }
    const confirming = player.confirmation === 'confirming';
    return (
        <span
            className="inline-flex items-center gap-2"
            title={confirming ? words.confirmingHint : words.unconfirmedHint}
        >
            <span className={confirming ? 'led led-pending' : 'led led-off'} aria-hidden="true" />
            <span className="text-ink-2">{confirming ? words.confirming : words.unconfirmed}</span>
            <span className="sr-only">{confirming ? words.confirmingHint : words.unconfirmedHint}</span>
        </span>
    );
}

function Licence({ player }: { player: OnlinePlayer }) {
    const { t } = useI18n();
    return player.license === null ? null : (
        <CopyValue
            value={player.license}
            shown={shortLicence(player.license)}
            label={t.players.copyLicence(player.license)}
        />
    );
}

type Named = NamedPlayer & { netId: number };

/** What the actions call a player: as the list does, or by their server ID while they have no name. */
const namedOf = (player: OnlinePlayer, serverId: (id: number) => string): Named => ({
    name: nameOf(player.name, player.label) || serverId(player.netId),
    license: player.license,
    profile: player.player,
    netId: player.netId,
});

type Row = { player: OnlinePlayer; named: Named; actions: MenuItem[] };

function OnlineRow({ player, named, actions, canAct }: Row & { canAct: boolean }) {
    const { t, format } = useI18n();
    return (
        <tr className={table.row}>
            <td className={table.td}>
                <Who player={player} />
                <div className={cn(table.sub, 'font-mono')}>{t.players.now.serverId(player.netId)}</div>
            </td>
            <td className={table.td}>
                <Licence player={player} />
            </td>
            <td className={cn(table.td, 'text-right whitespace-nowrap')}>
                {format.playTime(player.sessionMs)}
            </td>
            <td className={cn(table.td, 'text-right font-semibold whitespace-nowrap text-ink')}>
                {player.totalMs === null ? '' : format.playTime(player.totalMs)}
            </td>
            {canAct && (
                <td className={cn(table.td, 'w-0 text-right')}>
                    <span className="inline-flex">
                        <WatchButton iconOnly watched={named} />
                        <PlayerMenu name={named.name} actions={actions} />
                    </span>
                </td>
            )}
        </tr>
    );
}

function OnlineItem({ player, named, actions }: Row) {
    const { t, format } = useI18n();
    const words = t.players.now;
    return (
        <li className="flex flex-col gap-1.5 border-b border-line px-4 py-3 last:border-b-0">
            <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
                <Who player={player} />
                <span className="-my-2 flex items-center gap-2">
                    <span className="font-mono text-meta text-ink-3">{words.serverId(player.netId)}</span>
                    <WatchButton iconOnly watched={named} />
                    <PlayerMenu name={named.name} actions={actions} />
                </span>
            </div>
            <Licence player={player} />
            <dl className="flex flex-wrap gap-x-5 gap-y-1 text-small">
                <Figure term={words.session}>{format.playTime(player.sessionMs)}</Figure>
                {player.totalMs !== null && (
                    <Figure term={words.total}>{format.playTime(player.totalMs)}</Figure>
                )}
            </dl>
        </li>
    );
}

function Figure({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex items-baseline gap-1.5">
            <dt className="text-ink-3">{term}</dt>
            <dd className="font-medium text-ink">{children}</dd>
        </div>
    );
}
