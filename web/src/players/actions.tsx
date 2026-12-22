import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { Ban, Clapperboard, Ellipsis, LogOut, MessageSquare, MonitorPlay, User } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

import { Permission } from '../api/generated/Permission';
import type { Target } from '../api/moderation';
import { onlineQuery } from '../api/players';
import { allows, useMe } from '../auth/me';
import { BanDialog, type BanTarget } from '../bans/dialogs';
import { buttonVariants } from '../components/Button';
import { Menu, type MenuItem } from '../components/Menu';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { KickDialog, MessageDialog } from '../moderation/dialogs';
import { MarkDialog, type Marked } from '../recordings/actions';
import { useKeptMinutes, useMarks } from '../recordings/marks';
import { ViewerDialog } from '../views/ViewerDialog';
import { useCanWatch } from '../views/WatchButton';
import '../i18n/en/views';

/** A player as a place of the panel names them, with what it knows of them. */
export type NamedPlayer = {
    /** As that place calls them. */
    name: string;
    license: string | null;
    /** Their profile, once it is written. */
    profile: number | null;
    /** Their server ID, where the place shows them connected: found by their licence otherwise. */
    netId?: number;
};

type Acting =
    | { action: 'message' | 'watch' | 'kick'; target: Target }
    | { action: 'record'; player: Marked; marked: boolean }
    | { action: 'ban'; target: BanTarget };

/** Told apart by what it does: its label changes once a player is marked, and its button stays. */
export type PlayerAction = MenuItem & { id: Acting['action'] };

export type PlayerActions = {
    actionsFor: (player: NamedPlayer) => PlayerAction[];
    /** The way to their profile, for who sees the players, once it is written. */
    openProfile: (player: NamedPlayer) => MenuItem[];
    /** Both, for a row that leads to the profile already: nothing when there is no action to take. */
    menuFor: (player: NamedPlayer) => MenuItem[];
    /** The ban alone, for who may ban. */
    ban: ((player: NonNullable<BanTarget['player']>) => void) | null;
    dialog: ReactNode;
};

/**
 * What the staff can do to a player, the same wherever the panel names one: the actions this account
 * may take now, and the dialog of the one picked. Held by the page rather than by a row, so that the
 * dialog outlives a row that goes away.
 */
export function usePlayerActions(): PlayerActions {
    const { t } = useI18n();
    const me = useMe();
    const navigate = useNavigate();
    const canWatch = useCanWatch();
    const marks = useMarks();
    const minutes = useKeptMinutes();
    const online = useQuery({ ...onlineQuery, enabled: allows(me, Permission.PlayersView) });
    const [acting, setActing] = useState<Acting | null>(null);
    const close = () => setActing(null);
    const ban: PlayerActions['ban'] = allows(me, Permission.PlayersBan)
        ? (player) => setActing({ action: 'ban', target: { player } })
        : null;

    const actionsFor = ({ name, license: known, profile, netId: shown }: NamedPlayer): PlayerAction[] => {
        const session = online.data?.players.find((each) =>
            shown === undefined
                ? (known !== null && each.license === known) || (profile !== null && each.player === profile)
                : each.netId === shown,
        );
        const netId = shown ?? session?.netId;
        const license = known ?? session?.license ?? null;
        const items: PlayerAction[] = [];
        if (netId !== undefined) {
            const target = { netId, name, license };
            if (allows(me, Permission.PlayersMessage)) {
                items.push({
                    id: 'message',
                    label: t.moderation.message,
                    icon: MessageSquare,
                    onSelect: () => setActing({ action: 'message', target }),
                });
            }
            if (canWatch) {
                items.push({
                    id: 'watch',
                    label: t.views.watch,
                    icon: MonitorPlay,
                    onSelect: () => setActing({ action: 'watch', target }),
                });
            }
        }
        if (marks !== null && license !== null && allows(me, Permission.RecordingsManage)) {
            const marked = marks.has(license);
            items.push({
                id: 'record',
                label: marked ? t.recordings.mark.stopAction : t.recordings.mark.action,
                icon: Clapperboard,
                onSelect: () => setActing({ action: 'record', player: { license, name }, marked }),
            });
        }
        if (netId !== undefined && allows(me, Permission.PlayersKick)) {
            const target = { netId, name, license };
            items.push({
                id: 'kick',
                label: t.moderation.kick,
                icon: LogOut,
                danger: true,
                onSelect: () => setActing({ action: 'kick', target }),
            });
        }
        if (profile !== null && ban !== null) {
            items.push({
                id: 'ban',
                label: t.moderation.ban,
                icon: Ban,
                danger: true,
                onSelect: () => ban({ id: profile, name, license, online: netId !== undefined }),
            });
        }
        return items;
    };
    const openProfile = ({ profile }: NamedPlayer): MenuItem[] =>
        profile === null || !allows(me, Permission.PlayersView)
            ? []
            : [
                  {
                      label: t.moderation.openProfile,
                      icon: User,
                      onSelect: () => void navigate({ to: '/players/$id', params: { id: String(profile) } }),
                  },
              ];
    const menuFor = (player: NamedPlayer) => {
        const actions = actionsFor(player);
        return actions.length === 0 ? [] : [...openProfile(player), ...actions];
    };

    return {
        actionsFor,
        openProfile,
        menuFor,
        ban,
        // Under the page: a card or a table cell would pass its alignment and sizes on to the dialog.
        dialog: createPortal(
            <>
                {acting?.action === 'message' && <MessageDialog target={acting.target} onClose={close} />}
                {acting?.action === 'watch' && <ViewerDialog watched={acting.target} onClose={close} />}
                {acting?.action === 'record' && (
                    <MarkDialog
                        player={acting.player}
                        marked={acting.marked}
                        minutes={minutes}
                        onClose={close}
                    />
                )}
                {acting?.action === 'kick' && <KickDialog target={acting.target} onClose={close} />}
                {acting?.action === 'ban' && <BanDialog target={acting.target} onClose={close} />}
            </>,
            document.body,
        ),
    };
}

/** The menu of a row that names a player: nothing where this account can do nothing to them. */
export function PlayerMenu({
    name,
    actions,
    className,
}: {
    name: string;
    actions: MenuItem[];
    className?: string;
}) {
    const { t } = useI18n();
    if (actions.length === 0) {
        return null;
    }
    return (
        <Menu
            label={t.moderation.actions(name)}
            buttonClassName={cn(
                buttonVariants({ tone: 'ghost', size: 'icon-sm' }),
                'flex-none text-ink-3',
                className,
            )}
            items={actions}
            placement="below-end"
        >
            <Ellipsis size={16} strokeWidth={1.5} aria-hidden="true" />
        </Menu>
    );
}
