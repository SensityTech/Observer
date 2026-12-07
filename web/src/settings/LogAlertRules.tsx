import { Bell, ListChecks, Pencil, Plus, X } from 'lucide-react';
import { useState } from 'react';

import type { LogAlertRule } from '../api/generated/LogAlertRule';
import { Button } from '../components/Button';
import { CheckRow } from '../components/CheckRow';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { TextField } from '../components/Field';
import { SelectField } from '../components/SelectField';
import { Switch } from '../components/Switch';
import { useI18n } from '../i18n/I18nProvider';
import { LEVELS, MAX_SEARCH, type LevelFilter } from '../logs/search';
import { channelName } from '../logs/words';
import { isChannel } from './LogChannels';
import type { RowIds } from './Row';

/** The most rules the API keeps, and the longest name. */
const MAX_RULES = 50;
const MAX_NAME = 64;

/** The words of a search as the API splits them: a rule with none, no channel and no level is refused. */
const hasWords = (search: string) => search.split(/[^\p{L}\p{N}]+/u).some((word) => word !== '');

type Asking = { rule: LogAlertRule | null };

/** The rules that read each line as it comes, and tell the staff or note a finding when one matches. */
export function LogAlertRules({
    ids,
    rules,
    known,
    onChange,
}: {
    ids: RowIds;
    rules: LogAlertRule[];
    /** Offered as channels are typed. */
    known: string[];
    onChange: (rules: LogAlertRule[]) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.logs.alerts;
    const [asking, setAsking] = useState<Asking | null>(null);
    const save = (rule: LogAlertRule) => {
        const kept = rules.filter((each) => each.id !== rule.id);
        onChange([...kept, rule].toSorted((a, b) => a.id - b.id));
        setAsking(null);
    };
    const nextId = rules.reduce((highest, rule) => Math.max(highest, rule.id), 0) + 1;

    return (
        <div className="flex w-full max-w-xl min-w-0 flex-col gap-2.5" aria-describedby={ids.about}>
            {rules.length === 0 ? (
                <p className="text-meta text-ink-3">{words.none}</p>
            ) : (
                <ul className="flex flex-col overflow-hidden rounded-box border border-line">
                    {rules.map((rule) => (
                        <li
                            key={rule.id}
                            className="flex items-start gap-3 border-b border-line px-3 py-2.5 last:border-b-0"
                        >
                            <Switch
                                checked={rule.enabled}
                                aria-label={words.enabled(rule.name)}
                                onChange={(event) =>
                                    onChange(
                                        rules.map((each) =>
                                            each.id === rule.id
                                                ? { ...each, enabled: event.target.checked }
                                                : each,
                                        ),
                                    )
                                }
                            />
                            <div className="flex min-w-0 flex-1 flex-col gap-1">
                                <span className="truncate text-ui font-medium text-ink">{rule.name}</span>
                                <span className="flex flex-wrap items-center gap-1.5 text-meta text-ink-3">
                                    <span>
                                        {rule.channels.length === 0
                                            ? words.everyChannel
                                            : rule.channels.map((name) => channelName(t, name)).join(', ')}
                                    </span>
                                    {rule.search !== '' && <span>· “{rule.search}”</span>}
                                    {rule.level !== null && <span>· {words.atLeast[rule.level]}</span>}
                                    {rule.notify && (
                                        <Chip icon={Bell} tone="neutral">
                                            {words.notifies}
                                        </Chip>
                                    )}
                                    {rule.finding && (
                                        <Chip icon={ListChecks} tone="neutral">
                                            {words.notes}
                                        </Chip>
                                    )}
                                </span>
                            </div>
                            <span className="flex">
                                <button
                                    type="button"
                                    className="inline-flex size-7 items-center justify-center rounded-control text-ink-3 hover:bg-hover hover:text-ink max-md:size-9"
                                    aria-label={words.edit(rule.name)}
                                    onClick={() => setAsking({ rule })}
                                >
                                    <Pencil size={14} strokeWidth={1.5} aria-hidden="true" />
                                </button>
                                <button
                                    type="button"
                                    className="inline-flex size-7 items-center justify-center rounded-control text-ink-3 hover:bg-hover hover:text-ink max-md:size-9"
                                    aria-label={words.remove(rule.name)}
                                    onClick={() => onChange(rules.filter((each) => each.id !== rule.id))}
                                >
                                    <X size={14} strokeWidth={1.5} aria-hidden="true" />
                                </button>
                            </span>
                        </li>
                    ))}
                </ul>
            )}
            <Button
                type="button"
                tone="secondary"
                icon={Plus}
                className="self-start"
                disabled={rules.length >= MAX_RULES}
                onClick={() => setAsking({ rule: null })}
            >
                {words.add}
            </Button>
            {asking !== null && (
                <RuleDialog
                    rule={asking.rule}
                    id={asking.rule?.id ?? nextId}
                    known={known}
                    onClose={() => setAsking(null)}
                    onSave={save}
                />
            )}
        </div>
    );
}

/** A rule's name, what it reads and what it does. What it saves joins the draft the save bar keeps. */
function RuleDialog({
    rule,
    id,
    known,
    onClose,
    onSave,
}: {
    rule: LogAlertRule | null;
    id: number;
    known: string[];
    onClose: () => void;
    onSave: (rule: LogAlertRule) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.logs.alerts;
    const [name, setName] = useState(rule?.name ?? '');
    const [channels, setChannels] = useState(rule?.channels.join(' ') ?? '');
    const [search, setSearch] = useState(rule?.search ?? '');
    const [level, setLevel] = useState<'any' | LevelFilter>(
        rule?.level === 'warning' || rule?.level === 'error' ? rule.level : 'any',
    );
    const [notify, setNotify] = useState(rule?.notify ?? true);
    const [finding, setFinding] = useState(rule?.finding ?? false);
    const [tried, setTried] = useState(false);

    const named = name.trim();
    const listed = channels
        .toLowerCase()
        .split(/[\s,]+/)
        .filter((channel) => channel !== '');
    const nameWrong = named === '' || [...named].length > MAX_NAME;
    const channelWrong = listed.find((channel) => !isChannel(channel));
    const narrowsNothing = listed.length === 0 && !hasWords(search) && level === 'any';
    const doesNothing = !notify && !finding;
    const wrong = nameWrong || channelWrong !== undefined || narrowsNothing || doesNothing;

    return (
        <Dialog
            title={rule === null ? words.addTitle : words.editTitle}
            onClose={onClose}
            closeOnBackdrop={name === (rule?.name ?? '')}
            onSubmit={() => {
                setTried(true);
                if (wrong) {
                    return;
                }
                onSave({
                    id,
                    name: named,
                    enabled: rule?.enabled ?? true,
                    channels: [...new Set(listed)].toSorted(),
                    search: search.trim(),
                    level: level === 'any' ? null : level,
                    notify,
                    finding,
                });
            }}
            footer={
                <>
                    <Button tone="ghost" onClick={onClose}>
                        {t.common.cancel}
                    </Button>
                    <Button type="submit" tone="ink">
                        {rule === null ? words.submitAdd : words.submitEdit}
                    </Button>
                </>
            }
        >
            <TextField
                label={words.name}
                value={name}
                maxLength={MAX_NAME}
                error={tried && nameWrong ? words.nameMissing : undefined}
                onChange={(event) => setName(event.target.value)}
            />
            <TextField
                label={words.channels}
                hint={words.channelsHint}
                inputClassName="font-mono"
                value={channels}
                list="log-alert-channels"
                autoComplete="off"
                spellCheck={false}
                error={tried && channelWrong !== undefined ? words.channelWrong(channelWrong) : undefined}
                onChange={(event) => setChannels(event.target.value)}
            />
            <datalist id="log-alert-channels">
                {known.map((channel) => (
                    <option key={channel} value={channel}>
                        {channelName(t, channel)}
                    </option>
                ))}
            </datalist>
            <TextField
                label={words.search}
                hint={words.searchHint}
                value={search}
                maxLength={MAX_SEARCH}
                onChange={(event) => setSearch(event.target.value)}
            />
            <SelectField
                label={t.logs.level}
                value={level}
                choices={(['any', ...LEVELS] as const).map((choice) => ({
                    value: choice,
                    label: t.logs.levelChoices[choice],
                }))}
                onChange={setLevel}
            />
            {tried && narrowsNothing && <p className="text-small text-danger-ink">{words.narrowsNothing}</p>}
            <div className="flex flex-col">
                <CheckRow
                    label={words.notify}
                    description={words.notifyAbout}
                    checked={notify}
                    onChange={setNotify}
                />
                <CheckRow
                    label={words.finding}
                    description={words.findingAbout}
                    checked={finding}
                    onChange={setFinding}
                />
            </div>
            {tried && doesNothing && <p className="text-small text-danger-ink">{words.doesNothing}</p>}
        </Dialog>
    );
}
