import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
    ChevronLeft,
    ChevronRight,
    Copy,
    FileDown,
    Lock,
    MoveRight,
    Plus,
    Shirt,
    Sparkles,
    Trash2,
    Upload,
    X,
} from 'lucide-react';
import { lazy, Suspense, useContext, useRef, useState, type ReactNode } from 'react';

import {
    assetUrl,
    attachLinked,
    attachTextures,
    clothingProjectQuery,
    saveAssetFile,
    saveVestfile,
} from '../api/clothing';
import type { AudioFamily } from '../api/generated/clothing/AudioFamily';
import type { AudioPreset } from '../api/generated/clothing/AudioPreset';
import type { ClothingTarget } from '../api/generated/clothing/ClothingTarget';
import type { DrawableFacts } from '../api/generated/clothing/DrawableFacts';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Gender } from '../api/generated/clothing/Gender';
import type { HairSwitch } from '../api/generated/clothing/HairSwitch';
import type { Item } from '../api/generated/clothing/Item';
import type { LinkedFile } from '../api/generated/clothing/LinkedFile';
import type { Pack } from '../api/generated/clothing/Pack';
import type { Skin } from '../api/generated/clothing/Skin';
import type { Slot } from '../api/generated/clothing/Slot';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { inputClass } from '../components/Field';
import { Menu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage, AssetsProject } from './AssetImage';
import { EnhancedFilesSection } from './EnhancedFilesSection';
import { useClothingFeatures } from './features';
import { GarmentJournal } from './GarmentJournal';
import { GarmentPicker } from './GarmentPicker';
import { ModelTools } from './ModelTools';
import { OptimiseDialog } from './OptimiseDialog';
import { OutfitRow, outfitLayers, outfitOf, useOutfit } from './outfit';
import { PedControls, usePedLayers } from './ped';
import { levelsOf } from './project';
import { isProp, SLOTS } from './model';
import { letterOf, TextureList, type ListedTexture } from './TextureList';
import { send } from './upload';

const Preview3D = lazy(() => import('./Preview3D').then((module) => ({ default: module.Preview3D })));

/** A behaviour flag as the catalog gives it: its key and its bit in the mask. */
export type FlagChoice = { key: string; bit: number };

/**
 * One garment beside the grid, as Vestium's details: its picture, its textures, the settings its
 * slot takes, its flags, the shops, its tags and what can be done with it. Each change is one edit.
 */
export function GarmentPanel({
    item,
    position,
    picture,
    facts,
    details,
    textures,
    flags,
    sounds,
    packs,
    garments,
    positions,
    target,
    frozen,
    readOnly,
    onEdit,
    onStep,
    onClose,
    stage = true,
    shown: worn,
    onShow,
}: {
    item: Item;
    position: number;
    /** The garment's picture, until the turning preview. */
    picture: string | null;
    /** What the build measured: polygons, LODs, weight. */
    facts: readonly string[];
    /** The model's drawables as the build read them: levels of detail, shaders, embedded textures. */
    details: readonly DrawableFacts[] | null;
    textures: readonly ListedTexture[];
    flags: readonly FlagChoice[];
    sounds: readonly AudioPreset[];
    packs: readonly Pack[];
    /** The resource's garments, where a texture can go. */
    garments: readonly Item[];
    positions: Readonly<Record<string, number>>;
    target: ClothingTarget;
    frozen: boolean;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
    onStep: (delta: -1 | 1) => void;
    onClose: () => void;
    /** Whether the panel draws the garment itself; the editor draws it in a column of its own. */
    stage?: boolean;
    /** The texture the garment is drawn in, when the page that draws it keeps it. */
    shown?: string | null;
    onShow?: (id: string) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.panel;
    const ids = [item.id];
    const [own, setOwn] = useState<string | null>(textures[0]?.id ?? null);
    const shown = worn === undefined ? own : worn;
    const setShown = onShow ?? setOwn;
    const [giving, setGiving] = useState<{ textureId: string; copy: boolean } | null>(null);
    const [optimising, setOptimising] = useState<string[] | null>(null);
    const project = useContext(AssetsProject);
    const outfit = outfitOf(useOutfit(project).ids, garments, item);
    const ped = usePedLayers(item.gender, [item.slot, ...outfit.map((garment) => garment.slot)]);
    const layers = [...ped.layers, ...outfitLayers(project, outfit, ped.gender, ped.clip)];
    const client = useQueryClient();
    const features = useClothingFeatures();
    const ytd = useMutation({
        mutationFn: async ({ files, replace }: { files: File[]; replace: string | null }) => {
            const upload = await send(
                files.map((file) => ({ file, path: file.name })),
                () => {},
            );
            return attachTextures(project ?? '', item.id, upload, replace);
        },
        onSuccess: (view) => client.setQueryData(clothingProjectQuery(view.project.id).queryKey, view),
    });
    const saveFile = (textureId: string) => {
        const digest = item.textures.find((texture) => texture.id === textureId)?.asset ?? null;
        const name = textures.find((texture) => texture.id === textureId)?.name ?? item.label;
        if (project !== null && digest !== null) {
            void saveAssetFile(project, digest, `${name}.ytd`);
        }
    };
    const download = (textureId: string) => {
        const digest = item.textures.find((texture) => texture.id === textureId)?.asset ?? null;
        const name = textures.find((texture) => texture.id === textureId)?.name ?? item.label;
        if (project === null || digest === null) {
            return;
        }
        void assetUrl(project, digest, 'texture.png', 4096).then((url) => {
            const link = document.createElement('a');
            link.href = url;
            link.download = `${name}.png`;
            link.click();
        });
    };
    const givenLetter = letterOf(item.textures.findIndex((texture) => texture.id === giving?.textureId));
    const dummy = item.kind === 'dummy';
    const prop = isProp(item.slot);
    const otherGender = item.gender === 'male' ? 'female' : 'male';
    const flat =
        picture === null ? (
            <span className="flex flex-col items-center gap-2 text-small text-ink-3">
                <Shirt size={40} strokeWidth={1.25} />
                {t.clothing.noPreview}
            </span>
        ) : (
            <AssetImage
                digest={picture}
                file="texture.png"
                size={512}
                className="size-[80%] object-contain"
            />
        );

    return (
        <aside aria-label={item.label} className="card flex min-w-0 flex-col">
            <header className="flex items-start gap-2.5 px-4.5 pt-3.5 pb-3">
                <div className="min-w-0 flex-1">
                    <p className="eyebrow">
                        {words.eyebrow(
                            t.clothing.slots[item.slot],
                            item.slot,
                            t.clothing.position(position),
                            t.clothing.genders[item.gender],
                        )}
                    </p>
                    <Label
                        item={item}
                        readOnly={readOnly || dummy}
                        onRename={(label) => onEdit([{ kind: 'renameItem', id: item.id, label }])}
                    />
                </div>
                <span className="flex">
                    <Button
                        size="icon-sm"
                        icon={ChevronLeft}
                        aria-label={words.previous}
                        title={words.previous}
                        onClick={() => onStep(-1)}
                        className="rounded-r-none"
                    />
                    <Button
                        size="icon-sm"
                        icon={ChevronRight}
                        aria-label={words.next}
                        title={words.next}
                        onClick={() => onStep(1)}
                        className="-ml-px rounded-l-none"
                    />
                </span>
                <Button
                    size="icon-sm"
                    tone="ghost"
                    icon={X}
                    aria-label={words.close}
                    title={words.close}
                    onClick={onClose}
                />
            </header>

            {stage && (
                <div className="relative mx-3.5 grid h-72 place-items-center overflow-hidden rounded-box border border-line bg-[radial-gradient(110%_90%_at_50%_25%,var(--surface-3),var(--bg-subtle))]">
                    {dummy || item.asset === null ? (
                        <span className="flex flex-col items-center gap-2 text-small text-ink-3">
                            {dummy ? (
                                <Lock size={28} strokeWidth={1.5} />
                            ) : (
                                <Shirt size={40} strokeWidth={1.25} />
                            )}
                            {dummy ? t.clothing.reserved : t.clothing.noPreview}
                        </span>
                    ) : (
                        <Suspense fallback={flat}>
                            <Preview3D
                                key={item.asset}
                                model={item.asset}
                                layers={layers}
                                ped={ped.gender}
                                clip={ped.clip}
                                levels={levelsOf(details)}
                                texture={textures.find((texture) => texture.id === shown)?.thumb ?? null}
                                fallback={flat}
                                lead={<PedControls ped={ped} />}
                            />
                        </Suspense>
                    )}
                </div>
            )}
            {stage && !dummy && textures.length > 1 && (
                <fieldset className="mx-3.5 mt-2 flex flex-wrap gap-1.5">
                    <legend className="sr-only">{words.wear}</legend>
                    {textures.slice(0, 26).map((texture, index) => (
                        <button
                            key={texture.id}
                            type="button"
                            aria-pressed={texture.id === shown}
                            aria-label={words.wearLetter(letterOf(index))}
                            onClick={() => setShown(texture.id)}
                            className={cn(
                                'grid size-6.5 place-items-center rounded-sm border border-line-strong bg-surface-2 font-mono text-caption font-semibold text-ink-2 max-md:size-9',
                                texture.id === shown && 'border-transparent bg-accent text-on-accent',
                            )}
                        >
                            {letterOf(index)}
                        </button>
                    ))}
                </fieldset>
            )}
            {!dummy && item.asset !== null && (
                <div className="mx-3.5 mt-2">
                    <OutfitRow item={item} garments={garments} positions={positions} />
                </div>
            )}
            {(facts.length > 0 || !dummy) && (
                <div className="flex flex-wrap items-center gap-x-3 gap-y-1 px-4.5 pt-2.5">
                    <p className="flex min-w-0 flex-1 flex-wrap gap-x-3 gap-y-1 text-meta text-ink-3">
                        {facts.map((fact) => (
                            <span key={fact}>{fact}</span>
                        ))}
                    </p>
                    {!dummy && project !== null && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={FileDown}
                            title={words.vestfileAbout}
                            onClick={() => void saveVestfile(project, item.id)}
                        >
                            {words.vestfile}
                        </Button>
                    )}
                </div>
            )}

            <Section title={words.place}>
                <dl className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-ui max-md:grid-cols-1">
                    <Setting label={words.slot}>
                        <select
                            aria-label={words.slot}
                            value={item.slot}
                            disabled={readOnly || frozen}
                            title={frozen ? words.frozenPlace : undefined}
                            onChange={(event) => {
                                const slot = SLOTS.find((other) => other === event.currentTarget.value);
                                if (slot !== undefined) {
                                    onEdit([{ kind: 'changeSlot', ids, slot }]);
                                }
                            }}
                            className={cn(inputClass, 'h-8 w-auto max-w-full text-ui')}
                        >
                            {([false, true] as const).map((props) => (
                                <optgroup key={String(props)} label={props ? words.props : words.components}>
                                    {SLOTS.filter((slot) => isProp(slot) === props).map((slot: Slot) => (
                                        <option key={slot} value={slot}>
                                            {`${t.clothing.slots[slot]} · ${slot}`}
                                        </option>
                                    ))}
                                </optgroup>
                            ))}
                        </select>
                    </Setting>
                    <Setting label={words.gender}>
                        <Segmented
                            label={words.gender}
                            choices={['male', 'female'] as const satisfies readonly Gender[]}
                            value={item.gender}
                            words={t.clothing.genders}
                            onChange={(gender) =>
                                !readOnly &&
                                !frozen &&
                                gender !== item.gender &&
                                onEdit([{ kind: 'changeGender', ids, gender }])
                            }
                        />
                    </Setting>
                </dl>
                {frozen && !readOnly && <p className="text-meta text-ink-3">{words.frozenPlace}</p>}
            </Section>

            {!dummy && (
                <Section
                    title={words.textures}
                    count={words.textureCount(textures.length)}
                    aside={
                        !readOnly && project !== null && textures.some((texture) => !texture.dummy) ? (
                            <Button size="sm" tone="ghost" icon={Sparkles} onClick={() => setOptimising([])}>
                                {t.clothing.optimise.open}
                            </Button>
                        ) : undefined
                    }
                >
                    <TextureList
                        textures={textures}
                        shown={shown}
                        onShow={setShown}
                        onMove={(from, to) => {
                            const texture = item.textures[from];
                            if (texture !== undefined) {
                                onEdit([{ kind: 'moveTexture', itemId: item.id, textureId: texture.id, to }]);
                            }
                        }}
                        onRemove={(textureId) =>
                            onEdit([{ kind: 'removeTexture', itemId: item.id, textureId }])
                        }
                        onFiles={(files) => ytd.mutate({ files, replace: null })}
                        onReplace={(textureId, files) => ytd.mutate({ files, replace: textureId })}
                        onSaveFile={saveFile}
                        onDuplicate={(textureId) =>
                            onEdit([{ kind: 'duplicateTexture', itemId: item.id, textureId }])
                        }
                        onOptimise={(textureId) => setOptimising([textureId])}
                        onDownload={download}
                        onTransfer={(textureId, copy) => setGiving({ textureId, copy })}
                        onHold={() => onEdit([{ kind: 'addDummyTexture', itemId: item.id }])}
                        onSort={() => onEdit([{ kind: 'sortTextures', itemId: item.id }])}
                        sortLocked={frozen}
                        readOnly={readOnly}
                    />
                    {ytd.isPending && (
                        <p className="text-meta text-ink-3">{t.clothing.textureList.sending}</p>
                    )}
                    {ytd.isError && <Notice tone="danger">{errorMessage(t, ytd.error)}</Notice>}
                </Section>
            )}
            {optimising !== null && project !== null && (
                <OptimiseDialog
                    project={project}
                    itemIds={[item.id]}
                    textureIds={optimising}
                    onClose={() => setOptimising(null)}
                />
            )}
            {giving !== null && (
                <GarmentPicker
                    title={
                        giving.copy
                            ? t.clothing.picker.copyTitle(givenLetter)
                            : t.clothing.picker.moveTitle(givenLetter)
                    }
                    about={giving.copy ? t.clothing.picker.copyAbout : t.clothing.picker.moveAbout}
                    garments={garments.filter(
                        (other) =>
                            other.id !== item.id && other.kind !== 'dummy' && other.textures.length < 26,
                    )}
                    positions={positions}
                    onPick={(targetId) => {
                        onEdit([
                            {
                                kind: 'transferTexture',
                                itemId: item.id,
                                textureId: giving.textureId,
                                targetId,
                                copy: giving.copy,
                            },
                        ]);
                        setGiving(null);
                    }}
                    onClose={() => setGiving(null)}
                />
            )}

            {!dummy && (
                <Section title={words.model}>
                    <dl className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-ui max-md:grid-cols-1">
                        {!prop && (
                            <Setting label={words.skin}>
                                <Segmented
                                    label={words.skin}
                                    choices={['u', 'r'] as const satisfies readonly Skin[]}
                                    value={item.skin ?? 'u'}
                                    words={words.skins}
                                    counts={{ u: '_u', r: '_r' }}
                                    onChange={(skin) => !readOnly && onEdit([{ kind: 'setSkin', ids, skin }])}
                                />
                            </Setting>
                        )}
                        {!prop && (
                            <>
                                <Setting label={words.firstPerson}>
                                    <LinkedFileField
                                        item={item}
                                        file="firstPerson"
                                        readOnly={readOnly}
                                        onEdit={onEdit}
                                    />
                                </Setting>
                                <Setting label={words.physics}>
                                    <LinkedFileField
                                        item={item}
                                        file="physics"
                                        readOnly={readOnly}
                                        onEdit={onEdit}
                                    />
                                </Setting>
                            </>
                        )}
                        {details !== null && details.length > 0 && <ModelDetails details={details} />}
                        {item.slot === 'feet' && (
                            <Setting label={words.heels}>
                                <NumberInput
                                    label={words.heels}
                                    value={item.highHeels}
                                    readOnly={readOnly}
                                    onChange={(value) => onEdit([{ kind: 'setHighHeels', ids, value }])}
                                />
                            </Setting>
                        )}
                        {item.slot === 'berd' && (
                            <Setting label={words.hair}>
                                <Segmented
                                    label={words.hair}
                                    choices={['keep', 'partial', 'full'] as const}
                                    value={item.hairSwitch ?? 'keep'}
                                    words={words.hairSwitches}
                                    onChange={(choice) =>
                                        !readOnly &&
                                        onEdit([
                                            {
                                                kind: 'setHairSwitch',
                                                ids,
                                                value:
                                                    choice === 'keep' ? null : (choice satisfies HairSwitch),
                                            },
                                        ])
                                    }
                                />
                            </Setting>
                        )}
                        {item.slot === 'p_head' && (
                            <Setting label={words.hairScale}>
                                <Segmented
                                    label={words.hairScale}
                                    choices={['none', 'partly', 'fully'] as const}
                                    value={
                                        item.hairScale === -1
                                            ? 'fully'
                                            : item.hairScale === -0.5
                                              ? 'partly'
                                              : 'none'
                                    }
                                    words={words.hairScales}
                                    onChange={(choice) =>
                                        !readOnly &&
                                        onEdit([
                                            {
                                                kind: 'setHairScale',
                                                ids,
                                                value:
                                                    choice === 'fully'
                                                        ? -1
                                                        : choice === 'partly'
                                                          ? -0.5
                                                          : null,
                                            },
                                        ])
                                    }
                                />
                            </Setting>
                        )}
                        <Setting label={words.sound}>
                            <select
                                aria-label={words.sound}
                                value={item.audioPreset ?? ''}
                                disabled={readOnly}
                                onChange={(event) =>
                                    onEdit([
                                        {
                                            kind: 'setAudioPreset',
                                            ids,
                                            value:
                                                event.currentTarget.value === ''
                                                    ? null
                                                    : event.currentTarget.value,
                                        },
                                    ])
                                }
                                className={cn(inputClass, 'h-8 w-auto max-w-full font-mono text-small')}
                            >
                                <option value="">{words.soundNone}</option>
                                {item.audioPreset !== null &&
                                    !sounds.some((sound) => sound.name === item.audioPreset) && (
                                        <option value={item.audioPreset}>{item.audioPreset}</option>
                                    )}
                                {familiesFor(item.slot).map((family) => (
                                    <optgroup key={family} label={words.soundFamilies[family]}>
                                        {sounds
                                            .filter((sound) => sound.family === family)
                                            .map((sound) => (
                                                <option key={sound.name} value={sound.name}>
                                                    {sound.name}
                                                </option>
                                            ))}
                                    </optgroup>
                                ))}
                            </select>
                        </Setting>
                        {prop && (
                            <Setting label={words.alpha}>
                                <Switch
                                    checked={item.propRenderAlpha}
                                    disabled={readOnly}
                                    aria-label={words.alpha}
                                    onChange={(event) =>
                                        onEdit([
                                            {
                                                kind: 'setPropRenderAlpha',
                                                ids,
                                                value: event.currentTarget.checked,
                                            },
                                        ])
                                    }
                                />
                            </Setting>
                        )}
                    </dl>
                    {details !== null &&
                        details.length > 0 &&
                        project !== null &&
                        (readOnly ? (
                            details.some((drawable) => drawable.keyedAlike) && (
                                <p className="text-meta text-pretty text-ink-3">
                                    {t.clothing.modelTools.keyedAlike}
                                </p>
                            )
                        ) : (
                            <ModelTools project={project} itemId={item.id} details={details} />
                        ))}
                </Section>
            )}

            {!dummy && (
                <EnhancedFilesSection item={item} target={target} readOnly={readOnly} onEdit={onEdit} />
            )}

            {!dummy && flags.length > 0 && (
                <Section
                    title={words.flags}
                    count={words.flagCount(
                        flags.filter((flag) => (item.behaviourFlags & flag.bit) !== 0).length,
                    )}
                >
                    <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 max-md:grid-cols-1">
                        {flags.map((flag) => {
                            const on = (item.behaviourFlags & flag.bit) !== 0;
                            return (
                                <label
                                    key={flag.key}
                                    className={cn('flex items-center gap-2.5 text-ui', !on && 'text-ink-2')}
                                >
                                    <Checkbox
                                        checked={on}
                                        disabled={readOnly}
                                        onChange={() =>
                                            onEdit([
                                                {
                                                    kind: 'setBehaviourFlags',
                                                    ids,
                                                    value: item.behaviourFlags ^ flag.bit,
                                                },
                                            ])
                                        }
                                    />
                                    {t.clothing.flags[flag.key] ?? flag.key}
                                </label>
                            );
                        })}
                    </div>
                </Section>
            )}

            {!dummy && (
                <Section
                    title={words.shops}
                    aside={
                        <Switch
                            checked={!item.shopHidden}
                            disabled={readOnly}
                            aria-label={words.shops}
                            onChange={(event) =>
                                onEdit([{ kind: 'setShopHidden', ids, value: !event.currentTarget.checked }])
                            }
                        />
                    }
                >
                    <p className="text-meta text-ink-3">{item.shopHidden ? words.shopsOff : words.shopsOn}</p>
                </Section>
            )}

            {!dummy && (
                <Section title={words.tags}>
                    <Tags
                        tags={item.tags}
                        readOnly={readOnly}
                        onChange={(tags) => onEdit([{ kind: 'setTags', ids, tags }])}
                    />
                </Section>
            )}

            {!dummy && (
                <Section title={words.creator}>
                    <dl className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-ui max-md:grid-cols-1">
                        <Setting label={words.creatorName}>
                            <TextInput
                                label={words.creatorName}
                                placeholder={words.creatorNameHint}
                                value={item.creator}
                                readOnly={readOnly}
                                onChange={(creator) =>
                                    onEdit([{ kind: 'setCreator', ids, creator, url: item.creatorUrl }])
                                }
                            />
                        </Setting>
                        <Setting label={words.creatorUrl}>
                            <TextInput
                                label={words.creatorUrl}
                                placeholder="https://"
                                type="url"
                                value={item.creatorUrl}
                                readOnly={readOnly}
                                onChange={(url) =>
                                    onEdit([{ kind: 'setCreator', ids, creator: item.creator, url }])
                                }
                            />
                        </Setting>
                    </dl>
                </Section>
            )}

            {project !== null && features.isOn('journal') && (
                <GarmentJournal project={project} itemId={item.id} />
            )}

            {!readOnly && (
                <footer className="flex flex-wrap gap-1.5 border-t border-line px-3.5 py-3">
                    {!dummy && (
                        <Button
                            size="sm"
                            icon={Copy}
                            onClick={() => onEdit([{ kind: 'duplicateItems', ids, toOtherGender: true }])}
                        >
                            {words.copyTo(t.clothing.genders[otherGender])}
                        </Button>
                    )}
                    {!frozen && packs.length > 1 && (
                        <Menu
                            label={words.move}
                            buttonClassName="inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-surface px-2.5 text-ui font-medium shadow-sm hover:bg-surface-2"
                            placement="below-end"
                            items={packs
                                .filter((pack) => pack.id !== item.packId)
                                .map((pack) => ({
                                    label: words.moveTo(pack.name),
                                    icon: MoveRight,
                                    onSelect: () => onEdit([{ kind: 'moveToPack', ids, packId: pack.id }]),
                                }))}
                        >
                            <MoveRight size={16} aria-hidden="true" />
                            {words.move}
                        </Menu>
                    )}
                    {!dummy && (
                        <Button
                            size="sm"
                            icon={Lock}
                            title={words.reserveAbout}
                            onClick={() => onEdit([{ kind: 'replaceWithDummies', ids }])}
                        >
                            {words.reserve}
                        </Button>
                    )}
                    <span className="flex-1" />
                    <Button
                        size="icon-sm"
                        tone="ghost"
                        icon={Trash2}
                        aria-label={words.delete}
                        title={words.delete}
                        className="text-danger-ink"
                        onClick={() => onEdit([{ kind: 'removeItems', ids }])}
                    />
                </footer>
            )}
        </aside>
    );
}

function Section({
    title,
    count,
    aside,
    children,
}: {
    title: string;
    count?: string;
    aside?: ReactNode;
    children: ReactNode;
}) {
    return (
        <section className="mt-3 flex flex-col gap-2.5 border-t border-line px-4.5 py-3.5 first-of-type:mt-3">
            <h3 className="flex items-center gap-2 text-ui font-semibold">
                {title}
                {count !== undefined && <span className="text-small font-normal text-ink-3">{count}</span>}
                {aside !== undefined && <span className="ml-auto flex">{aside}</span>}
            </h3>
            {children}
        </section>
    );
}

function Setting({ label, children }: { label: string; children: ReactNode }) {
    return (
        <>
            <dt className="text-small text-ink-3">{label}</dt>
            <dd className="flex min-w-0 flex-wrap items-center gap-1.5">{children}</dd>
        </>
    );
}

function ModelDetails({ details }: { details: readonly DrawableFacts[] }) {
    const { t, format } = useI18n();
    const words = t.clothing.panel;
    const shaders = [...new Set(details.flatMap((drawable) => drawable.shaders))];
    const embedded = [...new Set(details.flatMap((drawable) => drawable.embedded))];
    const skinned = details.every((drawable) => drawable.skinned);
    return (
        <>
            <Setting label={words.lods}>
                {details.map((drawable, index) => (
                    // oxlint-disable-next-line react/no-array-index-key -- a model's drawables have no name, only their order
                    <ol key={index} aria-label={words.lods} className="flex flex-wrap gap-1">
                        {drawable.lods.map((triangles, level) => {
                            const name = words.lodNames[level] ?? String(level);
                            return (
                                <li
                                    key={name}
                                    title={
                                        triangles === null
                                            ? words.lodNone(name)
                                            : words.lodTriangles(
                                                  name,
                                                  triangles,
                                                  drawable.vertices[level] ?? null,
                                              )
                                    }
                                    className={cn(
                                        'inline-flex h-6.5 items-center rounded-[7px] border px-2 font-mono text-caption',
                                        triangles === null
                                            ? 'border-dashed border-line-strong text-ink-3'
                                            : 'border-line bg-surface-2 text-ink-2',
                                    )}
                                >
                                    <span className="sr-only">
                                        {triangles === null
                                            ? words.lodNone(name)
                                            : words.lodTriangles(
                                                  name,
                                                  triangles,
                                                  drawable.vertices[level] ?? null,
                                              )}
                                    </span>
                                    <span aria-hidden="true">
                                        {triangles === null ? '—' : format.number(triangles)}
                                    </span>
                                </li>
                            );
                        })}
                    </ol>
                ))}
            </Setting>
            <Setting label={words.skinned}>
                <span className={cn('text-small', skinned ? 'text-ink-2' : 'text-warning')}>
                    {skinned ? words.skinnedYes : words.skinnedNo}
                </span>
            </Setting>
            {shaders.length > 0 && (
                <Setting label={words.shaders}>
                    {shaders.map((shader) => (
                        <FileName key={shader} value={shader} none={words.none} whole />
                    ))}
                </Setting>
            )}
            {embedded.length > 0 && (
                <Setting label={words.embedded}>
                    {embedded.map((texture) => (
                        <FileName key={texture} value={texture} none={words.none} whole />
                    ))}
                </Setting>
            )}
        </>
    );
}

/** A file by its digest, cut short; a name, with `whole`, in full. */
/**
 * A file that goes with the garment's model, sent alone from here: a new one takes the place of the
 * one before, and taking it off is an edit Ctrl Z brings back.
 */
function LinkedFileField({
    item,
    file,
    readOnly,
    onEdit,
}: {
    item: Item;
    file: LinkedFile;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.panel;
    const project = useContext(AssetsProject);
    const client = useQueryClient();
    const input = useRef<HTMLInputElement>(null);
    const value = file === 'firstPerson' ? item.firstPerson : item.physics;
    const name = file === 'firstPerson' ? words.firstPerson : words.physics;
    const attach = useMutation({
        mutationFn: async (picked: File) => {
            const upload = await send([{ file: picked, path: picked.name }], () => {});
            return attachLinked(project ?? '', item.id, upload);
        },
        onSuccess: (view) => client.setQueryData(clothingProjectQuery(view.project.id).queryKey, view),
    });
    return (
        <>
            <FileName value={value} none={words.none} />
            {!readOnly && (
                <>
                    <Button
                        size="sm"
                        tone="ghost"
                        icon={Upload}
                        title={words.linkedAbout[file]}
                        pending={attach.isPending}
                        onClick={() => input.current?.click()}
                    >
                        {value === null ? words.linkedAdd : words.linkedReplace}
                    </Button>
                    {value !== null && (
                        <Button
                            size="icon-sm"
                            tone="ghost"
                            icon={Trash2}
                            aria-label={words.linkedRemove(name)}
                            title={words.linkedRemove(name)}
                            onClick={() => onEdit([{ kind: 'clearLinked', itemId: item.id, file }])}
                        />
                    )}
                    <input
                        ref={input}
                        type="file"
                        accept={file === 'firstPerson' ? '.ydd' : '.yld'}
                        aria-label={`${name}: ${value === null ? words.linkedAdd : words.linkedReplace}`}
                        className="sr-only"
                        tabIndex={-1}
                        onChange={(event) => {
                            const picked = event.currentTarget.files?.[0];
                            event.currentTarget.value = '';
                            if (picked !== undefined) {
                                attach.mutate(picked);
                            }
                        }}
                    />
                </>
            )}
            {attach.isError && (
                <span className="basis-full">
                    <Notice tone="danger">{errorMessage(t, attach.error)}</Notice>
                </span>
            )}
        </>
    );
}

function FileName({ value, none, whole = false }: { value: string | null; none: string; whole?: boolean }) {
    return value === null ? (
        <span className="text-small text-ink-3">{none}</span>
    ) : (
        <span
            title={whole ? value : undefined}
            className="inline-flex h-6.5 max-w-full items-center truncate rounded-[7px] border border-line bg-surface-2 px-2 font-mono text-caption text-ink-2"
        >
            {whole ? value : value.slice(0, 12)}
        </span>
    );
}

function Label({
    item,
    readOnly,
    onRename,
}: {
    item: Item;
    readOnly: boolean;
    onRename: (label: string) => void;
}) {
    const { t } = useI18n();
    const [draft, setDraft] = useState(item.label);
    const [was, setWas] = useState(item.label);
    if (was !== item.label) {
        setWas(item.label);
        setDraft(item.label);
    }
    const commit = () => {
        const label = draft.trim();
        if (label !== '' && label !== item.label) {
            onRename(label);
        } else {
            setDraft(item.label);
        }
    };
    if (readOnly) {
        return <h2 className="text-figure-sm leading-snug">{item.label}</h2>;
    }
    return (
        <h2 className="text-figure-sm leading-snug">
            <input
                value={draft}
                aria-label={t.clothing.panel.rename}
                onChange={(event) => setDraft(event.currentTarget.value)}
                onBlur={commit}
                onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                        event.currentTarget.blur();
                    } else if (event.key === 'Escape') {
                        setDraft(item.label);
                    }
                }}
                className="-mx-1 w-full rounded-xs bg-transparent px-1 outline-hidden hover:bg-hover focus-visible:bg-surface-2 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent"
            />
        </h2>
    );
}

/** The sound families a slot's garment walks with, its own first. */
function familiesFor(slot: Slot): AudioFamily[] {
    const own: AudioFamily = slot === 'feet' ? 'shoe' : slot === 'lowr' ? 'lower' : 'upper';
    return [own, ...(['upper', 'lower', 'shoe'] as const).filter((family) => family !== own)];
}

function TextInput({
    label,
    placeholder,
    type = 'text',
    value,
    readOnly,
    onChange,
}: {
    label: string;
    placeholder: string;
    type?: 'text' | 'url';
    value: string | null;
    readOnly: boolean;
    onChange: (value: string | null) => void;
}) {
    const [draft, setDraft] = useState(value ?? '');
    const [was, setWas] = useState(value);
    if (was !== value) {
        setWas(value);
        setDraft(value ?? '');
    }
    return (
        <input
            type={type}
            aria-label={label}
            placeholder={placeholder}
            value={draft}
            readOnly={readOnly}
            onChange={(event) => setDraft(event.currentTarget.value)}
            onBlur={() => {
                const next = draft.trim() === '' ? null : draft.trim();
                if (next !== value) {
                    onChange(next);
                }
            }}
            onKeyDown={(event) => {
                if (event.key === 'Enter') {
                    event.currentTarget.blur();
                } else if (event.key === 'Escape') {
                    setDraft(value ?? '');
                }
            }}
            className={cn(inputClass, 'h-8 w-full text-ui')}
        />
    );
}

function NumberInput({
    label,
    value,
    readOnly,
    onChange,
}: {
    label: string;
    value: number | null;
    readOnly: boolean;
    onChange: (value: number | null) => void;
}) {
    const [draft, setDraft] = useState(value === null ? '' : String(value));
    return (
        <input
            inputMode="decimal"
            aria-label={label}
            value={draft}
            readOnly={readOnly}
            onChange={(event) => setDraft(event.currentTarget.value)}
            onBlur={() => {
                const parsed = draft.trim() === '' ? null : Number(draft.replace(',', '.'));
                if (parsed === null || Number.isFinite(parsed)) {
                    onChange(parsed);
                }
            }}
            className={cn(inputClass, 'h-8 w-24 text-ui')}
        />
    );
}

function Tags({
    tags,
    readOnly,
    onChange,
}: {
    tags: readonly string[];
    readOnly: boolean;
    onChange: (tags: string[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.panel;
    const [draft, setDraft] = useState('');
    const add = () => {
        const tag = draft.trim().toLowerCase();
        setDraft('');
        if (tag !== '' && !tags.includes(tag)) {
            onChange([...tags, tag]);
        }
    };
    return (
        <div className="flex flex-wrap items-center gap-1.5">
            {tags.map((tag) => (
                <span
                    key={tag}
                    className="inline-flex h-6.5 items-center gap-1 rounded-pill border border-line bg-surface-2 pr-1 pl-2.5 text-small text-ink-2"
                >
                    {tag}
                    {!readOnly && (
                        <button
                            type="button"
                            aria-label={words.removeTag(tag)}
                            onClick={() => onChange(tags.filter((other) => other !== tag))}
                            className="grid size-5 place-items-center rounded-pill text-ink-3 hover:bg-hover hover:text-ink"
                        >
                            <X size={12} />
                        </button>
                    )}
                </span>
            ))}
            {!readOnly && (
                <span className="inline-flex items-center gap-1">
                    <Plus size={14} className="text-ink-3" aria-hidden="true" />
                    <input
                        value={draft}
                        aria-label={words.addTag}
                        placeholder={words.addTag}
                        onChange={(event) => setDraft(event.currentTarget.value)}
                        onKeyDown={(event) => {
                            if (event.key === 'Enter') {
                                event.preventDefault();
                                add();
                            }
                        }}
                        onBlur={add}
                        className="h-6.5 w-28 rounded-xs bg-transparent px-1 text-small outline-hidden placeholder:text-ink-3 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent"
                    />
                </span>
            )}
        </div>
    );
}
