import { Lock, X } from 'lucide-react';
import { useState, type KeyboardEvent } from 'react';

import type { LogChannelSettings } from '../api/generated/LogChannelSettings';
import type { LogRole } from '../api/generated/LogRole';
import { RETENTIONS } from '../api/logs';
import { Button } from '../components/Button';
import { inputClass } from '../components/Field';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { channelName, OBSERVER_CHANNELS } from '../logs/words';
import type { RowIds } from './Row';

/** A channel the settings can name: one of Observer's, or one a resource can write to. */
export const isChannel = (name: string) =>
    (OBSERVER_CHANNELS as readonly string[]).includes(name) || /^[a-z0-9][a-z0-9_-]{0,31}$/.test(name);

/** The channels with settings of their own: who reads each, and how long its lines stay. */
export function LogChannels({
    ids,
    channels,
    roles,
    known,
    defaultDays,
    onChange,
}: {
    ids: RowIds;
    channels: LogChannelSettings[];
    roles: LogRole[];
    /** Offered as a name is typed. */
    known: string[];
    defaultDays: number;
    onChange: (channels: LogChannelSettings[]) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.logs;
    const [typed, setTyped] = useState('');
    const [refused, setRefused] = useState(false);
    const change = (name: string, next: Partial<LogChannelSettings>) =>
        onChange(channels.map((channel) => (channel.name === name ? { ...channel, ...next } : channel)));
    const add = () => {
        const name = typed.trim().toLowerCase();
        if (name === '') {
            return;
        }
        if (!isChannel(name)) {
            setRefused(true);
            return;
        }
        setRefused(false);
        setTyped('');
        if (!channels.some((channel) => channel.name === name)) {
            onChange(
                [...channels, { name, retentionDays: null, roles: [] }].toSorted((a, b) =>
                    a.name < b.name ? -1 : 1,
                ),
            );
        }
    };
    const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
        if (event.key === 'Enter') {
            event.preventDefault();
            add();
        }
    };
    const roleName = (id: number) => roles.find((role) => role.id === id)?.name ?? words.deletedRole;
    const offered = known.filter((name) => !channels.some((channel) => channel.name === name));

    return (
        <div className="flex w-full max-w-xl min-w-0 flex-col gap-2.5">
            {channels.length === 0 ? (
                <p className="text-meta text-ink-3">{words.noChannelSettings}</p>
            ) : (
                <ul className="flex flex-col overflow-hidden rounded-box border border-line">
                    {channels.map((channel) => {
                        const label = channelName(t, channel.name);
                        const unpicked = roles.filter((role) => !channel.roles.includes(role.id));
                        return (
                            <li
                                key={channel.name}
                                className="flex flex-col gap-2 border-b border-line px-3 py-2.5 last:border-b-0"
                            >
                                <div className="flex items-center gap-2">
                                    <span className="mr-auto truncate font-mono text-ui font-medium text-ink">
                                        {label}
                                    </span>
                                    <button
                                        type="button"
                                        className="inline-flex size-7 items-center justify-center rounded-control text-ink-3 hover:bg-hover hover:text-ink max-md:size-9"
                                        aria-label={words.forgetChannel(label)}
                                        onClick={() =>
                                            onChange(channels.filter((kept) => kept.name !== channel.name))
                                        }
                                    >
                                        <X size={14} strokeWidth={2} aria-hidden="true" />
                                    </button>
                                </div>
                                <div className="flex flex-wrap items-center gap-2">
                                    <select
                                        aria-label={words.keepFor(label)}
                                        className={cn(inputClass, 'h-8 w-auto pr-8 text-small max-md:w-full')}
                                        value={channel.retentionDays ?? ''}
                                        onChange={(event) =>
                                            change(channel.name, {
                                                retentionDays:
                                                    event.target.value === ''
                                                        ? null
                                                        : Number(event.target.value),
                                            })
                                        }
                                    >
                                        <option value="">{words.defaultDays(defaultDays)}</option>
                                        {RETENTIONS.map((days) => (
                                            <option key={days} value={days}>
                                                {words.keptDays(days)}
                                            </option>
                                        ))}
                                    </select>
                                    {channel.roles.length === 0 ? (
                                        <span className="text-meta text-ink-3">{words.everyReader}</span>
                                    ) : (
                                        <ul
                                            className="flex flex-wrap items-center gap-1.5"
                                            aria-label={words.readers(label)}
                                        >
                                            <li aria-hidden="true" className="text-ink-3">
                                                <Lock size={12} strokeWidth={2} />
                                            </li>
                                            {channel.roles.map((id) => (
                                                <li
                                                    key={String(id)}
                                                    className="inline-flex h-7 items-center gap-1 rounded-pill border border-line bg-surface-2 pr-1 pl-2.5 text-small font-medium text-ink"
                                                >
                                                    {roleName(id)}
                                                    <button
                                                        type="button"
                                                        className="inline-flex size-5 items-center justify-center rounded-full text-ink-3 hover:bg-hover hover:text-ink max-md:size-8"
                                                        aria-label={words.removeRole(roleName(id), label)}
                                                        onClick={() =>
                                                            change(channel.name, {
                                                                roles: channel.roles.filter(
                                                                    (kept) => kept !== id,
                                                                ),
                                                            })
                                                        }
                                                    >
                                                        <X size={12} strokeWidth={2} aria-hidden="true" />
                                                    </button>
                                                </li>
                                            ))}
                                        </ul>
                                    )}
                                    {unpicked.length > 0 && (
                                        <select
                                            aria-label={words.addRole(label)}
                                            className={cn(
                                                inputClass,
                                                'h-8 w-auto pr-8 text-small max-md:w-full',
                                            )}
                                            value=""
                                            onChange={(event) => {
                                                const id = Number(event.target.value);
                                                change(channel.name, {
                                                    roles: [...channel.roles, id].toSorted((a, b) => a - b),
                                                });
                                            }}
                                        >
                                            <option value="" disabled>
                                                {words.addRolePlaceholder}
                                            </option>
                                            {unpicked.map((role) => (
                                                <option key={String(role.id)} value={String(role.id)}>
                                                    {role.name}
                                                </option>
                                            ))}
                                        </select>
                                    )}
                                </div>
                            </li>
                        );
                    })}
                </ul>
            )}
            {roles.length === 0 && <p className="text-meta text-ink-3">{words.noRoles}</p>}
            <div className="flex gap-2">
                <input
                    id={ids.control}
                    className={cn(inputClass, 'font-mono text-ui', refused && 'border-danger')}
                    aria-describedby={refused ? `${ids.about} ${ids.control}-refused` : ids.about}
                    aria-invalid={refused || undefined}
                    placeholder={words.addChannelPlaceholder}
                    list={`${ids.control}-known`}
                    maxLength={32}
                    autoComplete="off"
                    spellCheck={false}
                    value={typed}
                    onChange={(event) => {
                        setTyped(event.target.value);
                        setRefused(false);
                    }}
                    onKeyDown={onKey}
                />
                <datalist id={`${ids.control}-known`}>
                    {offered.map((name) => (
                        <option key={name} value={name}>
                            {channelName(t, name)}
                        </option>
                    ))}
                </datalist>
                <Button type="button" tone="secondary" aria-label={words.addChannel} onClick={add}>
                    {words.add}
                </Button>
            </div>
            {refused && (
                <p id={`${ids.control}-refused`} className="text-meta text-danger-ink">
                    {words.invalidChannel}
                </p>
            )}
        </div>
    );
}
