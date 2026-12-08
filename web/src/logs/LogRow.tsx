import { useNavigate } from '@tanstack/react-router';
import { CircleCheck, Filter, Lock, OctagonAlert, TriangleAlert, User } from 'lucide-react';

import type { LogLine } from '../api/generated/LogLine';
import type { LogPlayer } from '../api/generated/LogPlayer';
import { Permission } from '../api/generated/Permission';
import { allows, useMe } from '../auth/me';
import { Chip } from '../components/Chip';
import { Menu } from '../components/Menu';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useServerName } from '../servers/ServersChoice';
import { channelName, fieldOf, playerName, sentenceOf } from './words';

const OUTCOME_TONE = { failure: 'danger', denied: 'warning' } as const;

/** A level said in a word and an icon; an information says nothing. */
const LEVEL_CHIP = {
    success: { tone: 'success', icon: CircleCheck },
    warning: { tone: 'warning', icon: TriangleAlert },
    error: { tone: 'danger', icon: OctagonAlert },
} as const;

const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();

/** Today's lines by their time alone, older ones with their day, in the panel's ISO order. */
export const lineTime = (at: string, format: (rfc3339: string) => string, today: Date) => {
    const full = format(at);
    return sameDay(new Date(at), today) ? full.slice(11) : full.slice(0, 16);
};

/**
 * One line: when, the channel when the page shows several, what it says with the player it is
 * about, and its fields. `fresh` tints it as it comes.
 */
export function LogRow({
    line,
    showChannel,
    fresh,
    time,
    onPlayer,
}: {
    line: LogLine;
    showChannel: boolean;
    fresh: boolean;
    time: string;
    onPlayer: (license: string) => void;
}) {
    const { t, format } = useI18n();
    const server = useServerName();
    const sentence = sentenceOf(t, line);
    const player =
        line.player === null ? null : (
            <Who player={line.player} label={line.player.label} onPlayer={onPlayer} />
        );
    const level = line.level === 'info' ? null : LEVEL_CHIP[line.level];
    const outcome = line.event?.kind === 'audit' ? line.event.outcome : 'success';
    const channel = (
        <span className="text-meta font-medium whitespace-nowrap text-ink-3">
            {channelName(t, line.channel)}
        </span>
    );
    return (
        <li
            className={cn(
                'grid grid-cols-[var(--log-time)_minmax(0,1fr)] items-start gap-3 border-b border-line px-4 py-2.25 hover:bg-surface-2 max-md:grid-cols-1 max-md:gap-1 max-md:px-3.5 max-md:py-2.5',
                fresh && 'log-fresh',
            )}
        >
            <time
                dateTime={line.at}
                className="pt-px font-mono text-small text-ink-3 tabular-nums [font-variant-ligatures:none] max-md:hidden"
            >
                {time}
            </time>
            <div className="flex min-w-0 flex-col gap-1.25">
                <div className="flex items-baseline gap-2 text-meta text-ink-3 md:hidden">
                    <time dateTime={line.at} className="font-mono tabular-nums [font-variant-ligatures:none]">
                        {time}
                    </time>
                    {showChannel && channel}
                </div>
                <p className="flex flex-wrap items-baseline gap-x-2 gap-y-1 text-ui text-ink">
                    {showChannel && <span className="max-md:hidden">{channel}</span>}
                    {line.private && (
                        <span className="self-center text-ink-3" title={t.logs.privateLine}>
                            <Lock size={12} strokeWidth={2} aria-hidden="true" />
                            <span className="sr-only">{t.logs.privateLine}</span>
                        </span>
                    )}
                    {level !== null && (
                        <Chip tone={level.tone} icon={level.icon} className="self-center">
                            {t.logs.levels[line.level]}
                        </Chip>
                    )}
                    {sentence.actor !== null && <span className="font-semibold">{sentence.actor}</span>}
                    {sentence.before !== '' && (
                        <span className="min-w-0 whitespace-pre-line [overflow-wrap:anywhere]">
                            {sentence.before}
                        </span>
                    )}
                    {sentence.holdsPlayer && player}
                    {sentence.after !== '' && <span>{sentence.after}</span>}
                    {!sentence.holdsPlayer && player}
                    {line.target !== null && (
                        <Who
                            player={line.target}
                            label={line.target.label ?? t.logs.target}
                            onPlayer={onPlayer}
                        />
                    )}
                    {outcome !== 'success' && (
                        <Chip tone={OUTCOME_TONE[outcome]}>{t.audit.outcomes[outcome]}</Chip>
                    )}
                </p>
                {(line.fields.length > 0 || line.resource !== null) && (
                    <ul className="flex flex-wrap items-center gap-x-1.5 gap-y-1">
                        {line.fields.map((field, index) => {
                            const shown = fieldOf(t, { ...format, server }, line, field);
                            return (
                                <li
                                    key={`${field.key}-${String(index)}`}
                                    className="inline-flex h-5.5 max-w-full items-baseline gap-1.25 rounded-xs border border-line bg-bg-subtle px-1.75 text-meta leading-5.5 dark:bg-surface-2"
                                >
                                    <span className="whitespace-nowrap text-ink-3">{shown.label}</span>
                                    <span className="truncate text-ink" title={shown.value}>
                                        {shown.value}
                                    </span>
                                </li>
                            );
                        })}
                        {line.resource !== null && (
                            <li className="text-meta text-ink-3">{t.logs.resource(line.resource)}</li>
                        )}
                    </ul>
                )}
            </div>
        </li>
    );
}

/** A player with what they are to the line, when it says. */
function Who({
    player,
    label,
    onPlayer,
}: {
    player: LogPlayer;
    label: string | null;
    onPlayer: (license: string) => void;
}) {
    const chip = <PlayerChip player={player} onPlayer={onPlayer} />;
    if (label === null) {
        return chip;
    }
    return (
        <span className="inline-flex max-w-full items-center gap-1.25">
            <span className="text-meta whitespace-nowrap text-ink-3">{label}</span>
            {chip}
        </span>
    );
}

/** The player a line is about: their lines, and their profile for who sees the players. */
function PlayerChip({ player, onPlayer }: { player: LogPlayer; onPlayer: (license: string) => void }) {
    const { t } = useI18n();
    const me = useMe();
    const navigate = useNavigate();
    const name = playerName(t, player);
    const id = player.serverId === null || player.name === null ? null : t.logs.serverId(player.serverId);
    const look = (
        <>
            <span
                aria-hidden="true"
                className="inline-flex size-4 items-center justify-center rounded-full bg-accent-soft text-[9.5px] font-bold text-accent-ink"
            >
                {[...name][0]?.toUpperCase() ?? '?'}
            </span>
            <span className="truncate" title={name}>
                {name}
            </span>
            {id !== null && <span className="text-ink-3 tabular-nums">{id}</span>}
        </>
    );
    const chip =
        'inline-flex h-5.5 max-w-full items-center gap-1.25 rounded-pill border border-line bg-surface-2 pr-1.75 pl-1 text-meta whitespace-nowrap';
    const license = player.license;
    if (license === null) {
        return <span className={cn(chip, 'text-ink')}>{look}</span>;
    }
    const profile = player.profile;
    const items = [{ label: t.logs.playerPick, icon: Filter, onSelect: () => onPlayer(license) }];
    if (profile !== null && allows(me, Permission.PlayersView)) {
        items.push({
            label: t.logs.openProfile,
            icon: User,
            onSelect: () => void navigate({ to: '/players/$id', params: { id: String(profile) } }),
        });
    }
    return (
        <Menu
            label={t.logs.playerMenu(name)}
            buttonClassName={cn(chip, 'text-accent-ink hover:border-line-strong max-md:h-8')}
            items={items}
            placement="below-end"
        >
            {look}
        </Menu>
    );
}
