import { useQuery } from '@tanstack/react-query';
import { Layers, Merge, Shuffle } from 'lucide-react';
import { useState } from 'react';

import { planPacks } from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { CompactionOptions } from '../api/generated/clothing/CompactionOptions';
import type { Edit } from '../api/generated/clothing/Edit';
import type { PacksPlanRequest } from '../api/generated/clothing/PacksPlanRequest';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';

const OPTIONS = [
    'removeDummies',
    'removeTrailingDummies',
    'placeSetAside',
    'consolidatePacks',
    'includeReplacePacks',
] as const satisfies readonly (keyof CompactionOptions)[];

const DEFAULTS: CompactionOptions = {
    removeDummies: true,
    removeTrailingDummies: true,
    placeSetAside: true,
    consolidatePacks: false,
    includeReplacePacks: false,
};

/** What the server says a change of the packs would do, asked again whenever the change does. */
const usePlan = (id: string, request: PacksPlanRequest) =>
    useQuery({
        queryKey: ['clothing', 'project', id, 'plan', request],
        queryFn: () => planPacks(id, request),
        staleTime: 0,
    });

/**
 * Vestium's « Réorganiser et compacter les packs » and the props past 255 sent to packs with room:
 * each previewed by the server before it is made, as one edit Undo takes back.
 */
export function PackTools({ view, onEdit }: { view: ClothingProjectView; onEdit: (edits: Edit[]) => void }) {
    const { t } = useI18n();
    const words = t.clothing.packTools;
    const [open, setOpen] = useState<'compact' | 'rebalance' | 'merge' | null>(null);
    const frozen = view.project.options.frozen;
    const addons = view.project.packs.filter((pack) => pack.mode === 'addon');
    return (
        <div className="flex flex-col gap-2 border-t border-line pt-3.5">
            <div className="flex flex-wrap gap-2">
                <Button size="sm" icon={Layers} disabled={frozen} onClick={() => setOpen('compact')}>
                    {words.compact}
                </Button>
                <Button size="sm" icon={Shuffle} disabled={frozen} onClick={() => setOpen('rebalance')}>
                    {words.rebalance}
                </Button>
                {addons.length > 1 && (
                    <Button size="sm" icon={Merge} disabled={frozen} onClick={() => setOpen('merge')}>
                        {words.merge}
                    </Button>
                )}
            </div>
            <p className="text-meta text-ink-3">{frozen ? words.frozen : words.about}</p>
            {open === 'compact' && (
                <Compact
                    view={view}
                    onClose={() => setOpen(null)}
                    onApply={(options) => onEdit([{ kind: 'compactPacks', options }])}
                />
            )}
            {open === 'merge' && (
                <MergePacks
                    view={view}
                    onClose={() => setOpen(null)}
                    onApply={() => onEdit([{ kind: 'mergeAddonPacks' }])}
                />
            )}
            {open === 'rebalance' && (
                <Rebalance
                    view={view}
                    onClose={() => setOpen(null)}
                    onApply={() => onEdit([{ kind: 'rebalanceProps' }])}
                />
            )}
        </div>
    );
}

function Compact({
    view,
    onClose,
    onApply,
}: {
    view: ClothingProjectView;
    onClose: () => void;
    onApply: (options: CompactionOptions) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.packTools;
    const [options, setOptions] = useState<CompactionOptions>(DEFAULTS);
    const plan = usePlan(view.project.id, { kind: 'compact', options });
    const summary = plan.data?.kind === 'compact' ? plan.data.summary : null;
    const packName = (id: string) => view.project.packs.find((pack) => pack.id === id)?.name ?? id;
    const idle =
        summary !== null &&
        summary.removedDummies === 0 &&
        summary.movedGarments === 0 &&
        summary.placedSetAside === 0 &&
        summary.reclaimedEntries === 0;
    return (
        <Dialog
            title={words.compactTitle}
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button
                        tone="ink"
                        icon={Layers}
                        disabled={summary === null || idle}
                        onClick={() => {
                            onApply(options);
                            onClose();
                        }}
                    >
                        {words.compactConfirm}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-4">
                <Notice tone="warning">{words.compactWarning}</Notice>
                <ul className="flex flex-col gap-2.5">
                    {OPTIONS.map((key) => (
                        <li key={key} className="flex items-start gap-2.5">
                            <Checkbox
                                id={`clothing-compact-${key}`}
                                checked={options[key]}
                                onChange={(event) =>
                                    setOptions({ ...options, [key]: event.currentTarget.checked })
                                }
                            />
                            <label htmlFor={`clothing-compact-${key}`} className="flex flex-col gap-0.5">
                                <span className="text-ui font-medium">{words.options[key].title}</span>
                                <span className="text-small text-ink-3">{words.options[key].about}</span>
                            </label>
                        </li>
                    ))}
                </ul>
                <section
                    aria-label={words.preview}
                    aria-busy={plan.isFetching}
                    className="flex flex-col gap-1.5 rounded-box border border-line bg-surface-2 p-3.5"
                >
                    <h3 className="text-ui font-semibold">{words.preview}</h3>
                    {plan.isError ? (
                        <Notice tone="danger">{errorMessage(t, plan.error)}</Notice>
                    ) : summary === null ? (
                        <p className="text-small text-ink-3">{t.common.loading}</p>
                    ) : idle ? (
                        <p className="text-small text-ink-2">{words.nothing}</p>
                    ) : (
                        <ul className="flex list-disc flex-col gap-1 pl-5 text-small text-ink-2">
                            {summary.removedDummies > 0 && (
                                <li>{words.removedDummies(summary.removedDummies)}</li>
                            )}
                            {summary.movedGarments > 0 && (
                                <li>{words.movedGarments(summary.movedGarments)}</li>
                            )}
                            {summary.placedSetAside > 0 && (
                                <li>{words.placedSetAside(summary.placedSetAside)}</li>
                            )}
                            {summary.stillSetAside > 0 && (
                                <li>{words.stillSetAside(summary.stillSetAside)}</li>
                            )}
                            {summary.shifted > 0 && (
                                <li className="text-warning">{words.shifted(summary.shifted)}</li>
                            )}
                            {summary.reclaimedEntries > 0 && (
                                <li>{words.reclaimed(summary.reclaimedEntries)}</li>
                            )}
                            {summary.paddedBackEntries > 0 && (
                                <li>{words.paddedBack(summary.paddedBackEntries)}</li>
                            )}
                            {summary.emptiedPacks.length > 0 && (
                                <li>{words.emptied(summary.emptiedPacks.map(packName))}</li>
                            )}
                            {summary.skippedLockedPacks.length > 0 && (
                                <li>{words.skippedLocked(summary.skippedLockedPacks.map(packName))}</li>
                            )}
                            {summary.consolidationSkipped && (
                                <li className="text-warning">{words.consolidationSkipped}</li>
                            )}
                        </ul>
                    )}
                </section>
            </div>
        </Dialog>
    );
}

function Rebalance({
    view,
    onClose,
    onApply,
}: {
    view: ClothingProjectView;
    onClose: () => void;
    onApply: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.packTools;
    const plan = usePlan(view.project.id, { kind: 'rebalanceProps' });
    const summary = plan.data?.kind === 'rebalanceProps' ? plan.data.summary : null;
    const packName = (id: string) => view.project.packs.find((pack) => pack.id === id)?.name ?? id;
    return (
        <Dialog
            title={words.rebalanceTitle}
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button
                        tone="ink"
                        icon={Shuffle}
                        disabled={summary === null || summary.moved === 0}
                        onClick={() => {
                            onApply();
                            onClose();
                        }}
                    >
                        {summary === null ? words.rebalance : words.rebalanceConfirm(summary.moved)}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-3">
                <p className="text-ui text-pretty text-ink-2">{words.rebalanceAbout}</p>
                <section
                    aria-label={words.preview}
                    aria-busy={plan.isFetching}
                    className="flex flex-col gap-1.5 rounded-box border border-line bg-surface-2 p-3.5"
                >
                    <h3 className="text-ui font-semibold">{words.preview}</h3>
                    {plan.isError ? (
                        <Notice tone="danger">{errorMessage(t, plan.error)}</Notice>
                    ) : summary === null ? (
                        <p className="text-small text-ink-3">{t.common.loading}</p>
                    ) : summary.moved === 0 && summary.left.length === 0 ? (
                        <p className="text-small text-ink-2">{words.noProps}</p>
                    ) : (
                        <ul className="flex list-disc flex-col gap-1 pl-5 text-small text-ink-2">
                            {summary.moved > 0 && <li>{words.moved(summary.moved)}</li>}
                            {summary.left.map((left) => (
                                <li key={`${left.packId}-${left.gender}`} className="text-warning">
                                    {words.left(
                                        packName(left.packId),
                                        t.clothing.genders[left.gender],
                                        left.count,
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            </div>
        </Dialog>
    );
}

/** Every addon pack's garments into the first, previewed: their numbers change, and the reserved places of the others go. */
function MergePacks({
    view,
    onClose,
    onApply,
}: {
    view: ClothingProjectView;
    onClose: () => void;
    onApply: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.packTools;
    const [kept, ...merged] = view.project.packs.filter((pack) => pack.mode === 'addon');
    const moving = merged.map((pack) => {
        const items = view.project.items.filter((item) => item.packId === pack.id);
        return {
            pack,
            garments: items.filter((item) => item.kind !== 'dummy').length,
            reserved: items.filter((item) => item.kind === 'dummy').length,
        };
    });
    const garments = moving.reduce((sum, one) => sum + one.garments, 0);
    return (
        <Dialog
            title={words.mergeTitle(kept?.name ?? '')}
            onClose={onClose}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button
                        tone="ink"
                        icon={Merge}
                        disabled={garments === 0}
                        onClick={() => {
                            onApply();
                            onClose();
                        }}
                    >
                        {words.mergeConfirm(garments)}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-4">
                <Notice tone="warning">{words.mergeWarning}</Notice>
                <section
                    aria-label={words.preview}
                    className="flex flex-col gap-1.5 rounded-box border border-line bg-surface-2 p-3.5"
                >
                    <h3 className="text-ui font-semibold">{words.preview}</h3>
                    <ul className="flex list-disc flex-col gap-1 pl-5 text-small text-ink-2">
                        {moving.map((one) => (
                            <li key={one.pack.id}>
                                {words.mergeLine(one.pack.name, kept?.name ?? '', one.garments, one.reserved)}
                            </li>
                        ))}
                    </ul>
                </section>
            </div>
        </Dialog>
    );
}
