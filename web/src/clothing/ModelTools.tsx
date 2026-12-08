import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ImagePlus, Layers, Pencil, Ruler, Trash2 } from 'lucide-react';
import { useRef, useState } from 'react';

import { changeModels, clothingProjectQuery, replaceEmbedded } from '../api/clothing';
import type { DrawableFacts } from '../api/generated/clothing/DrawableFacts';
import type { ModelChangeKind } from '../api/generated/clothing/ModelChangeKind';
import type { ModelsCleaned } from '../api/generated/clothing/ModelsCleaned';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { inputClass } from '../components/Field';
import { Menu } from '../components/Menu';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { LevelsDialog } from './LevelsDialog';
import { Unchanged } from './Unchanged';
import { send } from './upload';

const IMAGES = '.png,.jpg,.jpeg,.tga,.bmp,.tif,.tiff,.dds,.psd';

/**
 * What Vestium changes in a garment's model without Blender: its levels of detail made from its high
 * level, their distances, and each embedded
 * texture renamed, taken out or made again from an image, or a new one added. A model whose embedded
 * textures share a code is left as it is.
 */
export function ModelTools({
    project,
    itemId,
    details,
}: {
    project: string;
    itemId: string;
    details: readonly DrawableFacts[];
}) {
    const { t, format } = useI18n();
    const words = t.clothing.modelTools;
    const client = useQueryClient();
    const [asking, setAsking] = useState<'lods' | 'levels' | 'rename' | 'add' | null>(null);
    const [texture, setTexture] = useState('');
    const picker = useRef<HTMLInputElement>(null);
    const keyedAlike = details.some((drawable) => drawable.keyedAlike);
    const embedded = [...new Set(details.flatMap((drawable) => drawable.embedded))];
    const settle = (done: ModelsCleaned) =>
        client.setQueryData(clothingProjectQuery(project).queryKey, done.view);
    const change = useMutation({
        mutationFn: (kind: ModelChangeKind) => changeModels(project, { itemIds: [itemId], change: kind }),
        onSuccess: settle,
    });
    const image = useMutation({
        mutationFn: async ({ file, name }: { file: File; name: string }) =>
            replaceEmbedded(project, await send([{ file, path: file.name }], () => {}), {
                itemIds: [itemId],
                name,
            }),
        onSuccess: settle,
    });
    const done = change.data ?? image.data;
    const failure = change.error ?? image.error;
    const pickImage = (name: string) => {
        setTexture(name);
        picker.current?.click();
    };

    if (keyedAlike) {
        return <p className="text-meta text-pretty text-ink-3">{words.keyedAlike}</p>;
    }
    return (
        <div className="flex flex-col gap-2">
            <div className="flex flex-wrap gap-1.5">
                <Button size="sm" tone="ghost" icon={Layers} onClick={() => setAsking('levels')}>
                    {t.clothing.levels.open}
                </Button>
                <Button size="sm" tone="ghost" icon={Ruler} onClick={() => setAsking('lods')}>
                    {words.lods}
                </Button>
                {embedded.length > 0 && (
                    <Menu
                        label={words.embedded}
                        buttonClassName="inline-flex h-8 items-center gap-1.5 rounded-sm px-2.5 text-ui font-medium text-ink-2 hover:bg-hover hover:text-ink"
                        placement="below-end"
                        items={embedded.flatMap((name) => [
                            { label: words.replace(name), icon: ImagePlus, onSelect: () => pickImage(name) },
                            {
                                label: words.rename(name),
                                icon: Pencil,
                                onSelect: () => {
                                    setTexture(name);
                                    setAsking('rename');
                                },
                            },
                            {
                                label: words.remove(name),
                                icon: Trash2,
                                danger: true,
                                onSelect: () => change.mutate({ kind: 'deleteEmbedded', name }),
                            },
                        ])}
                    >
                        <Pencil size={15} aria-hidden="true" />
                        {words.embedded}
                    </Menu>
                )}
                <Button size="sm" tone="ghost" icon={ImagePlus} onClick={() => setAsking('add')}>
                    {words.add}
                </Button>
            </div>
            <input
                ref={picker}
                type="file"
                accept={IMAGES}
                aria-label={words.pickImage}
                className="sr-only"
                tabIndex={-1}
                onChange={(event) => {
                    const file = event.currentTarget.files?.[0];
                    event.currentTarget.value = '';
                    if (file !== undefined && texture !== '') {
                        image.mutate({ file, name: texture });
                    }
                }}
            />
            {(change.isPending || image.isPending) && <p className="text-meta text-ink-3">{words.working}</p>}
            {done !== undefined && !change.isPending && !image.isPending && (
                <Notice tone={done.failed.length > 0 ? 'warning' : 'success'}>
                    <span className="flex flex-col gap-1">
                        {done.models > 0 && words.done(format.bytes(done.before), format.bytes(done.after))}
                        {done.failed.map((failed) => (
                            <span key={failed.asset}>
                                <Unchanged cause={failed.cause} reason={failed.reason} />
                            </span>
                        ))}
                    </span>
                </Notice>
            )}
            {failure !== null && <Notice tone="danger">{errorMessage(t, failure)}</Notice>}
            {asking === 'lods' && (
                <LodDistances
                    onClose={() => setAsking(null)}
                    onApply={(distances) => change.mutate({ kind: 'lodDistances', distances })}
                />
            )}
            {asking === 'levels' && (
                <LevelsDialog project={project} itemIds={[itemId]} onClose={() => setAsking(null)} />
            )}
            {asking === 'rename' && (
                <NameDialog
                    title={words.renameTitle(texture)}
                    initial={texture}
                    onClose={() => setAsking(null)}
                    onApply={(to) => change.mutate({ kind: 'renameEmbedded', from: texture, to })}
                />
            )}
            {asking === 'add' && (
                <NameDialog
                    title={words.addTitle}
                    initial=""
                    onClose={() => setAsking(null)}
                    onApply={(name) => pickImage(name)}
                />
            )}
        </div>
    );
}

function LodDistances({
    onClose,
    onApply,
}: {
    onClose: () => void;
    onApply: (distances: [number, number, number, number]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.modelTools;
    const [values, setValues] = useState(['', '', '', '']);
    const numbers = values.map(Number);
    const valid =
        values.every((value) => value.trim() !== '') &&
        numbers.every((value) => Number.isFinite(value) && value >= 0);
    return (
        <Dialog
            title={words.lodsTitle}
            onClose={onClose}
            onSubmit={() => {
                if (valid) {
                    onApply([numbers[0] ?? 0, numbers[1] ?? 0, numbers[2] ?? 0, numbers[3] ?? 0]);
                    onClose();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button tone="ink" type="submit" disabled={!valid}>
                        {words.apply}
                    </Button>
                </>
            }
        >
            <div className="flex flex-col gap-3">
                <p className="text-ui text-pretty text-ink-2">{words.lodsAbout}</p>
                <div className="grid grid-cols-2 gap-3">
                    {t.clothing.panel.lodNames.map((name, index) => (
                        <label key={name} className="flex flex-col gap-1.5">
                            <span className="text-small font-medium">{name}</span>
                            <input
                                type="number"
                                inputMode="decimal"
                                min={0}
                                className={cn(inputClass, 'h-9')}
                                value={values[index] ?? ''}
                                onChange={(event) =>
                                    setValues(
                                        values.map((was, at) =>
                                            at === index ? event.currentTarget.value : was,
                                        ),
                                    )
                                }
                            />
                        </label>
                    ))}
                </div>
            </div>
        </Dialog>
    );
}

function NameDialog({
    title,
    initial,
    onClose,
    onApply,
}: {
    title: string;
    initial: string;
    onClose: () => void;
    onApply: (name: string) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.modelTools;
    const [name, setName] = useState(initial);
    const valid = /^\w+$/.test(name.trim()) && name.trim() !== initial;
    return (
        <Dialog
            title={title}
            onClose={onClose}
            onSubmit={() => {
                if (valid) {
                    onApply(name.trim());
                    onClose();
                }
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button tone="ink" type="submit" disabled={!valid}>
                        {words.apply}
                    </Button>
                </>
            }
        >
            <label className="flex flex-col gap-1.5">
                <span className="text-small font-medium">{words.name}</span>
                <input
                    className={cn(inputClass, 'font-mono')}
                    value={name}
                    onChange={(event) => setName(event.currentTarget.value)}
                />
                <span className="text-meta text-ink-3">{words.nameHint}</span>
            </label>
        </Dialog>
    );
}
