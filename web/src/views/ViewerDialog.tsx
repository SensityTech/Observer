import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Maximize, Radio } from 'lucide-react';
import { useEffect, useRef, type ReactNode } from 'react';

import { ApiError } from '../api/client';
import { viewsQuery } from '../api/views';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { Dialog } from '../components/Dialog';
import { LoadAgain } from '../components/LoadAgain';
import { Notice } from '../components/Notice';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useViewStream, type ViewPhase } from './useViewStream';
import '../i18n/en/views';

export type Watched = { netId: number; name: string };

const TONES = {
    connecting: 'neutral',
    asking: 'neutral',
    live: 'success',
    stalled: 'warning',
    ended: 'neutral',
    refused: 'danger',
    lost: 'danger',
    unreachable: 'danger',
    outdated: 'danger',
    unloaded: 'danger',
    browser: 'danger',
} as const satisfies Record<ViewPhase, 'neutral' | 'success' | 'warning' | 'danger'>;

/** What a connected player sees, live, while the dialog is open: closing it stops watching. */
export function ViewerDialog({ watched, onClose }: { watched: Watched; onClose: () => void }) {
    const { t, format } = useI18n();
    const words = t.views;
    const video = useRef<HTMLVideoElement>(null);
    const frame = useRef<HTMLElement>(null);
    const stream = useViewStream(watched.netId, video);
    const views = useQuery(viewsQuery);
    const client = useQueryClient();
    // Who watches is read again as soon as their count changes, rather than at the next refetch.
    useEffect(() => {
        if (stream.viewers !== null) {
            void client.invalidateQueries({ queryKey: viewsQuery.queryKey });
        }
    }, [client, stream.viewers]);
    const others =
        views.data?.views.find((view) => view.netId === watched.netId)?.viewers.filter(Boolean) ?? [];

    const state = (() => {
        switch (stream.phase) {
            case 'connecting':
                return words.states.connecting;
            case 'asking':
                return words.states.asking;
            case 'live':
                return words.states.live;
            case 'stalled':
                return words.states.stalled;
            default:
                return words.states.ended;
        }
    })();
    const shown = stream.phase === 'live' || stream.phase === 'stalled';
    const problem: ReactNode = (() => {
        switch (stream.phase) {
            case 'ended': {
                if (stream.reason === null) {
                    return null;
                }
                const why = words.ended[stream.reason](watched.name);
                return stream.reason === 'livekitChanged' ? <LoadAgain>{why}</LoadAgain> : why;
            }
            case 'refused':
                // The refusal came over the open socket rather than as an answer: no status of its own.
                return stream.refusal === null
                    ? words.lost
                    : errorMessage(t, new ApiError(0, stream.refusal.code, stream.refusal.params));
            case 'lost':
                return words.lost;
            case 'unreachable':
                return words.unreachable;
            case 'outdated':
                return <LoadAgain>{words.outdated}</LoadAgain>;
            case 'unloaded':
                return <LoadAgain>{words.unloaded}</LoadAgain>;
            case 'browser':
                return words.browser;
            default:
                return null;
        }
    })();

    return (
        <Dialog
            title={words.title(watched.name)}
            onClose={onClose}
            className="max-w-[60rem]"
            footer={
                <>
                    <Button
                        icon={Maximize}
                        disabled={!shown}
                        onClick={() => void frame.current?.requestFullscreen().catch(() => undefined)}
                    >
                        {words.fullscreen}
                    </Button>
                    <Button tone="ink" onClick={onClose}>
                        {words.close}
                    </Button>
                </>
            }
        >
            <div className="flex flex-wrap items-center gap-2">
                <Chip tone={TONES[stream.phase]} icon={stream.phase === 'live' ? Radio : undefined}>
                    {state}
                </Chip>
                {stream.phase === 'asking' && (
                    <span className="text-meta text-ink-3">{words.askingHint}</span>
                )}
                {stream.phase === 'stalled' && (
                    <span className="text-meta text-ink-3">{words.stalledHint}</span>
                )}
            </div>
            <figure
                ref={frame}
                aria-label={words.picture(watched.name)}
                className="relative flex aspect-video w-full items-center justify-center overflow-hidden rounded-box border border-line bg-bg-subtle"
            >
                <video
                    ref={video}
                    aria-hidden="true"
                    autoPlay
                    muted
                    playsInline
                    className={cn(
                        shown ? 'size-full object-contain transition-opacity' : 'hidden',
                        stream.phase === 'stalled' && 'opacity-50',
                    )}
                />
                {!shown && problem === null && <span className="skeleton absolute inset-0 rounded-none" />}
            </figure>
            {problem !== null && (
                <Notice tone={stream.phase === 'ended' ? 'neutral' : 'danger'}>{problem}</Notice>
            )}
            <dl className="grid grid-cols-2 gap-x-6 gap-y-3 md:grid-cols-4">
                <Fact term={words.facts.picture}>
                    {stream.size === null ? words.unknown : words.size(stream.size.width, stream.size.height)}
                </Fact>
                <Fact term={words.facts.frameRate}>
                    {shown && stream.fps !== null ? words.frameRate(stream.fps) : words.unknown}
                </Fact>
                <Fact term={words.facts.dataRate}>
                    {shown && stream.bytesPerSecond !== null
                        ? format.bitRate(stream.bytesPerSecond)
                        : words.unknown}
                </Fact>
                <Fact term={words.facts.endsAt}>
                    {stream.until === null
                        ? words.unknown
                        : format.timestamp(stream.until, { seconds: false })}
                </Fact>
            </dl>
            {problem === null && others.length > 0 && (
                <p className="text-meta text-ink-3">{words.watchedBy(others)}</p>
            )}
            <p className="text-meta text-ink-3">{words.privacy(watched.name)}</p>
        </Dialog>
    );
}

function Fact({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex min-w-0 flex-col gap-0.5">
            <dt className="text-meta text-ink-3">{term}</dt>
            <dd className="font-mono text-small text-ink">{children}</dd>
        </div>
    );
}
