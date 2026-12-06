import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleCheck, OctagonAlert, Plus, Save, Trash2 } from 'lucide-react';
import { useRef, useState } from 'react';

import { clothingFormatsQuery, clothingProjectQuery, editClothing, previewFormat } from '../api/clothing';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { FormatLanguage } from '../api/generated/clothing/FormatLanguage';
import type { OutputFormat } from '../api/generated/clothing/OutputFormat';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { inputClass } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { Switch } from '../components/Switch';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useDebounced } from '../lib/useDebounced';

const LANGUAGES = ['lua', 'json', 'text'] as const satisfies readonly FormatLanguage[];

/** What a template reads, as the engine hands it: names to copy into a format. */
const VARIABLES = [
    'resource',
    'packs',
    'genders[].gender',
    'genders[].collection',
    'genders[].components[].slot',
    'genders[].components[].drawables[].index',
    'genders[].components[].drawables[].kind',
    'genders[].props[]',
    'hidden[].sex_enum',
    'hidden[].collections[].lua_key',
    'hidden[].collections[].branches[].slots[].indices[].index',
    'dump_json',
];

/**
 * The files the build renders from the resource's plan for the server's scripts: a template on the
 * left, what it gives for the resource as it stands on the right, checked as it is typed.
 */
export function FormatsView({ view, manage }: { view: ClothingProjectView; manage: boolean }) {
    const { t } = useI18n();
    const words = t.clothing.formats;
    const id = view.project.id;
    const formats = useQuery(clothingFormatsQuery(id));
    const [picked, setPicked] = useState<string | null>(null);
    const [fresh, setFresh] = useState<OutputFormat | null>(null);

    if (formats.isPending) {
        return <div className="skeleton h-80 rounded-card" aria-busy="true" />;
    }
    if (formats.isError) {
        return <Notice tone="danger">{errorMessage(t, formats.error)}</Notice>;
    }
    const list = fresh === null ? formats.data : [...formats.data, fresh];
    const current = list.find((format) => format.name === picked) ?? list[0] ?? null;

    return (
        <div className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
                {list.length > 0 && current !== null && (
                    <Segmented
                        label={words.which}
                        choices={list.map((format) => format.name)}
                        value={current.name}
                        words={Object.fromEntries(list.map((format) => [format.name, format.file]))}
                        onChange={setPicked}
                    />
                )}
                {manage && fresh === null && (
                    <Button
                        size="sm"
                        icon={Plus}
                        onClick={() => {
                            const name = words.newName(list.length + 1);
                            setFresh({
                                name,
                                file: `${name}.lua`,
                                language: 'lua',
                                template: '',
                                enabled: true,
                            });
                            setPicked(name);
                        }}
                    >
                        {words.create}
                    </Button>
                )}
            </div>
            {current === null ? (
                <p className="card px-5 py-10 text-center text-body text-ink-2">{words.none}</p>
            ) : (
                <FormatEditor
                    key={current.name}
                    view={view}
                    format={current}
                    unsaved={fresh?.name === current.name}
                    manage={manage}
                    onSaved={(name) => {
                        setFresh(null);
                        setPicked(name);
                    }}
                    onRemoved={() => {
                        setFresh(null);
                        setPicked(null);
                    }}
                />
            )}
            <section className="card flex flex-col gap-2.5 p-4.5">
                <h2 className="text-ui font-semibold">{words.reads}</h2>
                <div className="flex flex-wrap gap-1.5">
                    {VARIABLES.map((variable) => (
                        <code
                            key={variable}
                            className="code-inline max-w-full whitespace-normal [overflow-wrap:anywhere]"
                        >
                            {variable}
                        </code>
                    ))}
                </div>
                <p className="text-meta text-ink-3">{words.readsAbout}</p>
            </section>
        </div>
    );
}

function FormatEditor({
    view,
    format,
    unsaved,
    manage,
    onSaved,
    onRemoved,
}: {
    view: ClothingProjectView;
    format: OutputFormat;
    unsaved: boolean;
    manage: boolean;
    onSaved: (name: string) => void;
    onRemoved: () => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.formats;
    const client = useQueryClient();
    const id = view.project.id;
    const [draft, setDraft] = useState(format);
    const typed = useDebounced(draft, 400);
    const changed = unsaved || JSON.stringify(draft) !== JSON.stringify(format);
    const preview = useQuery({
        queryKey: ['clothing', 'project', id, 'formats', 'preview', view.revision, typed],
        queryFn: () => previewFormat(id, typed),
    });
    const save = useMutation({
        mutationFn: (edit: 'set' | 'remove') =>
            editClothing(id, view.revision, [
                edit === 'set'
                    ? { kind: 'setFormat', format: draft }
                    : { kind: 'removeFormat', name: format.name },
            ]),
        onSuccess: (next, edit) => {
            client.setQueryData(clothingProjectQuery(id).queryKey, next);
            void client.invalidateQueries({ queryKey: clothingFormatsQuery(id).queryKey });
            if (edit === 'set') {
                onSaved(draft.name);
            } else {
                onRemoved();
            }
        },
    });
    const result = preview.data;
    const wrong = result?.error?.line ?? 0;

    return (
        <div className="flex flex-col gap-4">
            <section className="card grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto_auto] items-end gap-x-4 gap-y-3 p-4.5 max-lg:grid-cols-2 max-md:grid-cols-1">
                <label className="flex min-w-0 flex-col gap-1.5">
                    <span className="text-ui font-medium">{words.name}</span>
                    <input
                        className={cn(inputClass, 'h-8 text-ui')}
                        value={draft.name}
                        readOnly={!manage || !unsaved}
                        onChange={(event) => setDraft({ ...draft, name: event.currentTarget.value })}
                    />
                </label>
                <label className="flex min-w-0 flex-col gap-1.5">
                    <span className="text-ui font-medium">{words.file}</span>
                    <input
                        className={cn(inputClass, 'h-8 font-mono text-small')}
                        value={draft.file}
                        readOnly={!manage}
                        onChange={(event) => setDraft({ ...draft, file: event.currentTarget.value })}
                    />
                </label>
                <div className="flex flex-col gap-1.5">
                    <span className="text-ui font-medium">{words.checkedAs}</span>
                    <Segmented
                        label={words.checkedAs}
                        choices={LANGUAGES}
                        value={draft.language}
                        words={words.languages}
                        onChange={(language) => manage && setDraft({ ...draft, language })}
                    />
                </div>
                <label className="flex items-center gap-2.5 pb-1.5 text-ui">
                    <Switch
                        checked={draft.enabled}
                        disabled={!manage}
                        onChange={(event) => setDraft({ ...draft, enabled: event.currentTarget.checked })}
                    />
                    {words.written}
                </label>
            </section>

            <div className="grid grid-cols-2 items-start gap-3 max-xl:grid-cols-1">
                <section className="card overflow-hidden">
                    <div className="flex items-center gap-2 border-b border-line px-3.5 py-2.5">
                        <h2 className="text-ui font-semibold">{words.template}</h2>
                        <span className="text-meta text-ink-3">minijinja</span>
                    </div>
                    <Lines
                        label={words.template}
                        text={draft.template}
                        wrong={wrong}
                        readOnly={!manage}
                        onChange={(template) => setDraft({ ...draft, template })}
                    />
                </section>
                <section className="card overflow-hidden">
                    <div className="flex flex-wrap items-center gap-2 border-b border-line px-3.5 py-2.5">
                        <h2 className="text-ui font-semibold">{words.preview}</h2>
                        <span className="text-meta text-ink-3">{words.from(view.revision)}</span>
                        <span className="flex-1" />
                        {result !== undefined &&
                            (result.valid ? (
                                <Chip tone="success" icon={CircleCheck}>
                                    {words.valid(words.languages[typed.language])}
                                </Chip>
                            ) : (
                                <Chip tone="danger" icon={OctagonAlert}>
                                    {words.invalid(words.languages[typed.language], result.error?.line ?? 0)}
                                </Chip>
                            ))}
                    </div>
                    {preview.isError ? (
                        <div className="p-3">
                            <Notice tone="danger">{errorMessage(t, preview.error)}</Notice>
                        </div>
                    ) : (
                        <pre
                            className={cn(
                                'max-h-[32rem] min-h-40 overflow-auto bg-console px-3.5 py-3 font-mono text-meta leading-relaxed text-term-fg',
                                preview.isFetching && 'opacity-60',
                            )}
                        >
                            {result?.output ?? ''}
                        </pre>
                    )}
                    {result?.error != null && (
                        <div className="border-t border-line p-3">
                            <Notice tone="danger">
                                {words.problem(result.error.line, result.error.message)}
                            </Notice>
                        </div>
                    )}
                </section>
            </div>

            {save.isError && <Notice tone="danger">{errorMessage(t, save.error)}</Notice>}
            {manage && (
                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        tone="ink"
                        icon={Save}
                        disabled={!changed || draft.name.trim() === '' || draft.file.trim() === ''}
                        pending={save.isPending && save.variables === 'set'}
                        onClick={() => save.mutate('set')}
                    >
                        {words.save}
                    </Button>
                    {changed && !unsaved && (
                        <Button tone="ghost" onClick={() => setDraft(format)}>
                            {words.revert}
                        </Button>
                    )}
                    <span className="flex-1" />
                    {!unsaved && (
                        <Button
                            tone="ghost"
                            icon={Trash2}
                            className="text-danger-ink"
                            pending={save.isPending && save.variables === 'remove'}
                            onClick={() => save.mutate('remove')}
                        >
                            {words.remove}
                        </Button>
                    )}
                </div>
            )}
            <p className="text-meta text-ink-3">{words.about}</p>
        </div>
    );
}

/** A template as a plain text field beside its line numbers, the line the engine refused marked. */
function Lines({
    label,
    text,
    wrong,
    readOnly,
    onChange,
}: {
    label: string;
    text: string;
    wrong: number;
    readOnly: boolean;
    onChange: (text: string) => void;
}) {
    const gutter = useRef<HTMLDivElement>(null);
    const count = Math.max(1, text.split('\n').length);
    return (
        <div className="grid max-h-[32rem] min-h-40 grid-cols-[3rem_minmax(0,1fr)] bg-console font-mono text-meta leading-relaxed">
            <div
                ref={gutter}
                aria-hidden="true"
                className="overflow-hidden border-r border-line py-3 pr-2 text-right text-term-dim select-none"
            >
                {Array.from({ length: count }, (_, index) => (
                    // oxlint-disable-next-line react/no-array-index-key -- a line is its number
                    <div key={index} className={cn(index + 1 === wrong && 'bg-diff-del-bg text-term-red')}>
                        {index + 1}
                    </div>
                ))}
            </div>
            <textarea
                aria-label={label}
                spellCheck={false}
                value={text}
                readOnly={readOnly}
                wrap="off"
                onScroll={(event) => {
                    if (gutter.current !== null) {
                        gutter.current.scrollTop = event.currentTarget.scrollTop;
                    }
                }}
                onChange={(event) => onChange(event.currentTarget.value)}
                className="min-h-40 resize-y overflow-auto bg-transparent px-3 py-3 text-term-fg outline-none focus-visible:bg-hover"
            />
        </div>
    );
}
