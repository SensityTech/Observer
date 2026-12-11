import type { Recording, RecordingPlayer } from '../api/recordings';
import type { Messages } from '../i18n/en';

export const nameOf = (t: Messages, player: RecordingPlayer) =>
    player.name === null || player.name === '' ? t.recordings.someone : player.name;

/** What a recording shows, in a line: who died, and who killed them. */
export const titleOf = (t: Messages, recording: Recording) =>
    recording.killer === null
        ? t.recordings.died(nameOf(t, recording.victim))
        : t.recordings.killedBy(nameOf(t, recording.victim), nameOf(t, recording.killer));

/** A time within a recording, from microseconds, as minutes and seconds. */
export const clock = (microseconds: number) => {
    const seconds = Math.max(0, Math.floor(microseconds / 1_000_000));
    return `${Math.floor(seconds / 60).toString()}:${(seconds % 60).toString().padStart(2, '0')}`;
};
