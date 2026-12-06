import { Hash, List, Lock } from 'lucide-react';
import type { ReactNode } from 'react';

import type { LogChannel } from '../api/generated/LogChannel';
import { SelectField } from '../components/SelectField';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { channelName } from './words';

type Props = {
    channels: LogChannel[];
    /** null for every channel. */
    current: string | null;
    /** Lines that came while their channel was not shown, by channel. */
    unseen: Record<string, number>;
    onPick: (channel: string | null) => void;
};

const ALL = '';

/** Observer's channels, then the resources', each with its count or the lines it has to show. */
export function ChannelList({ channels, current, unseen, onPick }: Props) {
    const { t } = useI18n();
    const observer = channels.filter((channel) => channel.observer);
    const resources = channels.filter((channel) => !channel.observer);
    const unseenElsewhere = Object.entries(unseen)
        .filter(([name]) => name !== current)
        .reduce((sum, [, value]) => sum + value, 0);
    return (
        <nav
            aria-label={t.logs.channels}
            className="card sticky top-5 flex max-h-[calc(100dvh-2.5rem)] flex-col gap-px overflow-y-auto p-2 max-md:hidden"
        >
            <Entry
                icon={<List size={15} strokeWidth={1.75} aria-hidden="true" />}
                name={t.logs.allChannels}
                on={current === null}
                badge={current === null ? 0 : unseenElsewhere}
                onPick={() => onPick(null)}
            />
            <Group
                title={t.logs.observerGroup}
                channels={observer}
                current={current}
                unseen={unseen}
                onPick={onPick}
            />
            {resources.length > 0 && (
                <Group
                    title={t.logs.resourcesGroup}
                    channels={resources}
                    current={current}
                    unseen={unseen}
                    onPick={onPick}
                />
            )}
        </nav>
    );
}

/** The same choice as one field, on a phone. */
export function ChannelSelect({ channels, current, onPick }: Omit<Props, 'unseen'>) {
    const { t, format } = useI18n();
    const choices = [
        { value: ALL, label: t.logs.allChannels },
        ...channels.map((channel) => ({
            value: channel.name,
            label: `${channelName(t, channel.name)} · ${format.number(channel.lines)}`,
        })),
    ];
    return (
        <SelectField
            label={t.logs.channel}
            className="md:hidden"
            value={current ?? ALL}
            choices={choices}
            narrowed={current !== null}
            onChange={(value) => onPick(value === ALL ? null : value)}
        />
    );
}

function Group({
    title,
    channels,
    current,
    unseen,
    onPick,
}: Omit<Props, 'channels'> & { title: string; channels: LogChannel[] }) {
    const { t } = useI18n();
    return (
        <>
            <p className="px-2.5 pt-2.5 pb-1 text-eyebrow font-semibold tracking-[.04em] text-ink-3 uppercase">
                {title}
            </p>
            {channels.map((channel) => (
                <Entry
                    key={channel.name}
                    icon={
                        channel.observer ? (
                            <span aria-hidden="true" className="w-3.75 text-center">
                                •
                            </span>
                        ) : (
                            <Hash size={14} strokeWidth={1.75} aria-hidden="true" />
                        )
                    }
                    name={channel.observer ? channelName(t, channel.name) : channel.name}
                    count={channel.lines}
                    isPrivate={channel.private}
                    on={current === channel.name}
                    badge={current === channel.name ? 0 : (unseen[channel.name] ?? 0)}
                    onPick={() => onPick(channel.name)}
                />
            ))}
        </>
    );
}

function Entry({
    icon,
    name,
    count,
    isPrivate = false,
    on,
    badge,
    onPick,
}: {
    icon: ReactNode;
    name: string;
    count?: number;
    isPrivate?: boolean;
    on: boolean;
    badge: number;
    onPick: () => void;
}) {
    const { t, format } = useI18n();
    return (
        <button
            type="button"
            aria-current={on ? 'true' : undefined}
            onClick={onPick}
            className={cn(
                'flex h-8 items-center gap-2 rounded-sm px-2.5 text-left text-ui text-ink-2 hover:bg-hover hover:text-ink [&>svg]:shrink-0 [&>svg]:text-ink-3',
                on &&
                    'bg-accent-soft font-medium text-accent-ink hover:bg-accent-soft hover:text-accent-ink [&>svg]:text-accent-ink',
            )}
        >
            <span
                className={cn('flex w-3.75 shrink-0 justify-center', on ? 'text-accent-ink' : 'text-ink-3')}
            >
                {icon}
            </span>
            <span className="min-w-0 flex-1 truncate">{name}</span>
            {isPrivate && (
                <span className="text-ink-3" title={t.logs.private}>
                    <Lock size={12} strokeWidth={2} aria-hidden="true" />
                    <span className="sr-only">{t.logs.private}</span>
                </span>
            )}
            {badge > 0 ? (
                <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-pill bg-accent px-1.25 text-micro font-semibold text-on-accent">
                    <span aria-hidden="true">{format.number(badge)}</span>
                    <span className="sr-only">{t.logs.unseen(badge)}</span>
                </span>
            ) : (
                count !== undefined && (
                    <span className="text-caption text-ink-3 tabular-nums">{format.number(count)}</span>
                )
            )}
        </button>
    );
}
