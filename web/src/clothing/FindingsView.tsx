import { useMutation, useQueryClient } from '@tanstack/react-query';
import { BellOff, CircleAlert, EyeOff, Info, OctagonAlert, Wrench } from 'lucide-react';
import { useState } from 'react';

import { cleanModels, clothingProjectQuery } from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Finding } from '../api/generated/clothing/Finding';
import type { Issue } from '../api/generated/clothing/Issue';
import type { Severity } from '../api/generated/clothing/Severity';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { CopyValue } from '../components/CopyValue';
import { Menu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { AssetImage } from './AssetImage';
import { countBySeverity, itemsOf, lookOf, positionsOf } from './project';

/**
 * The edit that settles a finding by itself, when one does: sorting the letters, or keeping two
 * garments that share a model. Nothing that deletes or replaces a garment is a one-click fix.
 */
export function fixOf(issue: Issue, view: ClothingProjectView): Edit | null {
    switch (issue.code) {
        case 'texture-order-mismatch':
            return { kind: 'sortTextures', itemId: issue.itemId };
        case 'duplicate-model':
            return {
                kind: 'setDuplicateExclusions',
                assets: [...new Set([...view.project.duplicateExclusions, issue.asset])],
            };
        default:
            return null;
    }
}

/** Every fix of these findings as one batch: one version, one step of Undo. */
const fixesOf = (findings: readonly Finding[], view: ClothingProjectView): Edit[] => {
    const edits = findings.flatMap((finding) => fixOf(finding.issue, view) ?? []);
    const sorts = edits.filter((edit) => edit.kind !== 'setDuplicateExclusions');
    const keep = findings.flatMap((finding) =>
        finding.issue.code === 'duplicate-model' ? [finding.issue.asset] : [],
    );
    return keep.length === 0
        ? sorts
        : [
              ...sorts,
              {
                  kind: 'setDuplicateExclusions',
                  assets: [...new Set([...view.project.duplicateExclusions, ...keep])],
              },
          ];
};

type Group = { code: Issue['code']; severity: Severity; findings: Finding[] };

const SEVERITIES = ['error', 'warning', 'message'] as const satisfies readonly Severity[];

/**
 * What the checks found, rule by rule, worst first: each with the garments it is about, which open
 * on a click, and the fix that settles it when there is one, all of a rule's at once.
 */
export function FindingsView({
    view,
    readOnly,
    onEdit,
    onOpen,
}: {
    view: ClothingProjectView;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
    onOpen: (itemId: string) => void;
}) {
    const { t, format, locale } = useI18n();
    const words = t.clothing.findingsView;
    const [only, setOnly] = useState<'all' | Severity>('all');
    const counts = countBySeverity(view);
    const positions = positionsOf(view);
    const look = lookOf(view, t, locale);
    const items = new Map(view.project.items.map((item) => [item.id, item]));
    const client = useQueryClient();
    const clean = useMutation({
        mutationFn: (ids: string[]) => cleanModels(view.project.id, ids),
        onSuccess: (done) => client.setQueryData(clothingProjectQuery(view.project.id).queryKey, done.view),
    });

    const groups: Group[] = [];
    for (const finding of view.findings) {
        if (only !== 'all' && finding.severity !== only) {
            continue;
        }
        const group = groups.find((candidate) => candidate.code === finding.issue.code);
        if (group === undefined) {
            groups.push({ code: finding.issue.code, severity: finding.severity, findings: [finding] });
        } else {
            group.findings.push(finding);
        }
    }
    groups.sort((a, b) => SEVERITIES.indexOf(a.severity) - SEVERITIES.indexOf(b.severity));
    const fixable = fixesOf(view.findings, view);

    return (
        <div className="flex flex-col gap-4">
            {counts.error > 0 && (
                <Notice tone="danger" icon={OctagonAlert}>
                    {words.errorsHold(counts.error)}
                </Notice>
            )}
            <div className="flex flex-wrap items-center justify-between gap-2">
                <Segmented
                    label={words.show}
                    choices={['all', ...SEVERITIES] as const}
                    value={only}
                    words={{ all: words.all, ...t.clothing.severityPlurals }}
                    counts={{
                        all: format.number(view.findings.length),
                        error: format.number(counts.error),
                        warning: format.number(counts.warning),
                        message: format.number(counts.message),
                    }}
                    onChange={setOnly}
                />
                {!readOnly && fixable.length > 0 && (
                    <Button size="sm" tone="ink" icon={Wrench} onClick={() => onEdit(fixable)}>
                        {words.fixAll(
                            view.findings.filter((finding) => fixOf(finding.issue, view) !== null).length,
                        )}
                    </Button>
                )}
            </div>
            {clean.isSuccess && (
                <Notice tone={clean.data.failed.length > 0 ? 'warning' : 'success'}>
                    {words.cleaned(
                        clean.data.models,
                        clean.data.textures,
                        format.bytes(clean.data.before),
                        format.bytes(clean.data.after),
                        clean.data.failed.length,
                    )}
                </Notice>
            )}
            {clean.isError && <Notice tone="danger">{errorMessage(t, clean.error)}</Notice>}
            {groups.length === 0 ? (
                <p className="card px-5 py-10 text-center text-body text-ink-2">{words.none}</p>
            ) : (
                <section className="card">
                    {groups.map((group) => {
                        const fixes = fixesOf(group.findings, view);
                        const about = t.clothing.issues[group.code];
                        const targets = [
                            ...new Set(group.findings.flatMap((finding) => itemsOf(finding.issue))),
                        ];
                        const cleanable = targets.filter((itemId) => {
                            const asset = items.get(itemId)?.asset;
                            const model = asset == null ? undefined : view.facts[asset];
                            return !(
                                model?.kind === 'model' &&
                                model.details?.some((drawable) => drawable.keyedAlike)
                            );
                        });
                        return (
                            <article
                                key={group.code}
                                className="grid grid-cols-[minmax(92px,max-content)_minmax(0,1fr)_auto] items-start gap-x-3.5 gap-y-1.5 border-t border-line px-4.5 py-3.5 first:border-t-0 max-md:grid-cols-1 max-md:px-4"
                            >
                                <SeverityChip severity={group.severity} />
                                <div className="flex min-w-0 flex-col gap-1">
                                    <h3 className="flex flex-wrap items-baseline gap-1.5 text-body font-semibold">
                                        {about.title}
                                        {group.findings.length > 1 && (
                                            <span className="text-small font-normal text-ink-3">
                                                {format.number(group.findings.length)}
                                            </span>
                                        )}
                                    </h3>
                                    <p className="text-ui text-pretty text-ink-2">{about.about}</p>
                                    {group.findings[0]?.issue.code === 'txd-store-pool' && (
                                        <TxdStoreAdvice issue={group.findings[0].issue} />
                                    )}
                                    {targets.length > 0 && (
                                        <div className="mt-1.5 flex flex-wrap gap-1.5">
                                            {targets.slice(0, 12).map((id) => {
                                                const item = items.get(id);
                                                if (item === undefined) {
                                                    return null;
                                                }
                                                const position = positions[id];
                                                return (
                                                    <button
                                                        key={id}
                                                        type="button"
                                                        onClick={() => onOpen(id)}
                                                        className="inline-flex h-7.5 items-center gap-1.5 rounded-sm border border-line bg-surface-2 pr-2.5 pl-0.75 text-meta text-ink-2 hover:bg-hover"
                                                    >
                                                        <span className="relative size-6 overflow-hidden rounded-[6px] bg-surface-3">
                                                            <AssetImage
                                                                digest={look(item).thumb}
                                                                className="absolute inset-0 size-full object-cover"
                                                            />
                                                        </span>
                                                        {words.garment(
                                                            t.clothing.slots[item.slot],
                                                            position === undefined
                                                                ? t.clothing.setAside.title.toLowerCase()
                                                                : t.clothing.position(position),
                                                        )}
                                                    </button>
                                                );
                                            })}
                                            {targets.length > 12 && (
                                                <span className="self-center text-meta text-ink-3">
                                                    {words.more(targets.length - 12)}
                                                </span>
                                            )}
                                        </div>
                                    )}
                                </div>
                                {!readOnly &&
                                    (fixes.length > 0 ||
                                        group.severity !== 'error' ||
                                        group.code === 'embedded-unused') && (
                                        <div className="flex flex-wrap items-center gap-1.5 justify-self-end max-md:justify-self-start">
                                            {fixes.length > 0 && (
                                                <Button size="sm" icon={Wrench} onClick={() => onEdit(fixes)}>
                                                    {words.fix(group.code, group.findings.length)}
                                                </Button>
                                            )}
                                            {group.code === 'embedded-unused' && cleanable.length > 0 && (
                                                <Button
                                                    size="sm"
                                                    icon={Wrench}
                                                    title={words.cleanAbout}
                                                    pending={clean.isPending}
                                                    onClick={() => clean.mutate(cleanable)}
                                                >
                                                    {words.clean(cleanable.length)}
                                                </Button>
                                            )}
                                            {group.severity !== 'error' && (
                                                <Menu
                                                    label={words.passLabel(about.title)}
                                                    buttonClassName="inline-flex h-8 items-center gap-1.5 rounded-sm px-2.5 text-ui font-medium text-ink-2 hover:bg-hover hover:text-ink"
                                                    placement="below-end"
                                                    items={[
                                                        ...(targets.length === 0
                                                            ? []
                                                            : [
                                                                  {
                                                                      label: words.waive(targets.length),
                                                                      icon: EyeOff,
                                                                      onSelect: () =>
                                                                          onEdit([
                                                                              {
                                                                                  kind: 'setWaiver',
                                                                                  code: group.code,
                                                                                  ids: targets,
                                                                                  waived: true,
                                                                              },
                                                                          ]),
                                                                  },
                                                              ]),
                                                        {
                                                            label: words.turnOff,
                                                            icon: BellOff,
                                                            onSelect: () =>
                                                                onEdit([
                                                                    {
                                                                        kind: 'setDisabledRules',
                                                                        codes: [
                                                                            ...view.project.rules.disabled,
                                                                            group.code,
                                                                        ],
                                                                    },
                                                                ]),
                                                        },
                                                    ]}
                                                >
                                                    <EyeOff size={15} aria-hidden="true" />
                                                    {words.pass}
                                                </Menu>
                                            )}
                                        </div>
                                    )}
                            </article>
                        );
                    })}
                </section>
            )}
            <p className="text-meta text-ink-3">{words.undoHint}</p>
        </div>
    );
}

/** What clothing takes of the game's texture pool, and the cfg line that makes room for it. */
function TxdStoreAdvice({ issue }: { issue: Extract<Issue, { code: 'txd-store-pool' }> }) {
    const { t } = useI18n();
    const words = t.clothing.findingsView;
    const line = `increase_pool_size "TxdStore" ${issue.suggested}`;
    return (
        <div className="mt-1 flex flex-col items-start gap-1.5 text-ui text-pretty text-ink-2">
            <p>{words.txdStore(issue.dictionaries, issue.increase)}</p>
            {issue.suggested > issue.increase && (
                <>
                    <p>{words.txdStoreLine}</p>
                    <span className="rounded-sm border border-line bg-surface-2 px-2.5 py-1.5">
                        <CopyValue value={line} shown={line} label={words.txdStoreCopy} />
                    </span>
                </>
            )}
            {issue.dictionaries > issue.suggested && (
                <p>{words.txdStoreMax(issue.dictionaries - issue.suggested)}</p>
            )}
        </div>
    );
}

function SeverityChip({ severity }: { severity: Severity }) {
    const { t } = useI18n();
    const label = t.clothing.severities[severity];
    switch (severity) {
        case 'error':
            return (
                <Chip tone="danger" icon={OctagonAlert}>
                    {label}
                </Chip>
            );
        case 'warning':
            return (
                <Chip tone="warning" icon={CircleAlert}>
                    {label}
                </Chip>
            );
        case 'message':
            return <Chip icon={Info}>{label}</Chip>;
    }
}
