import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Trash2, Upload } from 'lucide-react';
import { useContext, useRef } from 'react';

import { attachEnhanced, clothingProjectQuery } from '../api/clothing';
import type { ClothingTarget } from '../api/generated/clothing/ClothingTarget';
import type { Edit } from '../api/generated/clothing/Edit';
import type { Item } from '../api/generated/clothing/Item';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { AssetsProject } from './AssetImage';
import { letterOf } from './TextureList';
import { send } from './upload';

/**
 * A garment's Gen9 files, which FiveM for GTAV Enhanced streams from `stream_enhanced/`: sent as an
 * upload laid out for Enhanced, and taken off again. A texture without its own is converted from
 * the Legacy one; a model is not.
 */
export function EnhancedFilesSection({
    item,
    target,
    readOnly,
    onEdit,
}: {
    item: Item;
    target: ClothingTarget;
    readOnly: boolean;
    onEdit: (edits: Edit[]) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.enhancedFiles;
    const project = useContext(AssetsProject);
    const client = useQueryClient();
    const input = useRef<HTMLInputElement>(null);
    const attach = useMutation({
        mutationFn: async (files: File[]) => {
            const upload = await send(
                files.map((file) => ({ file, path: file.name })),
                () => {},
            );
            return attachEnhanced(project ?? '', item.id, upload);
        },
        onSuccess: (view) => client.setQueryData(clothingProjectQuery(view.project.id).queryKey, view),
    });
    const files = item.enhanced;
    if (target === 'legacy' && files === null) {
        return null;
    }

    return (
        <section className="mt-3 flex flex-col gap-2.5 border-t border-line px-4.5 py-3.5">
            <h3 className="flex items-center gap-2 text-ui font-semibold">{words.title}</h3>
            {files === null ? (
                <p className="text-meta text-pretty text-ink-3">{words.none}</p>
            ) : (
                <dl className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3 gap-y-1.5 text-ui max-md:grid-cols-1">
                    <dt className="text-small text-ink-3">{words.model}</dt>
                    <dd
                        className={
                            files.asset === null
                                ? 'text-small text-warning'
                                : 'font-mono text-caption text-ink-2'
                        }
                    >
                        {files.asset === null ? words.noModel : files.asset.slice(0, 12)}
                    </dd>
                    <dt className="text-small text-ink-3">{words.firstPerson}</dt>
                    <dd
                        className={
                            files.firstPerson === null
                                ? 'text-small text-ink-3'
                                : 'font-mono text-caption text-ink-2'
                        }
                    >
                        {files.firstPerson === null ? t.clothing.panel.none : files.firstPerson.slice(0, 12)}
                    </dd>
                    {files.alternates.length > 0 && (
                        <>
                            <dt className="text-small text-ink-3">{words.alternates}</dt>
                            <dd className="text-small text-ink-2">
                                {t.clothing.count(files.alternates.length)}
                            </dd>
                        </>
                    )}
                    <dt className="text-small text-ink-3">{words.textures}</dt>
                    <dd className="flex flex-wrap gap-1">
                        {item.textures.map((texture, index) => {
                            const own = files.textures[index] != null;
                            return (
                                <span
                                    key={texture.id}
                                    title={
                                        own ? words.own(letterOf(index)) : words.converted(letterOf(index))
                                    }
                                    className={
                                        own
                                            ? 'grid size-5.5 place-items-center rounded-[6px] bg-accent font-mono text-caption font-semibold text-on-accent'
                                            : 'grid size-5.5 place-items-center rounded-[6px] border border-dashed border-line-strong font-mono text-caption text-ink-3'
                                    }
                                >
                                    <span className="sr-only">
                                        {own ? words.own(letterOf(index)) : words.converted(letterOf(index))}
                                    </span>
                                    <span aria-hidden="true">{letterOf(index)}</span>
                                </span>
                            );
                        })}
                    </dd>
                </dl>
            )}
            {!readOnly && (
                <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                        size="sm"
                        icon={Upload}
                        pending={attach.isPending}
                        onClick={() => input.current?.click()}
                    >
                        {files === null ? words.attach : words.replace}
                    </Button>
                    {files !== null && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={Trash2}
                            className="text-danger-ink"
                            onClick={() => onEdit([{ kind: 'clearEnhanced', itemId: item.id }])}
                        >
                            {words.remove}
                        </Button>
                    )}
                    <input
                        ref={input}
                        type="file"
                        multiple
                        accept=".ydd,.ytd"
                        aria-label={words.attach}
                        className="sr-only"
                        tabIndex={-1}
                        onChange={(event) => {
                            const picked = [...(event.currentTarget.files ?? [])];
                            event.currentTarget.value = '';
                            if (picked.length > 0) {
                                attach.mutate(picked);
                            }
                        }}
                    />
                </div>
            )}
            {attach.isError && <Notice tone="danger">{errorMessage(t, attach.error)}</Notice>}
        </section>
    );
}
