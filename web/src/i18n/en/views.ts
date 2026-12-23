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
        "The player's game has not said for a few seconds that it still sends its view: a game that stopped answering, or lost its way to the server.",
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
            `${name}'s game cannot send video: its browser lacks WebGL, the game's picture, or what LiveKit needs.`,
        captureFailed: (name: string) =>
            `${name}'s game reported an error while it sent its view, or lost the LiveKit server.`,
        noAnswer: (name: string) =>
            `${name}'s game said nothing. The view's resource may not have reached it, as it starts with the server, or their game could not reach the LiveKit server.`,
        off: () => 'The owner turned the player views off.',
        livekitChanged: () => 'The LiveKit server was changed. Load this page again, then watch.',
        forbidden: () => 'Your account may no longer watch players.',
    } satisfies Record<PlayerViewEnd, (name: string) => string>,
    lost: 'The connection to Observer was lost.',
    unreachable:
        'This browser could not reach the LiveKit server. Check its address in Settings, and that it answers from where you are.',
    outdated:
        'This page was loaded before the LiveKit server was set up or moved, and may not connect to it. Load it again, then watch.',
    unloaded:
        'What shows a view could not be loaded, most often because Observer was updated since this page was loaded. Load the page again, then watch.',
    browser:
        'This browser cannot show the view: it lacks WebRTC. A recent Chrome, Edge, Firefox or Safari has it.',
    watchedBy: (names: string[]) => `Watched now by ${list(names)}.`,
};

addWords({ views });
