import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Bookmark, BookmarkPlus, Users, X } from 'lucide-react';
import { useState } from 'react';

import type { LogSearch } from '../api/generated/LogSearch';
import type { LogView } from '../api/generated/LogView';
import { deleteLogSearch, logSearchesQuery, saveLogSearch } from '../api/logs';
import { useMe } from '../auth/me';
import { Button } from '../components/Button';
import { CheckRow } from '../components/CheckRow';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useOnNode } from '../servers/current';
import type { LogsSearch } from './search';

const MAX_NAME = 64;

/** The page's address as a saved search keeps it. */
const viewOf = (search: LogsSearch): LogView => ({ ...search });

/** A saved search as the page's address, without what the page does not read. */
const searchOf = (view: LogView): LogsSearch => ({
    channel: view.channel,
    player: view.player,
    search: view.search,
    level: view.level === 'warning' || view.level === 'error' ? view.level : undefined,
    period: view.period,
    since: view.since,
    until: view.until,
});

const same = (a: LogsSearch, b: LogsSearch) =>
    JSON.stringify(Object.entries(a).filter(([, value]) => value !== undefined)) ===
    JSON.stringify(Object.entries(b).filter(([, value]) => value !== undefined));

/**
 * The searches the account keeps and those the others share, and keeping the one shown. A node
 * keeps its own accounts' alone: through the hub, the shared ones.
 */
export function SavedSearches({
    current,
    narrowed,
    onApply,
}: {
    current: LogsSearch;
    /** The page shows less than every line: there is something to keep. */
    narrowed: boolean;
    onApply: (search: LogsSearch) => void;
}) {
    const { t } = useI18n();
    const words = t.logs.saved;
    const me = useMe();
    const client = useQueryClient();
    const searches = useQuery(logSearchesQuery);
    const [saving, setSaving] = useState(false);
    const remove = useMutation({
        mutationFn: (search: LogSearch) => deleteLogSearch(search.id),
        onSuccess: () => void client.invalidateQueries({ queryKey: logSearchesQuery.queryKey }),
    });
    const onNode = useOnNode();
    const kept = searches.data?.searches ?? [];
    const savable = narrowed && !onNode && !kept.some((search) => same(searchOf(search.view), current));
    if (kept.length === 0 && !savable) {
        return null;
    }
    return (
        <div className="flex flex-wrap items-center gap-1.5">
            <span className="mr-1 inline-flex items-center gap-1.5 text-meta font-medium text-ink-3">
                <Bookmark size={13} strokeWidth={1.75} aria-hidden="true" />
                {words.title}
            </span>
            {kept.map((search) => {
                const on = same(searchOf(search.view), current);
                const deletable = search.mine || (me.isOwner && search.shared);
                return (
                    <span
                        key={search.id}
                        className={cn(
                            'inline-flex h-7 max-w-full items-center rounded-pill border border-line bg-surface-2 text-small font-medium text-ink max-md:h-9',
                            on && 'border-transparent bg-accent-soft text-accent-ink',
                        )}
                    >
                        <button
                            type="button"
                            aria-pressed={on}
                            title={search.mine ? undefined : words.sharedBy(search.by)}
                            className={cn(
                                'inline-flex h-full min-w-0 items-center gap-1.25 rounded-pill pl-2.5',
                                deletable ? 'pr-1' : 'pr-2.5',
                            )}
                            onClick={() => onApply(searchOf(search.view))}
                        >
                            {search.shared && <Users size={12} strokeWidth={2} aria-hidden="true" />}
                            <span className="truncate">{search.name}</span>
                            {search.shared && <span className="sr-only">{words.shared}</span>}
                        </button>
                        {deletable && (
                            <button
                                type="button"
                                className="mr-1 inline-flex size-5 flex-none items-center justify-center rounded-full text-ink-3 hover:bg-hover hover:text-ink max-md:size-8"
                                aria-label={words.remove(search.name)}
                                disabled={remove.isPending}
                                onClick={() => remove.mutate(search)}
                            >
                                <X size={12} strokeWidth={2} aria-hidden="true" />
                            </button>
                        )}
                    </span>
                );
            })}
            {savable && (
                <Button
                    tone="ghost"
                    size="sm"
                    icon={BookmarkPlus}
                    className="h-7 max-md:h-9"
                    onClick={() => setSaving(true)}
                >
                    {words.save}
                </Button>
            )}
            {remove.isError && (
                <Notice tone="danger" className="w-full">
                    {errorMessage(t, remove.error)}
                </Notice>
            )}
            {saving && <SaveDialog current={current} onClose={() => setSaving(false)} />}
        </div>
    );
}

function SaveDialog({ current, onClose }: { current: LogsSearch; onClose: () => void }) {
    const { t } = useI18n();
    const words = t.logs.saved;
    const client = useQueryClient();
    const [name, setName] = useState('');
    const [shared, setShared] = useState(false);
    const [tried, setTried] = useState(false);
    const named = name.trim();
    const wrong = named === '' || [...named].length > MAX_NAME;
    const save = useMutation({
        mutationFn: () => saveLogSearch({ name: named, view: viewOf(current), shared }),
        onSuccess: () => {
            void client.invalidateQueries({ queryKey: logSearchesQuery.queryKey });
            onClose();
        },
    });
    return (
        <Dialog
            title={words.saveTitle}
            onClose={onClose}
            closeOnBackdrop={name === ''}
            onSubmit={() => {
                setTried(true);
                if (!wrong) {
                    save.mutate();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink" pending={save.isPending}>
                        {words.saveSubmit}
                    </Button>
                </>
            }
        >
            <TextField
                label={words.name}
                value={name}
                maxLength={MAX_NAME}
                error={tried && wrong ? words.nameMissing : undefined}
                onChange={(event) => setName(event.target.value)}
            />
            <CheckRow
                label={words.share}
                description={words.shareAbout}
                checked={shared}
                onChange={setShared}
            />
            {save.isError && <Notice tone="danger">{errorMessage(t, save.error)}</Notice>}
        </Dialog>
    );
}
