import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Sparkles } from 'lucide-react';
import { useState } from 'react';

import { clothingProjectQuery, optimiseTextures } from '../api/clothing';
import type { TextureCompression } from '../api/generated/clothing/TextureCompression';
import type { TextureOptimise } from '../api/generated/clothing/TextureOptimise';
import type { TexturesOptimised } from '../api/generated/clothing/TexturesOptimised';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { Dialog } from '../components/Dialog';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { Unchanged } from './Unchanged';

const COMPRESSIONS = ['automatic', 'keep', 'bc1', 'bc3'] as const satisfies readonly TextureCompression[];
const SIZES = [null, 4096, 2048, 1024, 512] as const;
const SWITCHES = ['powerOfTwo', 'mipmaps', 'halve'] as const;

/** Every texture of the garments. */
const EVERY: readonly string[] = [];

const DEFAULTS: TextureOptimise = {
    compression: 'automatic',
    mipmaps: true,
    powerOfTwo: true,
    maxSize: 2048,
    halve: false,
};

/**
 * Vestium's texture optimiser on some garments, or on some of their textures: what it does is
 * chosen first, then the bytes saved and the textures it could not remake are told.
 */
export function OptimiseDialog({
    project,
    itemIds,
    textureIds = EVERY,
    onClose,
}: {
    project: string;
    itemIds: readonly string[];
    textureIds?: readonly string[];
    onClose: () => void;
}) {
    const { t, format } = useI18n();
    const words = t.clothing.optimise;
    const client = useQueryClient();
    const [options, setOptions] = useState<TextureOptimise>(DEFAULTS);
    const [done, setDone] = useState<TexturesOptimised | null>(null);
    const run = useMutation({
        mutationFn: () =>
            optimiseTextures(project, { itemIds: [...itemIds], textureIds: [...textureIds], options }),
        onSuccess: (result) => {
            client.setQueryData(clothingProjectQuery(project).queryKey, result.view);
            setDone(result);
        },
    });
    const labelOf = (id: string) =>
        client
            .getQueryData(clothingProjectQuery(project).queryKey)
            ?.project.items.find((item) => item.id === id)?.label ?? id;

    return (
        <Dialog
            title={
                textureIds.length > 0 ? words.titleTextures(textureIds.length) : words.title(itemIds.length)
            }
            onClose={onClose}
            footer={
                done === null ? (
                    <>
                        <Button tone="ghost" onClick={onClose}>
                            {t.common.cancel}
                        </Button>
                        <Button
                            tone="ink"
                            icon={Sparkles}
                            pending={run.isPending}
                            onClick={() => run.mutate()}
                        >
                            {words.run}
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
                        <span className="text-ui font-medium">{words.compression}</span>
                        <Segmented
                            label={words.compression}
                            choices={COMPRESSIONS}
                            value={options.compression}
                            words={words.compressions}
                            onChange={(compression) => setOptions({ ...options, compression })}
                        />
                    </div>
                    <label className="flex flex-col gap-1.5">
                        <span className="text-ui font-medium">{words.maxSize}</span>
                        <select
                            className={cn(inputClass, 'max-w-60')}
                            value={options.maxSize ?? ''}
                            onChange={(event) =>
                                setOptions({
                                    ...options,
                                    maxSize:
                                        event.currentTarget.value === ''
                                            ? null
                                            : Number(event.currentTarget.value),
                                })
                            }
                        >
                            {SIZES.map((size) => (
                                <option key={size ?? 'none'} value={size ?? ''}>
                                    {size === null ? words.noCap : words.side(size)}
                                </option>
                            ))}
                        </select>
                    </label>
                    <ul className="flex flex-col gap-2.5">
                        {SWITCHES.map((key) => (
                            <li key={key} className="flex items-start gap-2.5">
                                <Checkbox
                                    id={`clothing-optimise-${key}`}
                                    checked={options[key]}
                                    onChange={(event) =>
                                        setOptions({ ...options, [key]: event.currentTarget.checked })
                                    }
                                />
                                <label htmlFor={`clothing-optimise-${key}`} className="flex flex-col gap-0.5">
                                    <span className="text-ui font-medium">{words.switches[key].title}</span>
                                    <span className="text-small text-ink-3">{words.switches[key].about}</span>
                                </label>
                            </li>
                        ))}
                    </ul>
                    {run.isError && <Notice tone="danger">{errorMessage(t, run.error)}</Notice>}
                </div>
            ) : (
                <div className="flex flex-col gap-3">
                    <p className="text-body text-ink">
                        {words.done(done.optimised, format.bytes(done.before), format.bytes(done.after))}
                    </p>
                    {done.failed.length > 0 && (
                        <Notice tone="warning">
                            <span className="flex flex-col gap-1">
                                {words.failed(done.failed.length)}
                                <ul className="list-disc pl-5">
                                    {done.failed.slice(0, 8).map((failure) => (
                                        <li key={`${failure.itemId}-${failure.textureId}`}>
                                            {labelOf(failure.itemId)}:{' '}
                                            <Unchanged cause={failure.cause} reason={failure.reason} />
                                        </li>
                                    ))}
                                </ul>
                            </span>
                        </Notice>
                    )}
                    <p className="text-meta text-ink-3">{words.undo}</p>
                </div>
            )}
        </Dialog>
    );
}
