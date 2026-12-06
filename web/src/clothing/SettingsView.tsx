import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { Lock, LockOpen, Package, Plus, Save, Trash2 } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { deleteClothingProject } from '../api/clothing';
import type { ClothingCatalog } from '../api/generated/clothing/ClothingCatalog';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { ClothingTarget } from '../api/generated/clothing/ClothingTarget';
import type { Edit } from '../api/generated/clothing/Edit';
import type { PackMode } from '../api/generated/clothing/PackMode';
import type { ProjectOptions } from '../api/generated/clothing/ProjectOptions';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { inputClass, TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { PackTools } from './PackTools';
import { RulesSection } from './RulesSection';

const SWITCHES = [
    'replaceDeletedWithDummy',
    'replaceDummiesOnAdd',
    'extendedSlots',
    'skipCreatureMeta',
    'skipAlternateVariations',
] as const satisfies readonly (keyof ProjectOptions)[];

/**
 * A resource's own settings: its name and folder, freezing its numbers, how the build treats
 * places, the game build its budget is counted for, its packs, and deleting it. Each save is one
 * version, which Undo takes back.
 */
export function SettingsView({
    view,
    catalog,
    manage,
    onEdit,
}: {
    view: ClothingProjectView;
    catalog: ClothingCatalog | undefined;
    manage: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.settings;
    const { project } = view;
    const options = project.options;
    const [freezing, setFreezing] = useState(false);
    const setOptions = (change: Partial<ProjectOptions>) =>
        onEdit([{ kind: 'setOptions', options: { ...options, ...change } }]);

    return (
        <div className="flex flex-col gap-4">
            <Details view={view} manage={manage} onEdit={onEdit} />

            <Section
                title={words.freezeTitle}
                aside={options.frozen ? <Chip icon={Lock}>{words.frozen}</Chip> : null}
            >
                <p className="text-ui text-pretty text-ink-2">
                    {options.frozen ? words.frozenAbout : words.freezeAbout}
                </p>
                {manage && (
                    <div>
                        {options.frozen ? (
                            <Button icon={LockOpen} onClick={() => setOptions({ frozen: false })}>
                                {words.unfreeze}
                            </Button>
                        ) : (
                            <Button tone="ink" icon={Lock} onClick={() => setFreezing(true)}>
                                {words.freeze}
                            </Button>
                        )}
                    </div>
                )}
            </Section>

            <Section title={words.buildTitle}>
                <ul className="flex flex-col gap-2.5">
                    {SWITCHES.map((key) => (
                        <li key={key} className="flex items-start gap-2.5">
                            <Checkbox
                                id={`clothing-option-${key}`}
                                checked={options[key]}
                                disabled={!manage}
                                onChange={(event) => setOptions({ [key]: event.currentTarget.checked })}
                            />
                            <label htmlFor={`clothing-option-${key}`} className="flex flex-col gap-0.5">
                                <span className="text-ui font-medium">{words.switches[key].title}</span>
                                <span className="text-small text-ink-3">{words.switches[key].about}</span>
                            </label>
                        </li>
                    ))}
                </ul>
                <label className="flex max-w-sm flex-col gap-1.5">
                    <span className="text-ui font-medium">{words.gamebuild}</span>
                    <select
                        className={inputClass}
                        disabled={!manage}
                        value={options.gamebuild ?? ''}
                        onChange={(event) =>
                            setOptions({
                                gamebuild:
                                    event.currentTarget.value === ''
                                        ? null
                                        : Number(event.currentTarget.value),
                            })
                        }
                    >
                        <option value="">{words.gamebuildNone}</option>
                        {(catalog?.gamebuilds ?? []).map((build) => (
                            <option key={build.build} value={build.build}>
                                {words.gamebuildOption(build.build, build.freeYmt, build.approximate)}
                            </option>
                        ))}
                    </select>
                    <span className="text-meta text-ink-3">{words.gamebuildAbout}</span>
                </label>
            </Section>

            <Packs view={view} catalog={catalog} manage={manage} onEdit={onEdit} />

            <RulesSection view={view} manage={manage} onEdit={onEdit} />

            {manage && <Remove view={view} />}

            {freezing && (
                <Dialog
                    title={words.freezeConfirmTitle(project.resource)}
                    onClose={() => setFreezing(false)}
                    footer={
                        <>
                            <Button tone="ghost" onClick={() => setFreezing(false)}>
                                {t.common.cancel}
                            </Button>
                            <Button
                                tone="ink"
                                icon={Lock}
                                onClick={() => {
                                    setOptions({ frozen: true });
                                    setFreezing(false);
                                }}
                            >
                                {words.freeze}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-ink-2">{words.freezeConfirmLead}</p>
                    <ul className="flex flex-col gap-2.5">
                        {words.freezePoints.map((point) => (
                            <li key={point.title} className="text-ui text-ink-2">
                                <strong className="text-ink">{point.title}</strong> {point.text}
                            </li>
                        ))}
                    </ul>
                </Dialog>
            )}
        </div>
    );
}

function Section({ title, aside, children }: { title: string; aside?: ReactNode; children: ReactNode }) {
    return (
        <section className="card flex flex-col gap-3.5 p-4.5 max-md:p-4">
            <h2 className="flex flex-wrap items-center gap-2.5 card-title">
                {title}
                {aside}
            </h2>
            {children}
        </section>
    );
}

function Details({
    view,
    manage,
    onEdit,
}: {
    view: ClothingProjectView;
    manage: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.settings;
    const { project } = view;
    const [resource, setResource] = useState(project.resource);
    const [category, setCategory] = useState(project.category);
    const [target, setTarget] = useState<ClothingTarget>(project.target);
    const [description, setDescription] = useState(project.description);
    const changed =
        resource !== project.resource ||
        category !== project.category ||
        target !== project.target ||
        description !== project.description;
    return (
        <Section title={words.detailsTitle}>
            <div className="grid grid-cols-2 gap-3 max-md:grid-cols-1">
                <TextField
                    label={t.clothing.list.resourceName}
                    hint={t.clothing.list.resourceHint}
                    value={resource}
                    readOnly={!manage}
                    onChange={(event) => setResource(event.currentTarget.value)}
                />
                <TextField
                    label={t.clothing.list.category}
                    hint={t.clothing.list.categoryHint}
                    value={category}
                    readOnly={!manage}
                    onChange={(event) => setCategory(event.currentTarget.value)}
                />
            </div>
            <div className="flex flex-col gap-1.5">
                <span className="text-ui font-medium">{t.clothing.list.target}</span>
                <Segmented
                    label={t.clothing.list.target}
                    choices={['legacy', 'enhanced', 'both'] as const}
                    value={target}
                    words={t.clothing.targets}
                    onChange={(next) => manage && setTarget(next)}
                />
            </div>
            <TextField
                label={words.description}
                value={description}
                readOnly={!manage}
                onChange={(event) => setDescription(event.currentTarget.value)}
            />
            {manage && (
                <div className="flex gap-2">
                    <Button
                        tone="ink"
                        icon={Save}
                        disabled={!changed || resource.trim() === ''}
                        onClick={() =>
                            onEdit([
                                {
                                    kind: 'setDetails',
                                    resource: resource.trim(),
                                    category: category.trim(),
                                    target,
                                    description,
                                },
                            ])
                        }
                    >
                        {words.save}
                    </Button>
                    {changed && (
                        <Button
                            tone="ghost"
                            onClick={() => {
                                setResource(project.resource);
                                setCategory(project.category);
                                setTarget(project.target);
                                setDescription(project.description);
                            }}
                        >
                            {t.clothing.formats.revert}
                        </Button>
                    )}
                </div>
            )}
        </Section>
    );
}

function Packs({
    view,
    catalog,
    manage,
    onEdit,
}: {
    view: ClothingProjectView;
    catalog: ClothingCatalog | undefined;
    manage: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.settings;
    const { project } = view;
    const [adding, setAdding] = useState(false);
    const [name, setName] = useState('');
    const [mode, setMode] = useState<PackMode>('addon');
    const [target, setTarget] = useState('');
    const taken = new Set(
        project.packs.flatMap((pack) => (pack.replaceTarget === null ? [] : [pack.replaceTarget])),
    );
    return (
        <Section title={words.packsTitle}>
            <p className="text-ui text-ink-2">{words.packsAbout}</p>
            <ul className="flex flex-col">
                {project.packs.map((pack) => {
                    const items = project.items.filter((item) => item.packId === pack.id).length;
                    return (
                        <li
                            key={pack.id}
                            className="flex flex-wrap items-center gap-x-3 gap-y-2 border-t border-line py-2.5 first:border-t-0"
                        >
                            <Package size={15} className="text-ink-3" aria-hidden="true" />
                            <span className="min-w-0 flex-[1_1_160px] truncate font-mono text-ui font-medium">
                                {pack.name}
                            </span>
                            <Chip tone={pack.mode === 'replace' ? 'accent' : 'neutral'}>
                                {pack.mode === 'replace'
                                    ? t.clothing.list.replaces(pack.replaceTarget ?? '')
                                    : t.clothing.list.addon}
                            </Chip>
                            <span className="text-small text-ink-3">{t.clothing.list.garments(items)}</span>
                            {pack.mode === 'addon' && (
                                <label className="flex items-center gap-2 text-small text-ink-2">
                                    <Checkbox
                                        checked={pack.autoSplit}
                                        disabled={!manage}
                                        onChange={(event) =>
                                            onEdit([
                                                {
                                                    kind: 'updatePack',
                                                    id: pack.id,
                                                    name: pack.name,
                                                    autoSplit: event.currentTarget.checked,
                                                },
                                            ])
                                        }
                                    />
                                    {words.autoSplit}
                                </label>
                            )}
                            {pack.gen9Locks.length > 0 && (
                                <span className="text-meta text-ink-3">
                                    {words.locks(format.number(pack.gen9Locks.length))}
                                </span>
                            )}
                            {manage && (
                                <Button
                                    size="icon-sm"
                                    tone="ghost"
                                    icon={Trash2}
                                    disabled={items > 0}
                                    aria-label={words.removePack(pack.name)}
                                    title={items > 0 ? words.removeFirst : words.removePack(pack.name)}
                                    onClick={() => onEdit([{ kind: 'removePack', id: pack.id }])}
                                />
                            )}
                        </li>
                    );
                })}
            </ul>
            {manage &&
                (adding ? (
                    <div className="flex flex-col gap-3 rounded-box border border-line p-3.5">
                        <Segmented
                            label={words.packMode}
                            choices={['addon', 'replace'] as const}
                            value={mode}
                            words={words.modes}
                            onChange={setMode}
                        />
                        <TextField
                            label={words.packName}
                            hint={mode === 'addon' ? words.packNameHint : words.packNameReplace}
                            value={name}
                            onChange={(event) => setName(event.currentTarget.value)}
                        />
                        {mode === 'replace' && (
                            <label className="flex flex-col gap-1.5">
                                <span className="text-ui font-medium">{words.replaceTarget}</span>
                                <select
                                    className={inputClass}
                                    value={target}
                                    onChange={(event) => setTarget(event.currentTarget.value)}
                                >
                                    <option value="">{words.pickCollection}</option>
                                    {(catalog?.rockstarCollections ?? []).map((collection) => (
                                        <option
                                            key={collection.name}
                                            value={collection.name}
                                            disabled={taken.has(collection.name)}
                                        >
                                            {collection.title === null
                                                ? collection.name
                                                : `${collection.name} · ${collection.title}`}
                                        </option>
                                    ))}
                                </select>
                                <span className="text-meta text-ink-3">{words.replaceAbout}</span>
                            </label>
                        )}
                        <div className="flex gap-2">
                            <Button
                                tone="ink"
                                icon={Plus}
                                disabled={name.trim() === '' || (mode === 'replace' && target === '')}
                                onClick={() => {
                                    onEdit([
                                        {
                                            kind: 'addPack',
                                            name: name.trim(),
                                            mode,
                                            replaceTarget: mode === 'replace' ? target : null,
                                            autoSplit: mode === 'addon',
                                        },
                                    ]);
                                    setAdding(false);
                                    setName('');
                                    setTarget('');
                                }}
                            >
                                {words.addPack}
                            </Button>
                            <Button tone="ghost" onClick={() => setAdding(false)}>
                                {t.common.cancel}
                            </Button>
                        </div>
                    </div>
                ) : (
                    <div>
                        <Button icon={Plus} onClick={() => setAdding(true)}>
                            {words.newPack}
                        </Button>
                    </div>
                ))}
            {manage && <PackTools view={view} onEdit={onEdit} />}
        </Section>
    );
}

function Remove({ view }: { view: ClothingProjectView }) {
    const { t } = useI18n();
    const words = t.clothing.settings;
    const client = useQueryClient();
    const navigate = useNavigate();
    const [asking, setAsking] = useState(false);
    const [typed, setTyped] = useState('');
    const remove = useMutation({
        mutationFn: () => deleteClothingProject(view.project.id),
        onSuccess: () => {
            void client.invalidateQueries({ queryKey: ['clothing'] });
            void navigate({ to: '/clothing' });
        },
    });
    return (
        <Section title={words.deleteTitle}>
            <p className="text-ui text-ink-2">{words.deleteAbout}</p>
            <div>
                <Button tone="danger" icon={Trash2} onClick={() => setAsking(true)}>
                    {words.delete}
                </Button>
            </div>
            {asking && (
                <Dialog
                    title={words.deleteConfirmTitle(view.project.resource)}
                    onClose={() => setAsking(false)}
                    footer={
                        <>
                            <Button tone="ghost" onClick={() => setAsking(false)}>
                                {t.common.cancel}
                            </Button>
                            <Button
                                tone="danger"
                                icon={Trash2}
                                disabled={typed !== view.project.resource}
                                pending={remove.isPending}
                                onClick={() => remove.mutate()}
                            >
                                {words.delete}
                            </Button>
                        </>
                    }
                >
                    <p className="text-body text-ink-2">{words.deleteConfirm}</p>
                    <TextField
                        label={words.typeName(view.project.resource)}
                        value={typed}
                        onChange={(event) => setTyped(event.currentTarget.value)}
                    />
                    {remove.isError && <Notice tone="danger">{errorMessage(t, remove.error)}</Notice>}
                </Dialog>
            )}
        </Section>
    );
}
