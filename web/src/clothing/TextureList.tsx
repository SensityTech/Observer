import {
    ArrowDownAZ,
    Copy,
    CopyPlus,
    Download,
    Ellipsis,
    FileDown,
    FileUp,
    GripVertical,
    MoveRight,
    Plus,
    Sparkles,
    Trash2,
    TriangleAlert,
    Upload,
} from 'lucide-react';
import { useId, useRef, useState, type DragEvent } from 'react';

import { Button } from '../components/Button';
import { Menu, type MenuItem } from '../components/Menu';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { AssetImage } from './AssetImage';

/** A texture of a garment as its list shows it: its letter comes from its place in the list. */
export type ListedTexture = {
    id: string;
    name: string;
    /** Its size and format, or why it needs a look. */
    detail: string;
    warn: boolean;
    thumb: string | null;
    /** Holds its letter with no file. */
    dummy: boolean;
};

const LETTERS = 'abcdefghijklmnopqrstuvwxyz';
/** The letter of the texture at `index`. */
export const letterOf = (index: number) => LETTERS[index] ?? '?';

const OWN = 'application/x-observer-texture';
const carriesFiles = (event: DragEvent) => event.dataTransfer.types.includes('Files');

/** Where `from` lands once moved before the item that stood at `before` (the list's end when it is the count). */
export const moveTo = (from: number, before: number) => (before > from ? before - 1 : before);

/**
 * A garment's textures in their order, which gives their letters: dragged to reorder (or Alt with
 * the arrows), removed, downloaded, given to another garment, and new files dropped below them. The
 * one shown in the preview is marked.
 */
export function TextureList({
    textures,
    shown,
    onShow,
    onMove,
    onRemove,
    onFiles,
    onDownload,
    onSaveFile,
    onReplace,
    onDuplicate,
    onOptimise,
    onTransfer,
    onHold,
    onSort,
    sortLocked = false,
    readOnly = false,
}: {
    textures: readonly ListedTexture[];
    shown: string | null;
    onShow: (id: string) => void;
    onMove: (from: number, to: number) => void;
    onRemove: (id: string) => void;
    /** Files dropped to add textures; without it, the list takes none. */
    onFiles?: (files: File[]) => void;
    onDownload?: (id: string) => void;
    /** Hands over the texture's file as it was imported. */
    onSaveFile?: (id: string) => void;
    /** Puts a `.ytd` in place of a texture's file, a held letter's included. */
    onReplace?: (id: string, files: File[]) => void;
    onDuplicate?: (id: string) => void;
    /** Opens the optimiser on one texture. */
    onOptimise?: (id: string) => void;
    /** Gives a texture to another garment, a copy or the texture itself. */
    onTransfer?: (id: string, copy: boolean) => void;
    /** Adds a held letter at the end. */
    onHold?: () => void;
    /** Orders the textures back by the letters their files came with. */
    onSort?: () => void;
    /** The numbers are frozen: the letters cannot be reordered. */
    sortLocked?: boolean;
    readOnly?: boolean;
}) {
    const { t } = useI18n();
    const words = t.clothing.textureList;
    const hint = useId();
    const list = useRef<HTMLOListElement>(null);
    const [dragged, setDragged] = useState<number | null>(null);
    const [before, setBefore] = useState<number | null>(null);
    const [filesOver, setFilesOver] = useState(false);
    const replacing = useRef<string | null>(null);
    const replaceInput = useRef<HTMLInputElement>(null);

    const end = () => {
        setDragged(null);
        setBefore(null);
    };
    const over = (event: DragEvent<HTMLLIElement>, index: number) => {
        if (dragged === null || !event.dataTransfer.types.includes(OWN)) {
            return;
        }
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        setBefore(event.clientY < box.top + box.height / 2 ? index : index + 1);
    };
    const drop = (event: DragEvent) => {
        if (dragged !== null && before !== null && event.dataTransfer.types.includes(OWN)) {
            event.preventDefault();
            const to = moveTo(dragged, before);
            if (to !== dragged) {
                onMove(dragged, to);
            }
        }
        end();
    };
    const focusRow = (index: number) =>
        requestAnimationFrame(() =>
            list.current?.querySelectorAll<HTMLElement>('[data-row]')[index]?.focus(),
        );

    return (
        <div className="flex flex-col gap-2">
            <ol ref={list} aria-describedby={readOnly ? undefined : hint} className="flex flex-col gap-0.5">
                {textures.map((texture, index) => (
                    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- the mouse drags the row; the keyboard moves it with Alt and the arrows on its button
                    <li
                        key={texture.id}
                        draggable={!readOnly}
                        onDragStart={(event) => {
                            event.dataTransfer.setData(OWN, texture.id);
                            event.dataTransfer.effectAllowed = 'move';
                            setDragged(index);
                        }}
                        onDragOver={(event) => over(event, index)}
                        onDrop={drop}
                        onDragEnd={end}
                        className={cn(
                            'relative grid grid-cols-[14px_22px_34px_minmax(0,1fr)_auto] items-center gap-2 rounded-[9px] px-1.5 py-1',
                            texture.id === shown && 'bg-accent-soft',
                            dragged === index && 'opacity-45',
                        )}
                    >
                        {before === index && dragged !== null && <DropLine top />}
                        {before === index + 1 && index === textures.length - 1 && dragged !== null && (
                            <DropLine />
                        )}
                        <GripVertical
                            size={14}
                            className={cn('text-ink-3', readOnly && 'invisible')}
                            aria-hidden="true"
                        />
                        <span
                            aria-hidden="true"
                            className={cn(
                                'grid size-5.5 place-items-center rounded-[6px] border border-line bg-surface-2 font-mono text-caption font-semibold text-ink-2',
                                texture.id === shown && 'border-transparent bg-accent text-on-accent',
                            )}
                        >
                            {letterOf(index)}
                        </span>
                        <span
                            className="size-8.5 overflow-hidden rounded-sm border border-line bg-surface-2"
                            aria-hidden="true"
                        >
                            {texture.thumb !== null && (
                                <AssetImage
                                    digest={texture.thumb}
                                    file="texture.png"
                                    size={64}
                                    className="block size-full object-cover"
                                />
                            )}
                        </span>
                        <button
                            type="button"
                            data-row=""
                            aria-pressed={texture.id === shown}
                            onClick={() => onShow(texture.id)}
                            onKeyDown={(event) => {
                                if (readOnly || !event.altKey) {
                                    return;
                                }
                                const to =
                                    event.key === 'ArrowUp'
                                        ? index - 1
                                        : event.key === 'ArrowDown'
                                          ? index + 1
                                          : null;
                                if (to !== null && to >= 0 && to < textures.length) {
                                    event.preventDefault();
                                    onMove(index, to);
                                    focusRow(to);
                                }
                            }}
                            className="flex min-w-0 flex-col items-start gap-px rounded-xs text-left outline-offset-2"
                        >
                            <span className="w-full truncate font-mono text-meta font-medium text-ink">
                                <span className="sr-only">{words.letter(letterOf(index))} </span>
                                {texture.dummy ? words.dummy : texture.name}
                            </span>
                            <span
                                className={cn(
                                    'flex items-center gap-1 text-caption text-ink-3',
                                    texture.warn && 'text-warning',
                                )}
                            >
                                {texture.warn && <TriangleAlert size={11} aria-hidden="true" />}
                                {texture.detail}
                            </span>
                        </button>
                        <span className="flex items-center">
                            <TextureMenu
                                letter={letterOf(index)}
                                items={[
                                    ...(onDownload === undefined || texture.dummy || texture.thumb === null
                                        ? []
                                        : [
                                              {
                                                  label: words.download,
                                                  icon: Download,
                                                  onSelect: () => onDownload(texture.id),
                                              },
                                          ]),
                                    ...(onSaveFile === undefined || texture.dummy || texture.thumb === null
                                        ? []
                                        : [
                                              {
                                                  label: words.saveFile,
                                                  icon: FileDown,
                                                  onSelect: () => onSaveFile(texture.id),
                                              },
                                          ]),
                                    ...(readOnly || onReplace === undefined
                                        ? []
                                        : [
                                              {
                                                  label: words.replace,
                                                  icon: FileUp,
                                                  onSelect: () => {
                                                      replacing.current = texture.id;
                                                      replaceInput.current?.click();
                                                  },
                                              },
                                          ]),
                                    ...(readOnly ||
                                    onDuplicate === undefined ||
                                    texture.dummy ||
                                    textures.length >= LETTERS.length
                                        ? []
                                        : [
                                              {
                                                  label: words.duplicate,
                                                  icon: CopyPlus,
                                                  onSelect: () => onDuplicate(texture.id),
                                              },
                                          ]),
                                    ...(readOnly || onOptimise === undefined || texture.dummy
                                        ? []
                                        : [
                                              {
                                                  label: t.clothing.optimise.openTexture,
                                                  icon: Sparkles,
                                                  onSelect: () => onOptimise(texture.id),
                                              },
                                          ]),
                                    ...(readOnly || onTransfer === undefined || texture.dummy
                                        ? []
                                        : [
                                              {
                                                  label: words.copyTo,
                                                  icon: Copy,
                                                  onSelect: () => onTransfer(texture.id, true),
                                              },
                                              {
                                                  label: words.moveTo,
                                                  icon: MoveRight,
                                                  onSelect: () => onTransfer(texture.id, false),
                                              },
                                          ]),
                                ]}
                            />
                            {!readOnly && (
                                <Button
                                    size="icon-sm"
                                    tone="ghost"
                                    icon={Trash2}
                                    aria-label={words.remove(letterOf(index))}
                                    title={words.remove(letterOf(index))}
                                    onClick={() => onRemove(texture.id)}
                                />
                            )}
                        </span>
                    </li>
                ))}
            </ol>
            {!readOnly && onReplace !== undefined && (
                <input
                    ref={replaceInput}
                    type="file"
                    accept=".ytd,.png,.jpg,.jpeg,.tga,.bmp,.tif,.tiff,.dds,.psd"
                    aria-label={words.replace}
                    className="sr-only"
                    tabIndex={-1}
                    onChange={(event) => {
                        const picked = [...(event.currentTarget.files ?? [])];
                        event.currentTarget.value = '';
                        if (replacing.current !== null && picked.length > 0) {
                            onReplace(replacing.current, picked);
                        }
                    }}
                />
            )}
            {!readOnly && (onHold !== undefined || onSort !== undefined) && (
                <div className="flex flex-wrap gap-1.5">
                    {onHold !== undefined && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={Plus}
                            title={words.holdAbout}
                            disabled={textures.length >= LETTERS.length}
                            onClick={onHold}
                        >
                            {words.hold}
                        </Button>
                    )}
                    {onSort !== undefined && textures.length > 1 && (
                        <Button
                            size="sm"
                            tone="ghost"
                            icon={ArrowDownAZ}
                            title={sortLocked ? words.sortFrozen : words.sortAbout}
                            disabled={sortLocked}
                            onClick={onSort}
                        >
                            {words.sort}
                        </Button>
                    )}
                </div>
            )}
            {!readOnly && onFiles !== undefined && (
                <>
                    {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- files dropped here; the keyboard opens the file input inside */}
                    <label
                        onDragOver={(event) => {
                            if (carriesFiles(event)) {
                                event.preventDefault();
                                setFilesOver(true);
                            }
                        }}
                        onDragLeave={() => setFilesOver(false)}
                        onDrop={(event) => {
                            if (!carriesFiles(event)) {
                                return;
                            }
                            event.preventDefault();
                            setFilesOver(false);
                            onFiles([...event.dataTransfer.files]);
                        }}
                        className={cn(
                            'flex cursor-pointer items-center gap-2.5 rounded-control border border-dashed border-line-strong px-3 py-2.5 text-small text-ink-3 focus-within:outline-2 focus-within:outline-accent',
                            filesOver && 'border-accent bg-accent-soft text-accent-ink',
                        )}
                    >
                        <Upload size={16} aria-hidden="true" />
                        <span className="min-w-0 flex-1">
                            {words.drop} <span className="font-medium text-accent-ink">{words.browse}</span>
                        </span>
                        <input
                            type="file"
                            multiple
                            accept=".ytd,.png,.jpg,.jpeg,.tga,.bmp,.tif,.tiff,.dds,.psd"
                            className="sr-only"
                            onChange={(event) => {
                                onFiles([...(event.currentTarget.files ?? [])]);
                                event.currentTarget.value = '';
                            }}
                        />
                    </label>
                    <p id={hint} className="text-meta text-ink-3">
                        {words.hint}
                    </p>
                </>
            )}
        </div>
    );
}

function TextureMenu({ letter, items }: { letter: string; items: MenuItem[] }) {
    const { t } = useI18n();
    if (items.length === 0) {
        return null;
    }
    return (
        <Menu
            label={t.clothing.textureList.more(letter)}
            buttonClassName="grid size-7 place-items-center rounded-sm text-ink-3 hover:bg-hover hover:text-ink"
            placement="below-end"
            items={items}
        >
            <Ellipsis size={16} aria-hidden="true" />
        </Menu>
    );
}

function DropLine({ top = false }: { top?: boolean }) {
    return (
        <span
            aria-hidden="true"
            className={cn(
                'absolute right-1.5 left-1.5 h-0.75 rounded-full bg-accent',
                top ? '-top-0.5' : '-bottom-0.5',
            )}
        />
    );
}
