import type { PlayerViewEnd } from '../../api/generated/PlayerViewEnd';
import { addWords } from '../catalog';
import { count, list } from '../en';
import { formatNumber } from '../format';

export const views = {
    watch: 'Watch',
    watchName: (name: string) => `Watch what ${name} sees`,
    title: (name: string) => `${name}'s view`,
    close: 'Close',
    fullscreen: 'Full screen',
    picture: (name: string) => `What ${name} sees, live`,
    states: {
        connecting: 'Connecting',
        asking: "Waiting for the player's game",
        live: 'Live',
        stalled: 'Paused',
        ended: 'Ended',
    },
    askingHint: 'Their game starts sending its view within a few seconds.',
    stalledHint:
        "Nothing came from the player's game for a few seconds: a loading screen, the pause menu, or a game that stopped answering.",
    facts: {
        picture: 'Picture',
        frameRate: 'Frame rate',
        dataRate: 'Data rate',
        watching: 'Watching',
        endsAt: 'Ends at the latest',
    },
    size: (width: number, height: number) => `${formatNumber('en', width)} × ${formatNumber('en', height)}`,
    frameRate: (fps: number) => `${formatNumber('en', fps)} fps`,
    watching: (viewers: number) =>
        count(viewers, { one: 'member of the staff', other: 'members of the staff' }),
    unknown: '—',
    privacy: (name: string) =>
        `${name} is not told and sees nothing on screen. Their game encodes this view, which can cost them a few frames per second. No sound is sent.`,
    ended: {
        left: (name: string) => `${name} left the server.`,
        serverStopped: () => 'FXServer stopped or restarted.',
        timeUp: () => 'A view lasts 30 minutes at most. Watch again to start a new one.',
        unsupported: (name: string) =>
            `${name}'s game cannot encode video: its browser lacks the encoder, or WebGL, or the game's picture.`,
        captureFailed: (name: string) => `${name}'s game reported an error while it captured.`,
        noAnswer: (name: string) =>
            `${name}'s game sent nothing. The view's resource may not have reached it: it starts with the server.`,
        off: () => 'The owner turned the player views off.',
        forbidden: () => 'Your account may no longer watch players.',
    } satisfies Record<PlayerViewEnd, (name: string) => string>,
    lost: 'The connection to Observer was lost.',
    browser:
        'This browser cannot show the view: it lacks WebCodecs. A recent Chrome, Edge, Firefox or Safari has them.',
    watchedBy: (names: string[]) => `Watched now by ${list(names)}.`,
};

addWords({ views });
