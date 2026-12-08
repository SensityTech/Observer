import { useState } from 'react';

import type { DiskResources } from '../api/generated/DiskResources';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { Find } from '../debug/parts';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { countDisk, DISK_FILTERS, groupDisk, isProblem, type DiskFilter, type DiskRow } from './disk';
import { FolderCard } from './Folder';
import '../i18n/en/resources';

function DiskRowLine({ row }: { row: DiskRow }) {
    const { t } = useI18n();
    const words = t.resources.disk;
    const problem = isProblem(row);
    return (
        <li className="border-b border-line px-5 last:border-b-0 hover:bg-surface-2 max-md:flex max-md:flex-col max-md:gap-1 max-md:px-4 max-md:py-2.5 md:grid md:min-h-11 md:grid-cols-[minmax(0,1fr)_5rem_minmax(0,18rem)] md:items-center md:gap-x-4 md:py-1.5">
            <span className="truncate font-mono text-small text-ink [font-variant-ligatures:none]">
                {row.name}
            </span>
            <span className="truncate font-mono text-meta text-ink-3 max-md:hidden">{row.version ?? ''}</span>
            <div className="flex min-w-0 flex-col max-md:flex-row max-md:flex-wrap max-md:items-center max-md:gap-x-2">
                <span className="flex items-center gap-2 text-ui font-medium text-ink-2">
                    <span className="led led-off" aria-hidden="true" />
                    {words.notRunning}
                </span>
                <span
                    className={cn(
                        'pl-4 text-meta text-pretty max-md:pl-0',
                        problem ? 'text-warning' : 'text-ink-3',
                    )}
                >
                    {words.starts[row.start]}
                </span>
                {row.version !== null && (
                    <span className="truncate font-mono text-meta text-ink-3 md:hidden">v{row.version}</span>
                )}
            </div>
        </li>
    );
}

/**
 * While FXServer is stopped: its server folder as it would read it at its next start, by folder,
 * each resource marked not running, with what the cfg makes of it.
 */
export function DiskList({
    disk,
    folded,
    onFold,
}: {
    disk: DiskResources;
    folded: ReadonlySet<string>;
    onFold: (key: string, folded: boolean) => void;
}) {
    const { t, format } = useI18n();
    const words = t.resources.disk;
    const [filter, setFilter] = useState<DiskFilter>('all');
    const [find, setFind] = useState('');
    const counts = countDisk(disk.resources);
    const groups = groupDisk(disk.resources, filter, find);

    return (
        <>
            <Notice live={false}>
                {words.lead} {words.build}
            </Notice>
            {disk.cfg !== 'read' && <Notice tone="warning">{words.cfg[disk.cfg]}</Notice>}
            {disk.missing.length > 0 && <Notice tone="warning">{words.missing(disk.missing)}</Notice>}
            {disk.truncated && <Notice tone="warning">{words.truncated(disk.resources.length)}</Notice>}
            <div className="flex flex-wrap items-center gap-2.5">
                <Segmented
                    label={t.resources.filtersLabel}
                    choices={DISK_FILTERS}
                    value={filter}
                    words={words.filters}
                    counts={{
                        all: format.number(counts.all),
                        starts: format.number(counts.starts),
                        notStarted: format.number(counts.notStarted),
                        problems: format.number(counts.problems),
                    }}
                    onChange={setFilter}
                />
                <Find label={t.resources.find} value={find} onChange={setFind} />
            </div>
            {groups.length === 0 ? (
                <p className="card px-6 py-8 text-center text-ui text-ink-3">
                    {disk.resources.length === 0 ? words.none : t.resources.noMatch}
                </p>
            ) : (
                <div className="flex flex-col gap-3">
                    {groups.map((group) => (
                        <FolderCard
                            key={group.key}
                            group={group}
                            count={words.folder(group.started, group.total)}
                            folded={folded.has(group.key)}
                            onFold={(on) => onFold(group.key, on)}
                        >
                            {group.rows.map((row) => (
                                <DiskRowLine key={`${row.folder}/${row.name}`} row={row} />
                            ))}
                        </FolderCard>
                    ))}
                </div>
            )}
        </>
    );
}
