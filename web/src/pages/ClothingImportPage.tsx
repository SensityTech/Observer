import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { Check, CircleAlert, Copy, File as FileIcon, Folder, Layers, Shirt, Upload, X } from 'lucide-react';
import { useRef, useState, type DragEvent } from 'react';

import { analyseImport, applyImport, clothingProjectQuery, importPackages } from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import type { ImportAnalysis } from '../api/generated/clothing/ImportAnalysis';
import type { PackagesImported } from '../api/generated/clothing/PackagesImported';
import type { Resolution } from '../api/generated/clothing/Resolution';
import type { Skin } from '../api/generated/clothing/Skin';
import type { Slot } from '../api/generated/clothing/Slot';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { ProgressBar } from '../components/Progress';
import { isProp, SLOTS } from '../clothing/model';
import { pickedFiles, send, type Picked } from '../clothing/upload';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';

type Choice = { gender: Gender | null; slot: Slot | null; skin: Skin | null };

/** Vestium's and DurtyClothTool's garment files, which come in whole rather than by their names. */
const isPackage = (one: Picked) => /\.(?:vestfile|dctpackage)$/i.test(one.file.name);

/**
 * Garments into a resource: dropped files, folders or a zip, read by their names; what the names
 * cannot tell is asked, row by row or for several rows at once, before anything is imported.
 */
export function ClothingImportPage() {
    const { t, format } = useI18n();
    const words = t.clothing.importPage;
    const id = useParams({ strict: false }).id ?? '';
    const navigate = useNavigate();
    const client = useQueryClient();
    const project = useQuery(clothingProjectQuery(id));
    const [packId, setPackId] = useState<string | null>(null);
    const [forced, setForced] = useState<Gender | null>(null);
    const [progress, setProgress] = useState<{ sent: number; total: number } | null>(null);
    const [analysis, setAnalysis] = useState<ImportAnalysis | null>(null);
    const [choices, setChoices] = useState<Record<string, Choice>>({});
    const [leftOut, setLeftOut] = useState<ReadonlySet<string>>(new Set());
    const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
    const [over, setOver] = useState(false);
    const [imported, setImported] = useState<PackagesImported | null>(null);
    const files = useRef<HTMLInputElement>(null);
    const folder = useRef<HTMLInputElement>(null);

    const upload = useMutation({
        mutationFn: async (dropped: Picked[]) => {
            if (dropped.filter((one) => one.file.name.toLowerCase().endsWith('.zip')).length > 1) {
                throw new Error(words.oneZip);
            }
            const packages = dropped.filter(isPackage).length;
            if (packages > 0 && packages < dropped.length) {
                throw new Error(words.packagesAlone);
            }
            const sentAs = await send(dropped, (sent, total) => setProgress({ sent, total }));
            if (packages > 0) {
                const done = await importPackages(id, sentAs, packId);
                client.setQueryData(clothingProjectQuery(id).queryKey, done.view);
                void client.invalidateQueries({ queryKey: ['clothing'], exact: true });
                setImported(done);
                return null;
            }
            return analyseImport(id, sentAs);
        },
        onSuccess: (read) => {
            if (read === null) {
                return;
            }
            setAnalysis(read);
            setChoices(
                Object.fromEntries(
                    read.unresolved.map((file) => [
                        file.file,
                        {
                            gender: forced ?? file.genderHint,
                            slot: file.suggestion?.slot ?? null,
                            skin: file.suggestion?.skin ?? null,
                        },
                    ]),
                ),
            );
        },
        onSettled: () => setProgress(null),
    });
    const apply = useMutation({
        mutationFn: (read: ImportAnalysis) => {
            const resolutions: Resolution[] = read.unresolved.flatMap((file) => {
                const choice = choices[file.file];
                if (leftOut.has(file.file) || choice?.gender == null || choice.slot === null) {
                    return [];
                }
                return [
                    {
                        file: file.file,
                        gender: choice.gender,
                        slot: choice.slot,
                        skin: isProp(choice.slot) ? null : (choice.skin ?? 'u'),
                    },
                ];
            });
            const unsettled = read.unresolved
                .filter((file) => !resolutions.some((resolution) => resolution.file === file.file))
                .map((file) => file.file);
            return applyImport(id, read.upload, {
                packId,
                forcedGender: forced,
                resolutions,
                leaveOut: unsettled,
            });
        },
        onSuccess: (view) => {
            client.setQueryData(clothingProjectQuery(id).queryKey, view);
            void client.invalidateQueries({ queryKey: ['clothing'], exact: true });
            void navigate({ to: '/clothing/$id', params: { id }, search: { tab: 'garments' } });
        },
    });

    const drop = async (event: DragEvent) => {
        event.preventDefault();
        setOver(false);
        upload.mutate(await pickedFiles(event.dataTransfer.items, event.dataTransfer.files));
    };
    const settle = (file: string, change: Partial<Choice>) =>
        setChoices((was) => {
            const targets = selected.has(file) ? [...selected] : [file];
            const next = { ...was };
            for (const target of targets) {
                next[target] = { ...(next[target] ?? { gender: null, slot: null, skin: null }), ...change };
            }
            return next;
        });

    const name = project.data?.project.resource ?? '';
    const packs = project.data?.project.packs ?? [];
    const settled =
        analysis === null
            ? 0
            : analysis.unresolved.filter(
                  (file) =>
                      leftOut.has(file.file) ||
                      (choices[file.file]?.gender != null && choices[file.file]?.slot != null),
              ).length;
    const waiting = analysis === null ? 0 : analysis.unresolved.length - settled;
    const step = imported !== null ? words.stepNames.length : analysis === null ? 0 : 1;

    return (
        <div className="flex flex-col gap-5 max-md:gap-4">
            <div className="flex flex-col gap-1.5">
                <p className="flex items-center gap-1.5 text-ui font-medium text-ink-3">
                    <Link to="/clothing" className="rounded-xs text-ink-2 hover:text-ink">
                        {t.clothing.list.title}
                    </Link>
                    <span aria-hidden="true">/</span>
                    <Link to="/clothing/$id" params={{ id }} className="rounded-xs text-ink-2 hover:text-ink">
                        {name}
                    </Link>
                    <span aria-hidden="true">/</span>
                    <span>{words.crumb}</span>
                </p>
                <div className="page-head">
                    <div className="flex min-w-0 flex-[1_1_320px] flex-col gap-1.5">
                        <h1 className="page-title">{words.title}</h1>
                        <p className="max-w-[66ch] text-body text-pretty text-ink-2">{words.lead}</p>
                    </div>
                    <Link
                        to="/clothing/$id"
                        params={{ id }}
                        className="inline-flex h-9.5 items-center rounded-control px-3.5 text-body font-medium text-ink-2 hover:bg-hover hover:text-ink"
                    >
                        {t.common.cancel}
                    </Link>
                </div>
            </div>

            <ol className="flex flex-wrap items-center gap-2.5 text-ui font-medium" aria-label={words.steps}>
                {words.stepNames.map((label, index) => (
                    <li
                        key={label}
                        aria-current={index === step ? 'step' : undefined}
                        className={cn('flex items-center gap-2', index === step ? 'text-ink' : 'text-ink-3')}
                    >
                        {index > 0 && (
                            <span
                                aria-hidden="true"
                                className="mr-0.5 h-px w-8 bg-line-strong max-md:w-3.5"
                            />
                        )}
                        <span
                            className={cn(
                                'grid size-5.5 place-items-center rounded-pill border border-line-strong font-mono text-caption font-semibold',
                                index < step && 'border-transparent bg-success-soft text-success',
                                index === step && 'border-transparent bg-btn text-btn-ink',
                            )}
                        >
                            {index < step ? (
                                <Check size={12} strokeWidth={3} aria-hidden="true" />
                            ) : (
                                index + 1
                            )}
                        </span>
                        <span className={cn(index !== step && 'max-md:sr-only')}>{label}</span>
                    </li>
                ))}
            </ol>

            {imported !== null && <Imported imported={imported} id={id} onAgain={() => setImported(null)} />}
            {imported !== null ? null : analysis === null ? (
                <>
                    <div className="flex flex-wrap gap-3">
                        <label className="flex min-w-0 flex-[1_1_220px] flex-col gap-1.5">
                            <span className="text-ui font-medium">{words.into}</span>
                            <select
                                className={inputClass}
                                value={packId ?? ''}
                                onChange={(event) => setPackId(event.currentTarget.value || null)}
                            >
                                <option value="">{words.firstWithRoom}</option>
                                {packs.map((pack) => (
                                    <option key={pack.id} value={pack.id}>
                                        {pack.name}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <label className="flex min-w-0 flex-[1_1_220px] flex-col gap-1.5">
                            <span className="text-ui font-medium">{words.gender}</span>
                            <select
                                className={inputClass}
                                value={forced ?? ''}
                                onChange={(event) =>
                                    setForced((event.currentTarget.value || null) as Gender | null)
                                }
                            >
                                <option value="">{words.fromNames}</option>
                                <option value="male">{words.allOf(t.clothing.genders.male)}</option>
                                <option value="female">{words.allOf(t.clothing.genders.female)}</option>
                            </select>
                        </label>
                    </div>
                    {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- files dropped here; the two buttons inside open the same pickers */}
                    <div
                        onDragOver={(event) => {
                            if (event.dataTransfer.types.includes('Files')) {
                                event.preventDefault();
                                setOver(true);
                            }
                        }}
                        onDragLeave={() => setOver(false)}
                        onDrop={(event) => void drop(event)}
                        className={cn(
                            'flex flex-col items-center gap-2.5 rounded-card border-[1.5px] border-dashed border-line-strong bg-[radial-gradient(var(--grid-dot)_1px,transparent_1px)] bg-size-[16px_16px] px-6 py-10 text-center',
                            over && 'border-accent bg-accent-soft',
                        )}
                    >
                        <span className="grid size-12 place-items-center rounded-[14px] border border-line bg-surface">
                            <Upload size={22} aria-hidden="true" />
                        </span>
                        <p className="text-card">{words.drop}</p>
                        <p className="text-small text-ink-2">{words.dropAbout}</p>
                        {upload.isPending ? (
                            <div className="flex w-full max-w-sm flex-col gap-1.5">
                                <ProgressBar
                                    label={words.sending}
                                    share={
                                        progress === null || progress.total === 0
                                            ? null
                                            : progress.sent / progress.total
                                    }
                                    valueText={
                                        progress === null
                                            ? words.reading
                                            : words.sent(
                                                  format.bytes(progress.sent),
                                                  format.bytes(progress.total),
                                              )
                                    }
                                />
                                <p className="text-meta text-ink-3">
                                    {progress === null
                                        ? words.reading
                                        : words.sent(
                                              format.bytes(progress.sent),
                                              format.bytes(progress.total),
                                          )}
                                </p>
                            </div>
                        ) : (
                            <div className="mt-1.5 flex flex-wrap justify-center gap-2">
                                <Button icon={FileIcon} onClick={() => files.current?.click()}>
                                    {words.chooseFiles}
                                </Button>
                                <Button icon={Folder} onClick={() => folder.current?.click()}>
                                    {words.chooseFolder}
                                </Button>
                            </div>
                        )}
                        <p className="text-meta text-ink-3">{words.limits}</p>
                        <input
                            ref={files}
                            aria-label={words.chooseFiles}
                            type="file"
                            multiple
                            accept=".ydd,.ytd,.yld,.zip,.vestfile,.dctpackage"
                            className="sr-only"
                            tabIndex={-1}
                            onChange={(event) => {
                                upload.mutate(
                                    [...(event.currentTarget.files ?? [])].map((file) => ({
                                        file,
                                        path: file.name,
                                    })),
                                );
                                event.currentTarget.value = '';
                            }}
                        />
                        <input
                            ref={(input) => {
                                folder.current = input;
                                input?.setAttribute('webkitdirectory', '');
                            }}
                            type="file"
                            multiple
                            aria-label={words.chooseFolder}
                            className="sr-only"
                            tabIndex={-1}
                            onChange={(event) => {
                                upload.mutate(
                                    [...(event.currentTarget.files ?? [])].map((file) => ({
                                        file,
                                        path: file.webkitRelativePath || file.name,
                                    })),
                                );
                                event.currentTarget.value = '';
                            }}
                        />
                    </div>
                    {upload.isError && (
                        <Notice tone="danger">
                            {upload.error instanceof Error &&
                            (upload.error.message === words.oneZip ||
                                upload.error.message === words.packagesAlone)
                                ? upload.error.message
                                : errorMessage(t, upload.error)}
                        </Notice>
                    )}
                    <section className="card">
                        <h2 className="border-b border-line px-4.5 py-3.5 card-title">{words.namesTitle}</h2>
                        <dl className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-x-4 max-md:grid-cols-1">
                            {words.names.map(([file, means]) => (
                                <div key={file} className="contents">
                                    <dt className="border-b border-line px-4.5 py-2.5 font-mono text-meta [overflow-wrap:anywhere] text-ink max-md:border-b-0 max-md:pb-0">
                                        {file}
                                    </dt>
                                    <dd className="border-b border-line px-4.5 py-2.5 text-small text-ink-2">
                                        {means}
                                    </dd>
                                </div>
                            ))}
                        </dl>
                    </section>
                </>
            ) : (
                <>
                    <div className="grid grid-cols-4 gap-3 max-md:grid-cols-2 max-md:gap-2">
                        <Tile
                            icon={Shirt}
                            label={words.tiles.garments}
                            value={format.number(analysis.garments)}
                            note={words.tiles.garmentsNote(
                                analysis.garments - analysis.unresolved.length - analysis.unplaced,
                                analysis.unresolved.length,
                            )}
                        />
                        <Tile
                            icon={Layers}
                            label={words.tiles.textures}
                            value={format.number(analysis.textures)}
                            note={words.tiles.texturesNote}
                        />
                        <Tile
                            icon={FileIcon}
                            label={words.tiles.others}
                            value={format.number(analysis.others)}
                            note={words.tiles.othersNote}
                        />
                        <Tile
                            icon={Copy}
                            label={words.tiles.duplicates}
                            value={format.number(analysis.duplicates)}
                            note={words.tiles.duplicatesNote}
                        />
                    </div>
                    {analysis.unplaced > 0 && (
                        <Notice tone="warning">{words.unplaced(analysis.unplaced)}</Notice>
                    )}
                    {analysis.unresolved.length > 0 && (
                        <section className="card">
                            <div className="flex flex-wrap items-center gap-2.5 border-b border-line px-4.5 py-3.5">
                                <h2 className="card-title">{words.needYou}</h2>
                                <Chip tone={waiting > 0 ? 'warning' : 'success'}>
                                    {words.files(analysis.unresolved.length)}
                                </Chip>
                                <span className="text-small text-ink-3 max-md:hidden">
                                    {words.needYouAbout}
                                </span>
                            </div>
                            {selected.size > 1 && (
                                <p className="border-b border-line bg-accent-soft px-4.5 py-2 text-small font-medium text-accent-ink">
                                    {words.selected(selected.size)}
                                </p>
                            )}
                            <ul>
                                {analysis.unresolved.map((file) => {
                                    const choice = choices[file.file] ?? {
                                        gender: null,
                                        slot: null,
                                        skin: null,
                                    };
                                    const out = leftOut.has(file.file);
                                    return (
                                        <li
                                            key={file.file}
                                            className={cn(
                                                'flex flex-wrap items-center gap-x-3 gap-y-2 border-t border-line px-4.5 py-2.5 first:border-t-0',
                                                selected.has(file.file) && 'bg-accent-soft',
                                                out && 'opacity-55',
                                            )}
                                        >
                                            <Checkbox
                                                checked={selected.has(file.file)}
                                                aria-label={words.select(file.file)}
                                                onChange={() =>
                                                    setSelected((was) => {
                                                        const next = new Set(was);
                                                        if (next.has(file.file)) {
                                                            next.delete(file.file);
                                                        } else {
                                                            next.add(file.file);
                                                        }
                                                        return next;
                                                    })
                                                }
                                            />
                                            <span className="flex min-w-0 flex-[1_1_220px] flex-col">
                                                <span className="truncate font-mono text-meta font-medium">
                                                    {file.file}
                                                </span>
                                                <span className="flex items-center gap-1 text-meta text-warning">
                                                    <CircleAlert size={12} aria-hidden="true" />
                                                    {words.reasons[file.reason]}
                                                    {file.linked.length > 0 && (
                                                        <span className="text-ink-3">
                                                            · {words.linked(file.linked.length)}
                                                        </span>
                                                    )}
                                                </span>
                                            </span>
                                            <select
                                                aria-label={words.gender}
                                                disabled={out}
                                                className={cn(inputClass, 'h-8 w-28 text-ui')}
                                                value={choice.gender ?? ''}
                                                onChange={(event) =>
                                                    settle(file.file, {
                                                        gender: (event.currentTarget.value ||
                                                            null) as Gender | null,
                                                    })
                                                }
                                            >
                                                <option value="">{words.genderPick}</option>
                                                <option value="male">{t.clothing.genders.male}</option>
                                                <option value="female">{t.clothing.genders.female}</option>
                                            </select>
                                            <select
                                                aria-label={words.slot}
                                                disabled={out}
                                                className={cn(inputClass, 'h-8 w-40 text-ui')}
                                                value={choice.slot ?? ''}
                                                onChange={(event) =>
                                                    settle(file.file, {
                                                        slot: (event.currentTarget.value ||
                                                            null) as Slot | null,
                                                    })
                                                }
                                            >
                                                <option value="">{words.slotPick}</option>
                                                {SLOTS.map((slot) => (
                                                    <option key={slot} value={slot}>
                                                        {t.clothing.slots[slot]} ({slot})
                                                    </option>
                                                ))}
                                            </select>
                                            {choice.slot !== null && !isProp(choice.slot) && (
                                                <select
                                                    aria-label={t.clothing.panel.skin}
                                                    disabled={out}
                                                    className={cn(inputClass, 'h-8 w-32 text-ui')}
                                                    value={choice.skin ?? 'u'}
                                                    onChange={(event) =>
                                                        settle(file.file, {
                                                            skin: event.currentTarget.value as Skin,
                                                        })
                                                    }
                                                >
                                                    <option value="u">{t.clothing.panel.skins.u}</option>
                                                    <option value="r">{t.clothing.panel.skins.r}</option>
                                                </select>
                                            )}
                                            <Button
                                                size="icon-sm"
                                                tone="ghost"
                                                icon={X}
                                                aria-pressed={out}
                                                aria-label={words.leaveOut(file.file)}
                                                title={words.leaveOut(file.file)}
                                                onClick={() =>
                                                    setLeftOut((was) => {
                                                        const next = new Set(was);
                                                        if (next.has(file.file)) {
                                                            next.delete(file.file);
                                                        } else {
                                                            next.add(file.file);
                                                        }
                                                        return next;
                                                    })
                                                }
                                            />
                                        </li>
                                    );
                                })}
                            </ul>
                        </section>
                    )}
                    <section className="card">
                        <div className="flex flex-wrap items-center gap-2.5 border-b border-line px-4.5 py-3.5">
                            <h2 className="card-title">{words.placed}</h2>
                            <Chip tone="success" icon={Check}>
                                {t.clothing.list.garments(
                                    analysis.placed.reduce((sum, placement) => sum + placement.count, 0),
                                )}
                            </Chip>
                        </div>
                        <ul>
                            {analysis.placed.map((placement) => (
                                <li
                                    key={`${placement.packId}-${placement.gender}-${placement.slot}`}
                                    className="flex flex-wrap items-baseline gap-x-2.5 gap-y-1 border-t border-line px-4.5 py-2.5 text-ui first:border-t-0"
                                >
                                    <span className="font-semibold">{t.clothing.slots[placement.slot]}</span>
                                    <span className="font-mono text-meta text-ink-3">{placement.slot}</span>
                                    <span className="text-ink-2">{t.clothing.genders[placement.gender]}</span>
                                    <span className="font-mono text-ink-2">
                                        {format.number(placement.count)}
                                    </span>
                                    <span
                                        className={cn(
                                            'text-small',
                                            placement.overflowed ? 'text-warning' : 'text-ink-3',
                                        )}
                                    >
                                        {words.into2(
                                            packs.find((pack) => pack.id === placement.packId)?.name ??
                                                placement.packId,
                                            placement.overflowed,
                                        )}
                                    </span>
                                </li>
                            ))}
                        </ul>
                    </section>
                    {apply.isError && <Notice tone="danger">{errorMessage(t, apply.error)}</Notice>}
                    <div className="card flex flex-wrap items-center justify-between gap-3 px-4 py-3 shadow-pop">
                        <span className="text-small text-ink-2">
                            {waiting > 0 ? words.waiting(waiting) : words.ready}
                        </span>
                        <div className="flex gap-2 max-md:w-full max-md:[&>*]:flex-1">
                            <Button tone="ghost" onClick={() => setAnalysis(null)}>
                                {words.again}
                            </Button>
                            <Button
                                tone="ink"
                                icon={Upload}
                                pending={apply.isPending}
                                onClick={() => apply.mutate(analysis)}
                            >
                                {words.import(analysis.garments - analysis.unplaced - waiting)}
                            </Button>
                        </div>
                    </div>
                </>
            )}
        </div>
    );
}

function Tile({
    icon: Icon,
    label,
    value,
    note,
}: {
    icon: typeof Shirt;
    label: string;
    value: string;
    note: string;
}) {
    return (
        <div className="card flex flex-col gap-1 px-4 py-3.5">
            <span className="flex items-center gap-1.5 text-small text-ink-2">
                <Icon size={14} aria-hidden="true" />
                {label}
            </span>
            <span className="text-figure">{value}</span>
            <span className="text-meta text-ink-3">{note}</span>
        </div>
    );
}

/** What Vestium's and DurtyClothTool's files brought in, and what they held that could not come. */
function Imported({
    imported,
    id,
    onAgain,
}: {
    imported: PackagesImported;
    id: string;
    onAgain: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.importPage;
    const skipped = (Object.keys(words.skipped) as (keyof PackagesImported['skipped'])[]).filter(
        (key) => imported.skipped[key] > 0,
    );
    return (
        <section aria-label={words.packagesTitle} className="card flex flex-col gap-3 p-4.5">
            <h2 className="flex items-center gap-2 card-title">
                <Check size={18} className="text-success" aria-hidden="true" />
                {words.packagesDone(imported.garments)}
            </h2>
            {skipped.length > 0 && (
                <ul className="flex list-disc flex-col gap-1 pl-5 text-small text-ink-2">
                    {skipped.map((key) => (
                        <li key={key}>{words.skipped[key](imported.skipped[key])}</li>
                    ))}
                </ul>
            )}
            <div className="flex flex-wrap gap-2">
                <Link
                    to="/clothing/$id"
                    params={{ id }}
                    search={{ tab: 'garments' }}
                    className="inline-flex h-9.5 items-center gap-1.5 rounded-control border border-transparent bg-btn px-3.5 text-body font-medium text-btn-ink shadow-btn"
                >
                    <Shirt size={16} aria-hidden="true" />
                    {words.seeGarments}
                </Link>
                <Button tone="ghost" icon={Upload} onClick={onAgain}>
                    {words.importMore}
                </Button>
            </div>
        </section>
    );
}
