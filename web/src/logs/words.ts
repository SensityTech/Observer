import type { LogLine } from '../api/generated/LogLine';
import type { LogPlayer } from '../api/generated/LogPlayer';
import type { Messages } from '../i18n/en';

/** Observer's own channels, in the order the API lists them. */
export const OBSERVER_CHANNELS = [
    'observer.connections',
    'observer.bans',
    'observer.kicks',
    'observer.messages',
    'observer.console',
    'observer.server',
    'observer.staff',
    'observer.clothing',
] as const;

export type ObserverChannel = (typeof OBSERVER_CHANNELS)[number];

const isObserverChannel = (name: string): name is ObserverChannel =>
    (OBSERVER_CHANNELS as readonly string[]).includes(name);

/** A channel as the page names it: Observer's by what they hold, a resource's by its name. */
export const channelName = (t: Messages, name: string) =>
    isObserverChannel(name) ? t.logs.channelNames[name] : `#${name}`;

/** A player as a line shows them: their name, else their server id, else their licence. */
export const playerName = (t: Messages, player: LogPlayer) =>
    player.name ?? (player.serverId !== null ? t.logs.serverId(player.serverId) : (player.license ?? ''));

/**
 * What a line says, around the player it names when the sentence holds them: `{actor} banned
 * {player}`, `{player} joined`. A resource's line says its own text, the player beside it.
 */
export type Sentence = {
    actor: string | null;
    /** Before the player, or the whole sentence when it holds none. */
    before: string;
    /** The sentence names the player in its middle. */
    holdsPlayer: boolean;
    after: string;
};

const plain = (text: string): Sentence => ({ actor: null, before: text, holdsPlayer: false, after: '' });

export const sentenceOf = (t: Messages, line: LogLine): Sentence => {
    const event = line.event;
    if (event === null) {
        return plain(line.text);
    }
    const words = t.logs.events;
    switch (event.kind) {
        case 'joined':
        case 'left':
            return { actor: null, before: '', holdsPlayer: line.player !== null, after: words[event.kind] };
        case 'online':
        case 'crashed':
        case 'hung':
            return plain(words[event.kind]);
        case 'audit': {
            const verb = t.logs.verbs[event.action];
            if (verb === undefined) {
                return {
                    actor: line.actor,
                    before: t.audit.actions[event.action],
                    holdsPlayer: false,
                    after: '',
                };
            }
            return {
                actor: line.actor,
                before: verb,
                holdsPlayer: line.player !== null && t.logs.namesPlayer.includes(event.action),
                after: '',
            };
        }
    }
};

/** A field's name: Observer's in words, a resource's as it wrote it. */
export const fieldName = (t: Messages, line: LogLine, key: string) =>
    line.event === null ? key : (t.logs.fieldNames[key] ?? key);
