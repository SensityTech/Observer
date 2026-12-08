import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Layers } from 'lucide-react';
import { useState } from 'react';

import { changeModels, clothingProjectQuery, previewLevels } from '../api/clothing';
import type { ModelChangeKind } from '../api/generated/clothing/ModelChangeKind';
import type { ModelNotCleaned } from '../api/generated/clothing/ModelNotCleaned';
import type { ModelsCleaned } from '../api/generated/clothing/ModelsCleaned';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { Unchanged } from './Unchanged';

const LEVELS = [1, 2, 3] as const;
const KEPT = [75, 50, 33, 25, 15, 10, 5] as const;
/** What Vestium keeps of the high level at each level when it makes them all. */
const VESTIUM: Record<(typeof LEVELS)[number], number> = { 1: 50, 2: 25, 3: 10 };
const ROWS = 40;

/**
 * Vestium's levels of detail for some garments: the missing levels made, or one level made again at a
 * share of the high level's triangles. What each level would come to is read first, nothing changed;
 * applying makes one version, which Undo takes back whole.
 */
export function LevelsDialog({
    project,
    itemIds,
    onClose,
}: {
    project: string;
    itemIds: readonly string[];
    onClose: () => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.levels;
    const client = useQueryClient();
    const [mode, setMode] = useState<'missing' | 'again'>('missing');
    const [level, setLevel] = useState<(typeof LEVELS)[number]>(1);
    const [kept, setKept] = useState<number>(VESTIUM[1]);
    const [done, setDone] = useState<ModelsCleaned | null>(null);
    const change: ModelChangeKind =
        mode === 'missing' ? { kind: 'generateLods' } : { kind: 'decimateLod', level, ratio: kept / 100 };
    const body = { itemIds: [...itemIds], change };
    const preview = useQuery({
        queryKey: [...clothingProjectQuery(project).queryKey, 'levels', body],
        queryFn: () => previewLevels(project, body),
        enabled: done === null,
        staleTime: Infinity,
    });
    const run = useMutation({
        mutationFn: () => changeModels(project, body),
        onSuccess: (result) => {
            client.setQueryData(clothingProjectQuery(project).queryKey, result.view);
            setDone(result);
        },
    });
    const items = client.getQueryData(clothingProjectQuery(project).queryKey)?.project.items;
    const labelOf = (id: string) => items?.find((item) => item.id === id)?.label ?? id;
    const rows = preview.data?.levels ?? [];
    const made = rows.filter((row) => row.skipped === null).length;
    const levelName = (index: number) => t.clothing.panel.lodNames[index] ?? String(index);

    return (
        <Dialog
            title={words.title(itemIds.length)}
            onClose={onClose}
            footer={
                done === null ? (
                    <>
                        <Button tone="ghost" onClick={onClose}>
                            {t.common.cancel}
                        </Button>
                        <Button
                            tone="ink"
                            icon={Layers}
                            disabled={made === 0 || preview.isFetching}
                            pending={run.isPending}
                            onClick={() => run.mutate()}
                        >
                            {words.apply(made)}
                        </Button>
                    </>
                ) : (
                    <Button onClick={onClose}>{t.common.close}</Button>
                )
            }
        >
            {done === null ? (
                <div className="flex flex-col gap-4">
                    <p className="text-ui text-pretty text-ink-2">{words.about}</p>
                    <div className="flex flex-col gap-1.5">
                        <span className="text-ui font-medium">{words.mode}</span>
                        <Segmented
                            label={words.mode}
                            choices={['missing', 'again'] as const}
                            value={mode}
                            words={words.modes}
                            onChange={setMode}
                        />
                    </div>
                    {mode === 'missing' ? (
                        <p className="text-small text-pretty text-ink-3">{words.missingAbout}</p>
                    ) : (
                        <div className="flex flex-wrap gap-3">
                            <label className="flex flex-col gap-1.5">
                                <span className="text-small font-medium">{words.level}</span>
                                <select
                                    className={cn(inputClass, 'w-40')}
                                    value={level}
                                    onChange={(event) => {
                                        const next = Number(
                                            event.currentTarget.value,
                                        ) as (typeof LEVELS)[number];
                                        setLevel(next);
                                        setKept(VESTIUM[next]);
                                    }}
                                >
                                    {LEVELS.map((one) => (
                                        <option key={one} value={one}>
                                            {levelName(one)}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label className="flex flex-col gap-1.5">
                                <span className="text-small font-medium">{words.keep}</span>
                                <select
                                    className={cn(inputClass, 'w-32')}
                                    value={kept}
                                    onChange={(event) => setKept(Number(event.currentTarget.value))}
                                >
                                    {KEPT.map((one) => (
                                        <option key={one} value={one}>
                                            {words.keepValue(one)}
                                        </option>
                                    ))}
                                </select>
                            </label>
                        </div>
                    )}
                    {preview.isPending ? (
                        <p className="text-meta text-ink-3" aria-busy="true">
                            {words.reading}
                        </p>
                    ) : preview.isError ? (
                        <Notice tone="danger">{errorMessage(t, preview.error)}</Notice>
                    ) : rows.length === 0 && (preview.data?.failed.length ?? 0) === 0 ? (
                        <p className="text-ui text-ink-2">{words.nothing}</p>
                    ) : (
                        <div className={cn('overflow-x-auto', preview.isFetching && 'opacity-60')}>
                            <table className="w-full text-left text-small">
                                <thead className="text-meta text-ink-3">
                                    <tr className="border-b border-line">
                                        <th scope="col" className="py-1.5 pr-3 font-medium">
                                            {words.garment}
                                        </th>
                                        <th scope="col" className="py-1.5 pr-3 font-medium">
                                            {words.level}
                                        </th>
                                        <th scope="col" className="py-1.5 pr-3 font-medium">
                                            {words.triangles}
                                        </th>
                                        <th scope="col" className="py-1.5 font-medium">
                                            {words.error}
                                        </th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {rows.slice(0, ROWS).map((row) => (
                                        <tr
                                            key={`${row.itemId}-${row.drawable}-${row.level}`}
                                            className="border-b border-line last:border-b-0"
                                        >
                                            <td className="py-1.5 pr-3">
                                                <span className="text-ink">{labelOf(row.itemId)}</span>
                                                {row.drawable > 0 && (
                                                    <span className="ml-1.5 text-ink-3">
                                                        {words.drawable(row.drawable)}
                                                    </span>
                                                )}
                                            </td>
                                            <td className="py-1.5 pr-3 text-ink-2">{levelName(row.level)}</td>
                                            {row.skipped === null ? (
                                                <>
                                                    <td className="py-1.5 pr-3 font-mono text-ink-2">
                                                        {words.from(row.highTriangles, row.triangles)}
                                                    </td>
                                                    {row.copiedFrom === null ? (
                                                        <td className="py-1.5 font-mono text-ink-2">
                                                            {words.metres(row.error)}
                                                        </td>
                                                    ) : (
                                                        <td className="py-1.5 text-ink-2">
                                                            {words.copied(
                                                                levelName(row.copiedFrom).toLowerCase(),
                                                            )}
                                                        </td>
                                                    )}
                                                </>
                                            ) : (
                                                <td colSpan={2} className="py-1.5 text-ink-3">
                                                    {words.skipped}: {row.skipped}
                                                </td>
                                            )}
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                            {rows.length > ROWS && (
                                <p className="pt-1.5 text-meta text-ink-3">
                                    {words.more(rows.length - ROWS)}
                                </p>
                            )}
                        </div>
                    )}
                    {(preview.data?.failed.length ?? 0) > 0 && (
                        <Failed failed={preview.data?.failed ?? []} labelOf={labelOf} />
                    )}
                    {run.isError && <Notice tone="danger">{errorMessage(t, run.error)}</Notice>}
                </div>
            ) : (
                <div className="flex flex-col gap-3">
                    <p className="text-body text-ink">{words.done(done.levels, done.models)}</p>
                    <p className="text-meta text-ink-3">
                        {words.sizes(format.bytes(done.before), format.bytes(done.after))}
                    </p>
                    {done.failed.length > 0 && <Failed failed={done.failed} labelOf={labelOf} />}
                </div>
            )}
        </Dialog>
    );
}

function Failed({
    failed,
    labelOf,
}: {
    failed: readonly ModelNotCleaned[];
    labelOf: (id: string) => string;
}) {
    const { t } = useI18n();
    return (
        <Notice tone="warning">
            <span className="flex flex-col gap-1">
                {t.clothing.levels.failed(failed.length)}
                <ul className="list-disc pl-5">
                    {failed.slice(0, 8).map((one) => (
                        <li key={`${one.itemId}-${one.asset}`}>
                            {labelOf(one.itemId)}: <Unchanged cause={one.cause} reason={one.reason} />
                        </li>
                    ))}
                </ul>
            </span>
        </Notice>
    );
}
