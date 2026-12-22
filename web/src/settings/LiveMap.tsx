import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Check, ChevronDown, Grid3x3, Image as ImageIcon, Trash2 } from 'lucide-react';
import { useLayoutEffect, useRef, useState, type MouseEvent } from 'react';

import type { MapBounds } from '../api/generated/MapBounds';
import type { MapImage } from '../api/generated/MapImage';
import type { MapImagery } from '../api/generated/MapImagery';
import type { MapPlayer } from '../api/generated/MapPlayer';
import type { MapSettings } from '../api/generated/MapSettings';
import type { MapTiles } from '../api/generated/MapTiles';
import type { MapView } from '../api/generated/MapView';
import { Permission } from '../api/generated/Permission';
import { CADENCES, mapQuery, removeMapImage, saveMapSettings, setMapImage } from '../api/map';
import { allows, useMe } from '../auth/me';
import { Button } from '../components/Button';
import { Chip } from '../components/Chip';
import { FieldError, inputClass, TextField } from '../components/Field';
import { Notice } from '../components/Notice';
import { Segmented } from '../components/Segmented';
import { errorMessage } from '../i18n/errors';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useTopic } from '../live/context';
import { boundsFrom, type Spot } from '../map/geometry';
import { ImageTiles, useImageDrawn } from '../map/ImageTiles';
import type { Pyramid } from '../map/tiles';
import { useVisit } from '../players/words';
import { useSchedule } from '../schedule/context';
import { useDraft } from './draft';
import { SettingsForm, useSection } from './Form';
import { CategoryHead, CategoryLink, CategoryLoading, SettingRow, SettingsGroup } from './Row';

type Outcome = { tone: 'success' | 'danger'; message: string };
type Way = 'players' | 'edges';
type Edges = Record<keyof MapBounds, string>;
const EDGES: (keyof MapBounds)[] = ['west', 'east', 'south', 'north'];
const IMAGERIES: MapImagery[] = ['atlas', 'satellite', 'roads', 'image', 'grid'];
const WAYS: Way[] = ['players', 'edges'];

/** The live map's image, where it sits in the game, its colours and how often positions come. */
export function LiveMapSettings() {
    const { t } = useI18n();
    const me = useMe();
    const view = useQuery(mapQuery);
    return (
        <>
            <CategoryHead
                category="map"
                aside={
                    allows(me, Permission.PlayersMap) ? (
                        <CategoryLink to="/map">{t.settings.map.openMap}</CategoryLink>
                    ) : undefined
                }
            />
            {view.isPending && <CategoryLoading />}
            {view.isError && (
                <Notice tone="danger">
                    {t.settings.map.loadFailed} {errorMessage(t, view.error)}
                </Notice>
            )}
            {view.data !== undefined && (
                <SettingsForm>
                    <MapForm view={view.data} />
                </SettingsForm>
            )}
        </>
    );
}

const edgesOf = (bounds: MapBounds | null): Edges =>
    bounds === null
        ? { west: '', east: '', south: '', north: '' }
        : {
              west: String(bounds.west),
              east: String(bounds.east),
              south: String(bounds.south),
              north: String(bounds.north),
          };

/** A number as typed; an empty field is none. */
const numberOf = (text: string) => (text.trim() === '' ? Number.NaN : Number(text));

/** The edges as typed, or null while one is not a number or they enclose no area. */
const boundsOf = (edges: Edges): MapBounds | null => {
    const bounds = {
        west: numberOf(edges.west),
        east: numberOf(edges.east),
        south: numberOf(edges.south),
        north: numberOf(edges.north),
    };
    return Object.values(bounds).every(Number.isFinite) &&
        bounds.east > bounds.west &&
        bounds.north > bounds.south
        ? bounds
        : null;
};

/** The settings as the form holds them. */
const drafted = (settings: MapSettings) => ({
    imagery: settings.imagery,
    edges: edgesOf(settings.bounds),
    hours: { newHours: String(settings.newHours), veteranHours: String(settings.veteranHours) },
    everySeconds: settings.everySeconds,
});

/** The edges as the API takes them: none while no field is filled in. */
const placedBy = (edges: Edges) => (EDGES.some((edge) => edges[edge].trim() !== '') ? boundsOf(edges) : null);

function MapForm({ view }: { view: MapView }) {
    const { t } = useI18n();
    const words = t.settings.map;
    const me = useMe();
    const client = useQueryClient();
    const canManage = allows(me, Permission.SettingsManage);
    const stored = view.settings;
    const { draft, setDraft, discard, kept } = useDraft(drafted(stored));
    const { imagery, edges, hours, everySeconds } = draft;
    const [tried, setTried] = useState(false);
    const [outcome, setOutcome] = useState<Outcome | null>(null);
    const bounds = placedBy(edges);
    const edgesWrong = bounds === null && EDGES.some((edge) => edges[edge].trim() !== '');
    const newHours = Number(hours.newHours);
    const veteranHours = Number(hours.veteranHours);
    const tiersWrong =
        !Number.isInteger(newHours) ||
        !Number.isInteger(veteranHours) ||
        newHours < 1 ||
        veteranHours <= newHours;
    const changed = [
        ...(imagery !== stored.imagery ? (['mapImagery'] as const) : []),
        ...(JSON.stringify(bounds) !== JSON.stringify(stored.bounds) ? (['mapBounds'] as const) : []),
        ...(newHours !== stored.newHours || veteranHours !== stored.veteranHours
            ? (['mapTiers'] as const)
            : []),
        ...(everySeconds !== stored.everySeconds ? (['mapCadence'] as const) : []),
    ];
    const save = useMutation({
        mutationFn: (sent: ReturnType<typeof drafted>) =>
            saveMapSettings({
                imagery: sent.imagery,
                bounds: placedBy(sent.edges),
                newHours: Number(sent.hours.newHours),
                veteranHours: Number(sent.hours.veteranHours),
                everySeconds: sent.everySeconds,
            }),
        onMutate: () => setOutcome(null),
        onSuccess: (saved, sent) => {
            client.setQueryData(mapQuery.queryKey, { ...view, settings: saved });
            kept(sent, drafted(saved));
            setTried(false);
            setOutcome({ tone: 'success', message: words.saved });
        },
        onError: (error) => setOutcome({ tone: 'danger', message: errorMessage(t, error) }),
    });
    useSection({
        changed: canManage ? changed : [],
        pending: save.isPending,
        save: () => {
            setTried(true);
            if (!edgesWrong && !tiersWrong) {
                save.mutate(draft);
            }
        },
        discard: () => {
            discard();
            setTried(false);
            setOutcome({ tone: 'success', message: words.discarded });
        },
    });

    return (
        <div className="flex min-w-0 flex-col gap-4">
            {!canManage && <Notice>{words.readOnly}</Notice>}
            {outcome !== null && <Notice tone={outcome.tone}>{outcome.message}</Notice>}
            <SettingsGroup title={t.settings.categories.map.name}>
                <fieldset disabled={!canManage} className="contents">
                    <SettingRow id="mapImagery" changed={canManage && changed.includes('mapImagery')}>
                        {() => (
                            <Segmented
                                label={t.settings.items.mapImagery.label}
                                choices={IMAGERIES}
                                value={imagery}
                                words={words.imagery}
                                onChange={(next) => setDraft({ imagery: next })}
                            />
                        )}
                    </SettingRow>
                </fieldset>
                <SettingRow id="mapImage">
                    {() => <ImageRow image={view.image} tiles={view.tiles} />}
                </SettingRow>
                <fieldset disabled={!canManage} className="contents">
                    <SettingRow id="mapBounds" changed={canManage && changed.includes('mapBounds')}>
                        {(ids) => (
                            <Placement
                                labelledBy={ids.label}
                                image={view.image}
                                tiles={view.tiles}
                                edges={edges}
                                placed={bounds !== null}
                                wrong={tried && edgesWrong}
                                onEdges={(next) => setDraft({ edges: next })}
                            />
                        )}
                    </SettingRow>
                    <SettingRow id="mapTiers" changed={canManage && changed.includes('mapTiers')}>
                        {(ids) => (
                            <fieldset
                                aria-labelledby={ids.label}
                                className="m-0 flex min-w-0 flex-col gap-2 border-0 p-0"
                            >
                                <div className="flex flex-wrap items-end gap-3">
                                    {(['newHours', 'veteranHours'] as const).map((key) => (
                                        <label
                                            key={key}
                                            className="flex flex-col gap-1.5 text-ui font-medium text-ink"
                                        >
                                            {key === 'newHours' ? words.newUnder : words.veteranFrom}
                                            <span className="flex items-center gap-2">
                                                <input
                                                    type="number"
                                                    inputMode="numeric"
                                                    min={1}
                                                    className={cn(inputClass, 'w-28')}
                                                    aria-invalid={(tried && tiersWrong) || undefined}
                                                    value={hours[key]}
                                                    onChange={(event) =>
                                                        setDraft({
                                                            hours: { ...hours, [key]: event.target.value },
                                                        })
                                                    }
                                                />
                                                <span className="font-normal text-ink-3">{words.hours}</span>
                                            </span>
                                        </label>
                                    ))}
                                </div>
                                {tried && tiersWrong && <FieldError>{words.tiersInvalid}</FieldError>}
                            </fieldset>
                        )}
                    </SettingRow>
                    <SettingRow id="mapCadence" changed={canManage && changed.includes('mapCadence')}>
                        {() => (
                            <Segmented
                                label={t.settings.items.mapCadence.label}
                                choices={CADENCES.map(String)}
                                value={String(everySeconds)}
                                words={Object.fromEntries(
                                    CADENCES.map((value) => [String(value), words.seconds(value)]),
                                )}
                                onChange={(value) => setDraft({ everySeconds: Number(value) })}
                            />
                        )}
                    </SettingRow>
                </fieldset>
            </SettingsGroup>
        </div>
    );
}

/** The image kept and how far its cut into tiles is, and the owner's way to give another from a path on the host. */
function ImageRow({ image, tiles }: { image: MapImage | null; tiles: MapTiles | null }) {
    const { t, format } = useI18n();
    const words = t.settings.map;
    const me = useMe();
    const client = useQueryClient();
    const zone = useSchedule().zone ?? 'UTC';
    const visit = useVisit(zone);
    const [path, setPath] = useState('');
    const [done, setDone] = useState<string | null>(null);
    const add = useMutation({
        mutationFn: () => setMapImage(path.trim()),
        onSuccess: async () => {
            setPath('');
            setDone(words.added);
            await client.invalidateQueries(mapQuery);
        },
    });
    const remove = useMutation({
        mutationFn: removeMapImage,
        onSuccess: async () => {
            setDone(words.removed);
            await client.invalidateQueries(mapQuery);
        },
    });
    return (
        <div className="flex flex-col gap-3">
            <p className="flex items-start gap-2 text-ui text-ink-2">
                <ImageIcon
                    size={16}
                    strokeWidth={1.5}
                    className="mt-0.5 flex-none text-ink-3"
                    aria-hidden="true"
                />
                {image === null
                    ? words.none
                    : words.image(
                          image.width,
                          image.height,
                          format.bytes(image.bytes),
                          image.addedBy,
                          visit(image.addedAt),
                      )}
            </p>
            {tiles !== null && (
                <p className="flex items-start gap-2 text-small text-ink-3">
                    <Grid3x3
                        size={16}
                        strokeWidth={1.5}
                        className="mt-px flex-none text-ink-3"
                        aria-hidden="true"
                    />
                    {tiles.state === 'ready'
                        ? words.tiles.ready(tiles.deepest + 1)
                        : words.tiles[tiles.state]}
                </p>
            )}
            {me.isOwner && (
                <div className="flex flex-col gap-2">
                    <TextField
                        label={words.path}
                        value={path}
                        spellCheck={false}
                        autoCapitalize="none"
                        autoComplete="off"
                        inputClassName="font-mono text-ui"
                        onChange={(event) => setPath(event.target.value)}
                        beside={
                            <Button
                                icon={Check}
                                pending={add.isPending}
                                disabled={path.trim() === ''}
                                onClick={() => {
                                    setDone(null);
                                    add.mutate();
                                }}
                            >
                                {words.use}
                            </Button>
                        }
                    />
                    {image !== null && (
                        <Button
                            tone="ghost"
                            icon={Trash2}
                            className="self-start"
                            pending={remove.isPending}
                            onClick={() => {
                                setDone(null);
                                remove.mutate();
                            }}
                        >
                            {words.remove}
                        </Button>
                    )}
                </div>
            )}
            {done !== null && <Notice tone="success">{done}</Notice>}
            {add.isError && <Notice tone="danger">{errorMessage(t, add.error)}</Notice>}
            {remove.isError && <Notice tone="danger">{errorMessage(t, remove.error)}</Notice>}
        </div>
    );
}

type Mark = {
    player: number | null;
    world: { x: number; y: number } | null;
    pixel: { x: number; y: number } | null;
};
const EMPTY: Mark = { player: null, world: null, pixel: null };

/** Where the image sits: two spots where players stand, or the four edges typed. */
function Placement({
    labelledBy,
    image,
    tiles,
    edges,
    placed,
    wrong,
    onEdges,
}: {
    labelledBy: string;
    image: MapImage | null;
    tiles: MapTiles | null;
    edges: Edges;
    placed: boolean;
    wrong: boolean;
    onEdges: (edges: Edges) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.map;
    const [way, setWay] = useState<Way>(image === null ? 'edges' : 'players');
    return (
        <fieldset aria-labelledby={labelledBy} className="m-0 flex min-w-0 flex-col gap-3 border-0 p-0">
            <div className="flex flex-wrap items-center gap-3">
                <Segmented
                    label={t.settings.items.mapBounds.label}
                    choices={WAYS}
                    value={way}
                    words={words.ways}
                    onChange={setWay}
                />
                <Chip tone={placed ? 'success' : 'neutral'}>
                    {placed ? words.calibrated : words.notCalibrated}
                </Chip>
            </div>
            {way === 'players' && image !== null && (
                <BySpots
                    image={image}
                    tiles={tiles}
                    onPlaced={(bounds) => {
                        onEdges(edgesOf(bounds));
                        setWay('edges');
                    }}
                />
            )}
            {way === 'edges' && (
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                    {EDGES.map((edge) => (
                        <label
                            key={edge}
                            className="flex min-w-0 flex-col gap-1.5 text-ui font-medium text-ink"
                        >
                            {words.edges[edge]}
                            <input
                                type="number"
                                inputMode="decimal"
                                className={cn(inputClass, 'font-mono')}
                                aria-invalid={wrong || undefined}
                                value={edges[edge]}
                                onChange={(event) => onEdges({ ...edges, [edge]: event.target.value })}
                            />
                        </label>
                    ))}
                </div>
            )}
            {wrong && <FieldError>{words.edgesInvalid}</FieldError>}
        </fieldset>
    );
}

/** Two spots: a connected player picked, then clicked where they stand on the image. */
function BySpots({
    image,
    tiles,
    onPlaced,
}: {
    image: MapImage;
    tiles: MapTiles | null;
    onPlaced: (bounds: MapBounds) => void;
}) {
    const { t } = useI18n();
    const words = t.settings.map;
    const [players, setPlayers] = useState<MapPlayer[]>([]);
    // Following the topic is what has the server send positions while the owner places the image.
    useTopic('server.map', {
        snapshot: (live) => setPlayers(live.players),
        event: (live) => setPlayers(live.players),
        cleared: () => setPlayers([]),
    });
    const drawn = useImageDrawn(image, tiles);
    const [marks, setMarks] = useState<[Mark, Mark]>([EMPTY, EMPTY]);
    const [active, setActive] = useState<0 | 1>(0);
    const [tooClose, setTooClose] = useState(false);
    const nameOf = (player: MapPlayer) => player.label?.name ?? player.name ?? t.map.unnamed(player.netId);
    const update = (index: 0 | 1, mark: Mark) => {
        const next: [Mark, Mark] = [...marks];
        next[index] = mark;
        setMarks(next);
        setTooClose(false);
    };
    const pick = (pixel: { x: number; y: number }) => {
        update(active, { ...marks[active], pixel });
        if (active === 0) {
            setActive(1);
        }
    };
    const ready = marks.every((mark) => mark.world !== null && mark.pixel !== null);
    return (
        <div className="flex flex-col gap-3">
            {players.length === 0 && <Notice>{words.noOneOnline}</Notice>}
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {([0, 1] as const).map((index) => {
                    const mark = marks[index];
                    return (
                        <fieldset
                            key={index}
                            className={cn(
                                'flex min-w-0 flex-col gap-2 rounded-box border p-3',
                                active === index ? 'border-accent bg-accent-soft' : 'border-line',
                            )}
                        >
                            <legend className="sr-only">{words.spot(index + 1)}</legend>
                            <span className="text-ui font-medium text-ink">{words.spot(index + 1)}</span>
                            <div className="relative">
                                <select
                                    aria-label={words.pick}
                                    className={cn(inputClass, 'appearance-none pr-9')}
                                    value={mark.player ?? ''}
                                    onChange={(event) => {
                                        const player = players.find(
                                            (each) => String(each.netId) === event.target.value,
                                        );
                                        update(index, {
                                            ...mark,
                                            player: player?.netId ?? null,
                                            world: player === undefined ? null : { x: player.x, y: player.y },
                                        });
                                        setActive(index);
                                    }}
                                >
                                    <option value="">{words.pickNobody}</option>
                                    {players.map((player) => (
                                        <option key={player.netId} value={player.netId}>
                                            {words.standsAt(
                                                nameOf(player),
                                                player.x.toFixed(1),
                                                player.y.toFixed(1),
                                            )}
                                        </option>
                                    ))}
                                </select>
                                <ChevronDown
                                    size={16}
                                    strokeWidth={1.5}
                                    className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-ink-3"
                                    aria-hidden="true"
                                />
                            </div>
                            <span className="font-mono text-small text-ink-3">
                                {mark.pixel === null
                                    ? words.notClicked
                                    : words.onImage(String(mark.pixel.x), String(mark.pixel.y))}
                            </span>
                        </fieldset>
                    );
                })}
            </div>
            <p className="text-small text-ink-3">{words.clickWhere}</p>
            {drawn.pyramid !== null || drawn.url !== null ? (
                <SpotPicker
                    image={image}
                    pyramid={drawn.pyramid}
                    url={drawn.url}
                    marks={marks}
                    onPick={pick}
                />
            ) : (
                drawn.cutting && <Notice>{t.map.cutting}</Notice>
            )}
            {tooClose && <FieldError>{words.tooClose}</FieldError>}
            <Button
                className="self-start"
                disabled={!ready}
                onClick={() => {
                    const [first, second] = marks;
                    if (
                        first.world === null ||
                        first.pixel === null ||
                        second.world === null ||
                        second.pixel === null
                    ) {
                        return;
                    }
                    const spots: [Spot, Spot] = [
                        { world: first.world, pixel: first.pixel },
                        { world: second.world, pixel: second.pixel },
                    ];
                    const bounds = boundsFrom(spots[0], spots[1], image.width, image.height);
                    if (bounds === null) {
                        setTooClose(true);
                        return;
                    }
                    onPlaced(bounds);
                }}
            >
                {words.apply}
            </Button>
        </div>
    );
}

/**
 * The image to click on, as wide as there is room for and in its own proportions, from the tiles as
 * fine as that when it has them: a spot is read in the pixels of the image at its own size.
 */
function SpotPicker({
    image,
    pyramid,
    url,
    marks,
    onPick,
}: {
    image: MapImage;
    pyramid: Pyramid | null;
    url: string | null;
    marks: [Mark, Mark];
    onPick: (pixel: { x: number; y: number }) => void;
}) {
    const { t } = useI18n();
    const box = useRef<HTMLButtonElement>(null);
    const [size, setSize] = useState({ width: 0, height: 0 });
    useLayoutEffect(() => {
        const element = box.current;
        if (element === null) {
            return;
        }
        const observer = new ResizeObserver(([entry]) => {
            if (entry !== undefined) {
                setSize({ width: entry.contentRect.width, height: entry.contentRect.height });
            }
        });
        observer.observe(element);
        return () => observer.disconnect();
    }, []);
    const click = (event: MouseEvent<HTMLButtonElement>) => {
        const rect = event.currentTarget.getBoundingClientRect();
        onPick({
            x: Math.round(((event.clientX - rect.left) / rect.width) * image.width),
            y: Math.round(((event.clientY - rect.top) / rect.height) * image.height),
        });
    };
    return (
        <button
            ref={box}
            type="button"
            aria-label={t.settings.map.clickWhere}
            className="relative block w-full cursor-crosshair overflow-hidden rounded-box bg-surface-2 ring-1 ring-line"
            // The whole width, the height following: a cap would narrow a tall image, and a click on it land coarser.
            style={{ aspectRatio: `${image.width} / ${image.height}` }}
            onClick={click}
        >
            {pyramid !== null
                ? size.width > 0 && (
                      <ImageTiles
                          key={image.version}
                          pyramid={pyramid}
                          view={{ scale: size.width / image.width, x: 0, y: 0 }}
                          size={size}
                      />
                  )
                : url !== null && (
                      <img src={url} alt="" draggable={false} className="block size-full object-fill" />
                  )}
            {(['first', 'second'] as const).map((name, index) => {
                const mark = marks[index];
                return (
                    mark?.pixel != null && (
                        <span
                            key={name}
                            aria-hidden="true"
                            className="absolute grid size-5 -translate-1/2 place-items-center rounded-full border-2 border-surface bg-accent font-mono text-micro font-semibold text-on-accent"
                            style={{
                                left: `${(mark.pixel.x / image.width) * 100}%`,
                                top: `${(mark.pixel.y / image.height) * 100}%`,
                            }}
                        >
                            {index + 1}
                        </span>
                    )
                );
            })}
        </button>
    );
}
