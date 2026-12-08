import { Link } from '@tanstack/react-router';

import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { StatisticsSearch, Tab } from './search';
import '../i18n/en/statistics';

const VIEW = 'px-3.5 py-2.5 text-ui transition-colors max-md:inline-flex max-md:h-11 max-md:items-center';
const CURRENT = 'font-medium text-ink shadow-[inset_0_-2px_0_var(--ink)]';
const OTHER = 'text-ink-3 hover:text-ink';
/** A view is the current page only for its own address: the timeline is not current on the insights. */
const EXACT = { exact: true, includeSearch: true } as const;
/** The stability view stays current whatever its filters. */
const PATH_ONLY = { exact: true, includeSearch: false } as const;

export type View = Tab | 'stability';

const NO_SEARCH: StatisticsSearch = {};

/**
 * The page's title and its views, each shown to who may open it. The stability view has its own
 * address, whose range and filters are the drops'; the players' view is the Players page.
 */
export function StatisticsHead({ view, search = NO_SEARCH }: { view: View; search?: StatisticsSearch }) {
    const { t } = useI18n();
    const me = useMe();
    const words = t.statistics.tabs;
    // Changing views on one address replaces it; reaching or leaving the stability view, an address
    // of its own with its filters, is a step Back returns to.
    const tab = (to: Tab, label: string) => (
        <Link
            to="/statistics"
            search={{ ...search, tab: to === 'timeline' ? undefined : to }}
            replace={view !== 'stability'}
            activeOptions={EXACT}
            className={cn(VIEW, view === to ? CURRENT : OTHER)}
        >
            {label}
        </Link>
    );
    return (
        <>
            <div className="page-head">
                <h1 className="page-title">{t.statistics.title}</h1>
            </div>
            <nav aria-label={words.label} className="flex flex-wrap gap-0.5 border-b border-line">
                {allows(me, Permission.DashboardView) && (
                    <>
                        {tab('timeline', words.timeline)}
                        {tab('measures', words.measures)}
                        {tab('insights', words.insights)}
                    </>
                )}
                {allows(me, Permission.DropsView) && (
                    <Link
                        to="/statistics/stability"
                        activeOptions={PATH_ONLY}
                        className={cn(VIEW, view === 'stability' ? CURRENT : OTHER)}
                    >
                        {words.stability}
                    </Link>
                )}
                {allows(me, Permission.PlayersView) && (
                    <Link to="/players" className={cn(VIEW, OTHER)}>
                        {words.players}
                    </Link>
                )}
            </nav>
        </>
    );
}
