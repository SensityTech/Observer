import { keepPreviousData, useInfiniteQuery } from '@tanstack/react-query';
import { ArrowDown, ChevronDown, ChevronsUpDown, Contact } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';

import { ApiError } from '../api/client';
import type { PlayerSort } from '../api/generated/PlayerSort';
import type { PlayerSummary } from '../api/generated/PlayerSummary';
import { playersQuery, sessionsOf, shortLicence, totalOf } from '../api/players';
import { Button } from '../components/Button';
import { Card } from '../components/Card';
import { CopyValue } from '../components/CopyValue';
import type { MenuItem } from '../components/Menu';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { table } from '../components/table';
import { errorMessage } from '../i18n/errors';
import { zoneDate } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { PlayerMenu, usePlayerActions } from './actions';
import { nameOf, OnlineState, ShownName, useVisit } from './words';

const SORTS: PlayerSort[] = ['playTime', 'recent', 'sessions', 'firstSeen', 'lastSeen'];

/** Refusals of what was typed, said under the search field rather than in place of the list. */
const SEARCH_REFUSALS = new Set(['forbidden', 'address_search', 'invalid_search']);

/** Every profile a search finds, or all of them, sorted, a page at a time. */
export function usePlayers(search: string) {
    const { t } = useI18n();
    const [sort, setSort] = useState<PlayerSort>('playTime');
    const list = useInfiniteQuery({ ...playersQuery(search, sort), placeholderData: keepPreviousData });
    const refused =
        list.error instanceof ApiError && SEARCH_REFUSALS.has(list.error.code)
            ? errorMessage(t, list.error)
            : null;
    return { search, sort, setSort, list, refused };
}

export function PlayersCard({ found }: { found: ReturnType<typeof usePlayers> }) {
    const { t } = useI18n();
    const words = t.players.list;
    const sortId = useId();
    const { search, sort, setSort, list, refused } = found;
    const { menuFor, dialog } = usePlayerActions();
    const players = (list.data?.pages.flatMap((page) => page.players) ?? []).map((player) => {
        const name = nameOf(player.name, player.label) || t.players.noName;
        return { player, name, actions: menuFor({ name, license: player.license, profile: player.id }) };
    });
    const canAct = players.some(({ actions }) => actions.length > 0);
    // Visits read in the schedule's zone, which the list names itself; there are none to show before it.
    const zone = list.data?.pages[0]?.zone ?? 'UTC';

    return (
        <Card id="players-list" icon={Contact} title={search === '' ? words.title : words.found} flush>
            <div className="flex flex-col gap-1.5 border-b border-line p-4 md:hidden">
                <label htmlFor={sortId} className="text-ui font-medium text-ink">
                    {words.sort}
                </label>
                <div className="relative">
                    <select
                        id={sortId}
                        className={cn(inputClass, 'appearance-none pr-9')}
                        value={sort}
                        onChange={(event) => setSort(event.target.value as PlayerSort)}
                    >
                        {SORTS.map((each) => (
                            <option key={each} value={each}>
                                {words.sorts[each]}
                            </option>
                        ))}
                    </select>
                    <ChevronDown
                        size={16}
                        strokeWidth={1.5}
                        className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-ink-3"
                        aria-hidden="true"
                    />
                </div>
            </div>
            <div aria-busy={list.isFetching} className={cn(list.isPlaceholderData && 'opacity-50')}>
                {list.isPending && (
                    <div className="flex flex-col gap-3 p-5">
                        <span className="sr-only">{words.loading}</span>
                        <span className="skeleton w-3/4" />
                        <span className="skeleton w-2/3" />
                        <span className="skeleton w-1/2" />
                    </div>
                )}
                {list.isError && refused === null && (
                    <div className="p-5 max-md:p-4">
                        <Notice tone="danger">
                            {words.failed} {errorMessage(t, list.error)}
                        </Notice>
                    </div>
                )}
                {list.isSuccess && players.length === 0 && (
                    <p className="px-6 py-4 text-center text-ui text-ink-3">
                        {search === '' ? words.empty : words.noMatch}
                    </p>
                )}
                {players.length > 0 && refused === null && (
                    <>
                        <div className={cn(table.scroll, 'rounded-none max-md:hidden')}>
                            <table className={table.table}>
                                <caption className="sr-only">{words.caption(words.sorts[sort])}</caption>
                                <thead>
                                    <tr>
                                        <th scope="col" className={table.th}>
                                            {words.name}
                                        </th>
                                        <th scope="col" className={table.th}>
                                            {words.licence}
                                        </th>
                                        {SORTS.map((each) => (
                                            <SortHeader
                                                key={each}
                                                active={sort === each}
                                                numeric={each !== 'firstSeen' && each !== 'lastSeen'}
                                                onSort={() => setSort(each)}
                                            >
                                                {words.sorts[each]}
                                            </SortHeader>
                                        ))}
                                        <th scope="col" className={table.th}>
                                            {words.state}
                                        </th>
                                        {canAct && (
                                            <th scope="col" className={table.th}>
                                                <span className="sr-only">{t.players.now.actions}</span>
                                            </th>
                                        )}
                                    </tr>
                                </thead>
                                <tbody>
                                    {players.map((row) => (
                                        <PlayerRow key={row.player.id} {...row} canAct={canAct} zone={zone} />
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <ul className="flex flex-col md:hidden">
                            {players.map((row) => (
                                <PlayerItem key={row.player.id} {...row} zone={zone} />
                            ))}
                        </ul>
                    </>
                )}
            </div>
            <div className="flex flex-wrap items-center gap-2 rounded-b-card border-t border-line bg-bg-subtle py-2 pr-3 pl-5 text-meta text-ink-3 max-md:pl-4">
                <span className="mr-auto">{t.players.timeConnected}</span>
                {players.length > 0 && refused === null && (
                    <output>
                        {list.hasNextPage ? words.shown(players.length) : words.allShown(players.length)}
                    </output>
                )}
                {list.hasNextPage && refused === null && (
                    <Button
                        tone="ghost"
                        size="sm"
                        icon={ChevronDown}
                        pending={list.isFetchingNextPage}
                        onClick={() => void list.fetchNextPage()}
                    >
                        {words.loadMore}
                    </Button>
                )}
            </div>
            {dialog}
        </Card>
    );
}

/** A column the list sorts by, largest or latest first: the one in use says so. */
function SortHeader({
    active,
    numeric,
    onSort,
    children,
}: {
    active: boolean;
    numeric: boolean;
    onSort: () => void;
    children: ReactNode;
}) {
    return (
        <th
            scope="col"
            aria-sort={active ? 'descending' : undefined}
            className={cn(table.th, numeric && 'text-right')}
        >
            <button
                type="button"
                className={cn(
                    '-mx-1 inline-flex items-center gap-1 rounded-xs px-1 hover:text-ink',
                    active && 'text-ink',
                )}
                onClick={onSort}
            >
                {children}
                {active ? (
                    <ArrowDown size={12} strokeWidth={2} aria-hidden="true" />
                ) : (
                    <ChevronsUpDown size={12} strokeWidth={2} className="opacity-55" aria-hidden="true" />
                )}
            </button>
        </th>
    );
}

function Name({ player }: { player: PlayerSummary }) {
    return <ShownName name={player.name} former={player.former} label={player.label} player={player.id} />;
}

/** A player of the list, as the actions call them, and what this account can do to them. */
type Row = { player: PlayerSummary; name: string; actions: MenuItem[]; zone: string };

function PlayerRow({ player, name, actions, canAct, zone }: Row & { canAct: boolean }) {
    const { t, format } = useI18n();
    const number = cn(table.td, 'text-right whitespace-nowrap');
    return (
        <tr className={table.row}>
            <td className={cn(table.td, 'min-w-32')}>
                <Name player={player} />
            </td>
            <td className={table.td}>
                <CopyValue
                    value={player.license}
                    shown={shortLicence(player.license)}
                    label={t.players.copyLicence(player.license)}
                />
            </td>
            <td className={cn(number, 'font-semibold text-ink')}>
                {format.playTime(totalOf(player))}
                {player.importedMs > 0 && (
                    <div className={cn(table.sub, 'justify-end font-normal')}>
                        {t.players.list.imported(format.playTime(player.importedMs))}
                    </div>
                )}
            </td>
            <td className={number}>{format.playTime(player.recentMs + player.inProgressMs)}</td>
            <td className={number}>{format.number(sessionsOf(player))}</td>
            <td className={cn(table.td, table.mono)}>
                <Visit instant={player.firstSeen} zone={zone} />
            </td>
            <td className={cn(table.td, table.mono)}>
                <Visit instant={player.lastSeen} zone={zone} />
            </td>
            <td className={table.td}>
                <OnlineState online={player.online} />
            </td>
            {canAct && (
                <td className={cn(table.td, 'w-0 pl-0 text-right')}>
                    <PlayerMenu name={name} actions={actions} />
                </td>
            )}
        </tr>
    );
}

/** The day alone, as on a phone, for the list to fit beside the column of who plays now; the time in its tip. */
function Visit({ instant, zone }: { instant: string; zone: string }) {
    const visit = useVisit(zone);
    return (
        <time dateTime={instant} title={visit(instant)}>
            {zoneDate(instant, zone)}
        </time>
    );
}

function PlayerItem({ player, name, actions, zone }: Row) {
    const { t, format } = useI18n();
    const sorts = t.players.list.sorts;
    return (
        <li className="flex flex-col gap-1.5 border-b border-line px-4 py-3 last:border-b-0">
            <div className="flex items-start justify-between gap-x-3">
                <div className="flex min-w-0 flex-1 flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                    <Name player={player} />
                    <OnlineState online={player.online} />
                </div>
                <PlayerMenu name={name} actions={actions} className="-mt-1" />
            </div>
            <CopyValue
                value={player.license}
                shown={shortLicence(player.license)}
                label={t.players.copyLicence(player.license)}
            />
            <dl className="grid grid-cols-2 gap-x-4 gap-y-1 text-small">
                <Figure term={sorts.playTime}>{format.playTime(totalOf(player))}</Figure>
                <Figure term={sorts.recent}>{format.playTime(player.recentMs + player.inProgressMs)}</Figure>
                <Figure term={sorts.sessions}>{format.number(sessionsOf(player))}</Figure>
                <Figure term={sorts.lastSeen}>
                    <span className="font-mono">{zoneDate(player.lastSeen, zone)}</span>
                </Figure>
            </dl>
        </li>
    );
}

function Figure({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex min-w-0 flex-col">
            <dt className="text-meta text-ink-3">{term}</dt>
            <dd className="font-medium text-ink">{children}</dd>
        </div>
    );
}
