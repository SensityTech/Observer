import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Brush, ShieldCheck, Upload, Wrench } from 'lucide-react';
import { useRef, useState } from 'react';

import {
    checkClothingStore,
    clothingOverviewQuery,
    clothingSettingsQuery,
    pedQuery,
    pruneClothing,
    saveClothingSettings,
    setPed,
    setPedClips,
} from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import { send as sendFiles } from '../clothing/upload';
import type { DropFolder } from '../api/generated/clothing/DropFolder';
import type { ClothingSettings as Settings } from '../api/generated/clothing/ClothingSettings';
import type { PruneReport } from '../api/generated/clothing/PruneReport';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import type { SettingId } from './catalog';
import { SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLink, CategoryLoading, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };

const NUMBERS = {
    clothingKeepVersions: 'keepVersions',
    clothingKeepTrash: 'keepTrashDays',
    clothingTextureBudget: 'textureDictionaryBudget',
    clothingStreamBudget: 'streamBudgetMb',
} as const satisfies Partial<Record<SettingId, keyof Settings>>;

const THREADS = { clothingWorkThreads: 'workThreads' } as const satisfies Partial<Record<SettingId, keyof Settings>>;

const SWITCHES = {
    clothingExports: 'exports',
    clothingLogBuilds: 'logBuilds',
    clothingPedPreview: 'pedPreview',
    clothingPedAnimations: 'pedAnimations',
} as const satisfies Partial<Record<SettingId, keyof Settings>>;

/** What the clothing feature keeps, offers and warns about, and a sweep of what it no longer keeps. */
export function ClothingSettings() {
    const { t } = useI18n();
    const settings = useQuery(clothingSettingsQuery);
    return (
        <>
            <CategoryHead
                category="clothing"
                aside={<CategoryLink to="/clothing">{t.settings.clothing.open}</CategoryLink>}
            />
            {settings.isPending && <CategoryLoading />}
            {settings.isError && (
                <Notice tone="danger">
                    {t.settings.clothing.loadFailed} {errorMessage(t, settings.error)}
                </Notice>
            )}
            {settings.isSuccess && (
                <SettingsForm>
                    <ClothingForm stored={settings.data} />
                </SettingsForm>
            )}
        </>
    );
}

function ClothingForm({ stored }: { stored: Settings }) {
    const { t, format } = useI18n();
    const words = t.settings.clothing;
    const me = useMe();
    const client = useQueryClient();
    const canManage = allows(me, Permission.ClothingManage);
    const [draft, setDraft] = useState<Settings>(stored);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const [swept, setSwept] = useState<PruneReport | null>(null);
    const save = useMutation({
        mutationFn: () => saveClothingSettings(draft),
        onMutate: () => setOutcome(null),
        onSuccess: (saved) => {
            client.setQueryData(clothingSettingsQuery.queryKey, saved);
            setDraft(saved);
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    const prune = useMutation({
        mutationFn: pruneClothing,
        onSuccess: (report) => {
            setSwept(report);
            void client.invalidateQueries({ queryKey: ['clothing'] });
        },
    });
    const dropChanged = JSON.stringify(draft.dropFolder) !== JSON.stringify(stored.dropFolder);
    const changed = [
        ...(dropChanged ? (['clothingDropFolder'] as SettingId[]) : []),
        ...(Object.keys({ ...NUMBERS, ...THREADS, ...SWITCHES }) as SettingId[]),
    ].filter((id) => {
        if (id === 'clothingDropFolder') {
            return true;
        }
        const key = ({ ...NUMBERS, ...THREADS, ...SWITCHES } as Record<string, keyof Settings>)[id];
        return key !== undefined && draft[key] !== stored[key];
    });
    useSection({
        changed: canManage ? changed : [],
        pending: save.isPending,
        save: () => save.mutate(),
        discard: () => {
            setDraft(stored);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    return (
        <fieldset disabled={!canManage} className="flex min-w-0 flex-col gap-4">
            {!canManage && <Notice>{words.readOnly}</Notice>}
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={words.offered}>
                {(
                    Object.entries(SWITCHES) as [
                        SettingId,
                        'exports' | 'logBuilds' | 'pedPreview' | 'pedAnimations',
                    ][]
                ).map(([id, key]) => (
                    <SettingRow key={id} id={id} changed={changed.includes(id)}>
                        {(ids) => (
                            <Switch
                                id={ids.control}
                                aria-labelledby={ids.label}
                                aria-describedby={ids.about}
                                checked={draft[key]}
                                onChange={(event) =>
                                    setDraft({ ...draft, [key]: event.currentTarget.checked })
                                }
                            />
                        )}
                    </SettingRow>
                ))}
            </SettingsGroup>
            <SettingsGroup title={words.kept}>
                {(Object.entries(NUMBERS) as [SettingId, keyof typeof RANGES][]).map(([id, key]) => (
                    <SettingRow key={id} id={id} field changed={changed.includes(id)}>
                        {(ids) => (
                            <NumberInput
                                ids={ids}
                                range={RANGES[key]}
                                placeholder={words.none}
                                value={draft[key]}
                                onChange={(value) => setDraft({ ...draft, [key]: value })}
                            />
                        )}
                    </SettingRow>
                ))}
                <SettingRow id="clothingDropFolder" changed={changed.includes('clothingDropFolder')}>
                    {(ids) => (
                        <DropFolderField
                            ids={ids}
                            value={draft.dropFolder}
                            onChange={(dropFolder) => setDraft({ ...draft, dropFolder })}
                        />
                    )}
                </SettingRow>
                <SettingRow id="clothingPed">{() => <PedFiles />}</SettingRow>
                <SettingRow id="clothingPedClips">{() => <PedClips />}</SettingRow>
                <SettingRow id="clothingStore">{() => <StoreCheck />}</SettingRow>
                <SettingRow id="clothingPrune">
                    {() => (
                        <div className="flex flex-col items-start gap-2">
                            <Button icon={Brush} pending={prune.isPending} onClick={() => prune.mutate()}>
                                {words.prune}
                            </Button>
                            {swept !== null && (
                                <p className="text-small text-ink-2">
                                    {words.swept(
                                        swept.versions,
                                        swept.trash,
                                        swept.files,
                                        format.bytes(swept.bytes),
                                    )}
                                </p>
                            )}
                            {prune.isError && <Notice tone="danger">{errorMessage(t, prune.error)}</Notice>}
                        </div>
                    )}
                </SettingRow>
            </SettingsGroup>
            <SettingsGroup title={words.processor}>
                <SettingRow
                    id="clothingWorkThreads"
                    field
                    changed={changed.includes('clothingWorkThreads')}
                >
                    {(ids) => (
                        <NumberInput
                            ids={ids}
                            range={RANGES.workThreads}
                            placeholder={words.automatic}
                            value={draft.workThreads}
                            onChange={(workThreads) => setDraft({ ...draft, workThreads })}
                        />
                    )}
                </SettingRow>
            </SettingsGroup>
        </fieldset>
    );
}

const RANGES = {
    keepVersions: [5, 10_000],
    keepTrashDays: [1, 3650],
    textureDictionaryBudget: [100, 155_500],
    streamBudgetMb: [10, 100_000],
    workThreads: [1, 64],
} as const;

/** A whole number within its range, or none when the field is empty. */
function NumberInput({
    ids,
    range,
    placeholder,
    value,
    onChange,
}: {
    ids: { control: string; about: string };
    range: readonly [number, number];
    placeholder: string;
    value: number | null;
    onChange: (value: number | null) => void;
}) {
    return (
        <input
            id={ids.control}
            type="number"
            inputMode="numeric"
            min={range[0]}
            max={range[1]}
            placeholder={placeholder}
            aria-describedby={ids.about}
            className={cn(inputClass, 'max-w-40')}
            value={value === null ? '' : String(value)}
            onChange={(event) =>
                onChange(event.currentTarget.value === '' ? null : Number(event.currentTarget.value))
            }
        />
    );
}

function DropFolderField({
    ids,
    value,
    onChange,
}: {
    ids: { control: string; label: string; about: string };
    value: DropFolder | null;
    onChange: (value: DropFolder | null) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.clothing;
    const overview = useQuery(clothingOverviewQuery);
    const projects = overview.data?.projects ?? [];
    const first = projects[0];
    const packs = projects.find((project) => project.id === value?.projectId)?.packs ?? [];
    return (
        <div className="flex w-full max-w-md flex-col gap-3">
            <label className="flex items-center gap-2.5 text-ui">
                <Switch
                    id={ids.control}
                    aria-describedby={ids.about}
                    checked={value !== null}
                    disabled={value === null && first === undefined}
                    onChange={(event) =>
                        onChange(
                            event.currentTarget.checked && first !== undefined
                                ? { path: 'clothing-drop', projectId: first.id, packId: null }
                                : null,
                        )
                    }
                />
                {words.dropOn}
            </label>
            {value === null && first === undefined && (
                <p className="text-small text-ink-3">{words.dropNoProject}</p>
            )}
            {value !== null && (
                <>
                    <label className="flex flex-col gap-1.5">
                        <span className="text-small font-medium">{words.dropPath}</span>
                        <input
                            className={cn(inputClass, 'font-mono')}
                            value={value.path}
                            onChange={(event) => onChange({ ...value, path: event.currentTarget.value })}
                        />
                    </label>
                    <label className="flex flex-col gap-1.5">
                        <span className="text-small font-medium">{words.dropProject}</span>
                        <select
                            className={inputClass}
                            value={value.projectId}
                            onChange={(event) =>
                                onChange({ ...value, projectId: event.currentTarget.value, packId: null })
                            }
                        >
                            {projects.map((project) => (
                                <option key={project.id} value={project.id}>
                                    {project.resource}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label className="flex flex-col gap-1.5">
                        <span className="text-small font-medium">{words.dropPack}</span>
                        <select
                            className={inputClass}
                            value={value.packId ?? ''}
                            onChange={(event) =>
                                onChange({ ...value, packId: event.currentTarget.value || null })
                            }
                        >
                            <option value="">{words.dropFirstAddon}</option>
                            {packs.map((pack) => (
                                <option key={pack.id} value={pack.id}>
                                    {pack.name}
                                </option>
                            ))}
                        </select>
                    </label>
                </>
            )}
        </div>
    );
}

/** The store read again against its digests, and repaired from a kept build or the server's resource. */
function StoreCheck() {
    const { t, format } = useI18n();
    const words = t.settings.clothing;
    const check = useMutation({ mutationFn: (repair: boolean) => checkClothingStore(repair) });
    const health = check.data;
    const repairing = check.isPending && check.variables === true;
    const broken = health === undefined ? 0 : health.damaged.length + health.missing.length;
    return (
        <div className="flex flex-col items-start gap-2">
            <div className="flex flex-wrap gap-2">
                <Button
                    icon={ShieldCheck}
                    pending={check.isPending && check.variables === false}
                    disabled={check.isPending}
                    onClick={() => check.mutate(false)}
                >
                    {words.check}
                </Button>
                {health !== undefined && broken > 0 && (
                    <Button
                        icon={Wrench}
                        pending={repairing}
                        disabled={check.isPending}
                        onClick={() => check.mutate(true)}
                    >
                        {words.repair}
                    </Button>
                )}
            </div>
            {health !== undefined && (
                <Notice tone={broken === 0 ? 'success' : 'warning'}>
                    <span className="flex flex-col gap-1">
                        {words.checked(health.files, format.bytes(health.bytes))}
                        {health.repaired.length > 0 && <span>{words.repaired(health.repaired.length)}</span>}
                        {health.damaged.length > 0 && <span>{words.damaged(health.damaged.length)}</span>}
                        {health.missing.length > 0 && <span>{words.missing(health.missing.length)}</span>}
                        {broken === 0 && <span>{words.healthy}</span>}
                    </span>
                </Notice>
            )}
            {check.isError && <Notice tone="danger">{errorMessage(t, check.error)}</Notice>}
        </div>
    );
}

/** The freemode ped of each gender, sent once from the owner's own game: Observer ships none of it. */
function PedFiles() {
    const { t } = useI18n();
    const words = t.settings.clothing;
    return (
        <div className="flex w-full max-w-xl flex-col gap-3">
            <p className="text-small text-pretty text-ink-2">{words.pedAbout}</p>
            {(['male', 'female'] as const).map((gender) => (
                <PedGender key={gender} gender={gender} />
            ))}
        </div>
    );
}

function PedGender({ gender }: { gender: Gender }) {
    const { t } = useI18n();
    const words = t.settings.clothing;
    const client = useQueryClient();
    const ped = useQuery(pedQuery(gender));
    const input = useRef<HTMLInputElement>(null);
    const send = useMutation({
        mutationFn: async (files: File[]) =>
            setPed(
                gender,
                await sendFiles(
                    files.map((file) => ({ file, path: file.webkitRelativePath || file.name })),
                    () => {},
                ),
            ),
        onSuccess: (view) => client.setQueryData(pedQuery(gender).queryKey, view),
    });
    const view = ped.data;
    return (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-box border border-line px-3.5 py-2.5">
            <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-ui font-medium">{t.clothing.genders[gender]}</span>
                <span className="text-small text-ink-3">
                    {view === undefined
                        ? t.common.loading
                        : view.skeleton
                          ? words.pedHeld(
                                view.parts.length,
                                view.parts.filter((part) => part.textured).length,
                            )
                          : words.pedNone}
                </span>
            </span>
            <Button size="sm" icon={Upload} pending={send.isPending} onClick={() => input.current?.click()}>
                {view?.skeleton === true ? words.pedReplace : words.pedSend}
            </Button>
            <input
                ref={(element) => {
                    input.current = element;
                    element?.setAttribute('webkitdirectory', '');
                }}
                type="file"
                multiple
                aria-label={words.pedSendFor(t.clothing.genders[gender])}
                className="sr-only"
                tabIndex={-1}
                onChange={(event) => {
                    const files = [...(event.currentTarget.files ?? [])];
                    event.currentTarget.value = '';
                    if (files.length > 0) {
                        send.mutate(files);
                    }
                }}
            />
            {send.isError && (
                <div className="w-full">
                    <Notice tone="danger">{errorMessage(t, send.error)}</Notice>
                </div>
            )}
        </div>
    );
}

/** The `.ycd` clips the ped plays in the previews, sent once from the owner's own game. */
function PedClips() {
    const { t } = useI18n();
    const words = t.settings.clothing;
    const client = useQueryClient();
    const ped = useQuery(pedQuery('male'));
    const input = useRef<HTMLInputElement>(null);
    const send = useMutation({
        mutationFn: async (files: File[]) =>
            setPedClips(
                await sendFiles(
                    files.map((file) => ({ file, path: file.name })),
                    () => {},
                ),
            ),
        onSuccess: () => void client.invalidateQueries({ queryKey: ['clothing', 'ped'] }),
    });
    const clips = ped.data?.clips ?? [];
    return (
        <div className="flex w-full max-w-xl flex-col gap-3">
            <p className="text-small text-pretty text-ink-2">{words.clipsAbout}</p>
            <div className="flex flex-wrap items-center gap-3">
                <Button
                    size="sm"
                    icon={Upload}
                    pending={send.isPending}
                    onClick={() => input.current?.click()}
                >
                    {words.clipsSend}
                </Button>
                <span className="text-small text-ink-3">
                    {send.isSuccess ? words.clipsSent(send.data.length) : words.clipsHeld(clips.length)}
                </span>
            </div>
            {clips.length > 0 && (
                <ul className="flex flex-wrap gap-1.5">
                    {clips.slice(0, 24).map((clip) => (
                        <li
                            key={`${clip.file}#${clip.name}`}
                            title={words.clipBound(clip.boundPercent)}
                            className="inline-flex h-6.5 items-center rounded-[7px] border border-line bg-surface-2 px-2 font-mono text-caption text-ink-2"
                        >
                            {clip.name}
                        </li>
                    ))}
                </ul>
            )}
            <input
                ref={input}
                type="file"
                multiple
                accept=".ycd"
                aria-label={words.clipsSend}
                className="sr-only"
                tabIndex={-1}
                onChange={(event) => {
                    const files = [...(event.currentTarget.files ?? [])];
                    event.currentTarget.value = '';
                    if (files.length > 0) {
                        send.mutate(files);
                    }
                }}
            />
            {send.isError && <Notice tone="danger">{errorMessage(t, send.error)}</Notice>}
        </div>
    );
}
