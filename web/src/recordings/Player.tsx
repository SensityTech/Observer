import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { FastForward, Maximize, Pause, Play, RotateCcw, Skull } from 'lucide-react';
import { useMemo, useRef, type RefObject } from 'react';

import { recordingViewQuery, type Recording, type RecordingRole } from '../api/recordings';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { lineUp, readClip, type Clip, type Timeline } from './clip';
import { SPEEDS, usePlayback, type Speed } from './usePlayback';
import { clock, nameOf } from './words';

const ROLES: RecordingRole[] = ['victim', 'killer'];
const BEFORE_DEATH = 10_000_000;

/** When a view's first frame comes, on the recording's time. */
const startOf = (timeline: Timeline | null, role: RecordingRole) => {
    const track = timeline?.tracks.find((each) => each.role === role);
    return track === undefined ? null : (track.clip.frames[0]?.timestamp ?? 0) + track.shift;
};

/** Reads a part of the recording, when it has one: each read is one more viewing in the audit log. */
function usePart(recording: Recording, role: RecordingRole) {
    const has = recording.parts.includes(role);
    const part = useQuery({ ...recordingViewQuery(recording.id, role), enabled: has });
    const clip = useMemo(() => (part.data === undefined ? null : readClip(part.data)), [part.data]);
    return { has, part, clip };
}

/** Both views, read, then placed on one clock once neither is still loading. */
function useTimeline(recording: Recording) {
    const victim = usePart(recording, 'victim');
    const killer = usePart(recording, 'killer');
    const loading = (victim.has && victim.part.isPending) || (killer.has && killer.part.isPending);
    const victimClip = victim.clip;
    const killerClip = killer.clip;
    const at = recording.at;
    const timeline = useMemo(() => {
        if (loading) {
            return null;
        }
        const clips: { role: RecordingRole; clip: Clip }[] = [];
        if (victimClip !== null) {
            clips.push({ role: 'victim', clip: victimClip });
        }
        if (killerClip !== null) {
            clips.push({ role: 'killer', clip: killerClip });
        }
        return lineUp(clips, at);
    }, [loading, victimClip, killerClip, at]);
    return { parts: { victim, killer }, loading, timeline };
}

/** The recording's views side by side, on one clock, with the death marked at its moment on the time bar. */
export function RecordingPlayer({ recording }: { recording: Recording }) {
    const { t, format } = useI18n();
    const words = t.recordings.player;
    const { parts, loading, timeline } = useTimeline(recording);
    const victimCanvas = useRef<HTMLCanvasElement>(null);
    const killerCanvas = useRef<HTMLCanvasElement>(null);
    const canvases = useMemo(() => ({ victim: victimCanvas, killer: killerCanvas }), []);
    const screen = useRef<HTMLDivElement>(null);
    const supported = typeof VideoDecoder !== 'undefined';
    const playback = usePlayback(supported ? timeline : null, canvases);
    const at = (position: number) =>
        timeline === null
            ? ''
            : format.dateTime(new Date(timeline.startsAt + position / 1000), {
                  dateStyle: undefined,
                  timeStyle: 'medium',
              });
    const ended = timeline !== null && playback.position >= timeline.length && !playback.playing;
    const failed = ROLES.filter((role) => parts[role].part.isError);

    return (
        <section className="card flex flex-col gap-4 p-5 max-md:p-4" aria-busy={loading || undefined}>
            {!supported && (
                <Notice tone="danger">{window.isSecureContext ? words.browser : words.insecure}</Notice>
            )}
            {failed.map((role) => (
                <Notice key={role} tone="danger">
                    {words.failed[role]} {errorMessage(t, parts[role].part.error)}
                </Notice>
            ))}
            {!loading && failed.length === 0 && timeline === null && <Notice>{words.unreadable}</Notice>}
            <div ref={screen} className="flex gap-4 bg-surface max-md:flex-col">
                {ROLES.filter((role) => parts[role].has).map((role) => (
                    <Pane
                        key={role}
                        role={role}
                        recording={recording}
                        canvas={canvases[role]}
                        loading={parts[role].part.isPending}
                        empty={parts[role].part.isSuccess && parts[role].clip === null}
                        startsAt={startOf(timeline, role)}
                        position={playback.position}
                    />
                ))}
            </div>
            {timeline !== null && supported && (
                <>
                    <div className="flex flex-col gap-1.5">
                        <div className="relative flex h-6 items-center">
                            <input
                                type="range"
                                min={0}
                                max={timeline.length}
                                step={100_000}
                                value={playback.position}
                                onChange={(event) => playback.seek(Number(event.target.value))}
                                aria-label={words.time}
                                aria-valuetext={words.position(
                                    clock(playback.position),
                                    clock(timeline.length),
                                )}
                                className="w-full accent-[var(--accent)] max-md:h-11"
                            />
                            <span
                                aria-hidden="true"
                                className="pointer-events-none absolute top-0.5 bottom-0.5 w-0.5 -translate-x-1/2 rounded-pill bg-danger"
                                style={{
                                    left: `${((timeline.death / Math.max(1, timeline.length)) * 100).toFixed(2)}%`,
                                }}
                            />
                        </div>
                        <div className="flex items-center justify-between gap-3 font-mono text-meta text-ink-3">
                            <span>{at(0)}</span>
                            <span className="inline-flex items-center gap-1 text-danger-ink">
                                <Skull size={12} strokeWidth={2} aria-hidden="true" />
                                {words.death(at(timeline.death))}
                            </span>
                        </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-3">
                        <Button
                            tone="ink"
                            icon={playback.playing ? Pause : ended ? RotateCcw : Play}
                            className="max-md:flex-1"
                            onClick={playback.playing ? playback.pause : playback.play}
                        >
                            {playback.playing ? words.pause : ended ? words.replay : words.play}
                        </Button>
                        <span className="font-mono text-small whitespace-nowrap text-ink">
                            {clock(playback.position)} / {clock(timeline.length)}
                        </span>
                        <Segmented
                            label={words.speed}
                            choices={SPEEDS.map(String) as `${Speed}`[]}
                            words={words.speeds}
                            value={String(playback.speed) as `${Speed}`}
                            onChange={(speed) => playback.setSpeed(Number(speed) as Speed)}
                        />
                        <Button
                            size="sm"
                            icon={FastForward}
                            onClick={() => {
                                playback.seek(timeline.death - BEFORE_DEATH);
                                playback.play();
                            }}
                        >
                            {words.beforeDeath}
                        </Button>
                        <Button
                            size="sm"
                            icon={Maximize}
                            className="ml-auto max-md:ml-0"
                            onClick={() => void screen.current?.requestFullscreen().catch(() => undefined)}
                        >
                            {words.fullscreen}
                        </Button>
                    </div>
                </>
            )}
        </section>
    );
}

function Pane({
    role,
    recording,
    canvas,
    loading,
    empty,
    startsAt,
    position,
}: {
    role: RecordingRole;
    recording: Recording;
    canvas: RefObject<HTMLCanvasElement | null>;
    loading: boolean;
    empty: boolean;
    startsAt: number | null;
    position: number;
}) {
    const { t } = useI18n();
    const words = t.recordings;
    const player = role === 'victim' ? recording.victim : recording.killer;
    const name = player === null ? words.someone : nameOf(t, player);
    const waiting = startsAt !== null && position < startsAt;
    return (
        <figure className="flex min-w-0 flex-1 flex-col gap-2">
            <figcaption className="flex min-w-0 items-center gap-2 text-small">
                <Chip tone={role === 'victim' ? 'danger' : 'neutral'}>{words.roles[role]}</Chip>
                {player?.player === null || player === null ? (
                    <span className="truncate text-ink">{name}</span>
                ) : (
                    <Link
                        to="/players/$id"
                        params={{ id: String(player.player) }}
                        className="truncate text-ink underline-offset-2 hover:underline"
                    >
                        {name}
                    </Link>
                )}
            </figcaption>
            <div className="relative flex aspect-video w-full items-center justify-center overflow-hidden rounded-box border border-line bg-bg-subtle">
                <canvas
                    ref={canvas}
                    aria-hidden="true"
                    className={waiting || loading || empty ? 'hidden' : 'size-full object-contain'}
                />
                {loading && <span className="skeleton absolute inset-0 rounded-none" />}
                {empty && (
                    <span className="px-4 text-center text-small text-ink-3">{words.player.empty}</span>
                )}
                {waiting && (
                    <span className="px-4 text-center text-small text-ink-3">{words.player.notYet}</span>
                )}
            </div>
        </figure>
    );
}
