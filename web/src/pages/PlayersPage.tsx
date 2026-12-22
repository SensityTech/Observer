import { useQuery } from '@tanstack/react-query';
import { useNavigate, useRouterState } from '@tanstack/react-router';
import { useEffect, useState } from 'react';

import { Permission } from '../api/generated/Permission';
import { communityQuery } from '../api/players';
import { allows, useMe } from '../auth/me';
import { Notice } from '../components/Notice';
import { SearchForm } from '../components/SearchForm';
import { useI18n } from '../i18n/I18nProvider';
import { CommunitySection } from '../players/CommunitySection';
import { OnlineCard } from '../players/OnlineCard';
import { PlayersCard, usePlayers } from '../players/PlayersCard';
import { ZoneNote } from '../players/words';
import { useSchedule } from '../schedule/context';
import { MovedSettings } from '../settings/Moved';

export function PlayersPage() {
    const { t } = useI18n();
    const me = useMe();
    const navigate = useNavigate();
    // Said once: the entry loses the mark at once, so neither a reload nor going back says it again.
    const marked = useRouterState({ select: (state) => state.location.state.forgotten === true });
    const [forgotten] = useState(marked);
    useEffect(() => {
        if (marked) {
            void navigate({
                to: '/players',
                replace: true,
                state: (previous) => ({ ...previous, forgotten: false }),
            });
        }
    }, [marked, navigate]);
    // Days are dates in the schedule's zone, which the community figures name; the schedule's own
    // until they arrive.
    const community = useQuery(communityQuery);
    const scheduled = useSchedule().zone;
    const zone = community.data?.zone ?? scheduled ?? 'UTC';
    const [search, setSearch] = useState('');
    const found = usePlayers(search);
    const words = t.players.list;
    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="page-head">
                <h1 className="page-title">
                    {t.players.title} <span className="gloss">{t.players.gloss}</span>
                </h1>
                <ZoneNote zone={zone} />
            </div>
            {forgotten && <Notice tone="success">{t.players.forgotten}</Notice>}
            <SearchForm
                words={words}
                hint={
                    allows(me, Permission.PlayerIdentifiersView)
                        ? words.searchHintIdentifiers
                        : words.searchHint
                }
                refused={found.refused}
                search={search}
                onSearch={setSearch}
            />
            {search === '' && (
                <>
                    <OnlineCard />
                    <CommunitySection />
                </>
            )}
            <PlayersCard found={found} />
            {me.isOwner && <MovedSettings category="data" setting="linkDays" page="players" />}
        </div>
    );
}
