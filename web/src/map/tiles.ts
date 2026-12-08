import type { MapBounds } from '../api/generated/MapBounds';
import type { MapImagery } from '../api/generated/MapImagery';

/** The styles of Rockstar's own map of GTA V, which its servers hold as tiles. */
export type TileStyle = Extract<MapImagery, 'atlas' | 'satellite' | 'roads'>;

export const TILE_STYLES: TileStyle[] = ['atlas', 'satellite', 'roads'];

export const isTileStyle = (imagery: MapImagery): imagery is TileStyle =>
    (TILE_STYLES as MapImagery[]).includes(imagery);

/** The name Rockstar's servers give each style. */
const SERVED_AS: Record<TileStyle, string> = { atlas: 'game', satellite: 'render', roads: 'print' };

/** The sea of each style, as its tiles paint it: it fills the map beyond them. */
export const SEA: Record<TileStyle, string> = { atlas: '#384950', satellite: '#0d2b4f', roads: '#4eb1d0' };

const TILE = 256;
/** The zoom the map's size and place are given at, and the deepest one the servers hold. */
const BASE_ZOOM = 4;
const MAX_ZOOM = 7;
/** At the base zoom the map is 8 tiles by 12. */
export const TILES_WORLD = { width: 8 * TILE, height: 12 * TILE };
/** Past this many tiles in view, a shallower zoom is drawn: no screen needs more. */
const MAX_TILES = 240;

/**
 * Where the map sits in the game: a position (x, y) falls on the pixel (KX·x + OX, KY·y + OY) of the
 * map at its base zoom, y growing to the south there and to the north in the game.
 */
const KX = 0.2231727578362635;
const OX = 941.1319005359636;
const KY = -0.2263214952251289;
const OY = 1903.7418159274296;

export const TILES_BOUNDS: MapBounds = {
    west: -OX / KX,
    east: (TILES_WORLD.width - OX) / KX,
    north: -OY / KY,
    south: (TILES_WORLD.height - OY) / KY,
};

export const tileUrl = (style: TileStyle, zoom: number, x: number, y: number) =>
    `https://s.rsg.sc/sc/images/games/GTAV/map/${SERVED_AS[style]}/${zoom}/${x}/${y}.jpg`;

/**
 * Square tiles of `tile` pixels, the world `width` by `height` pixels at the `base` zoom, each zoom
 * doubling the one before, up to `deepest`. Rockstar's tiles stay square past the map's edges;
 * the owner's image has narrower ones there, cut to it.
 */
export type Pyramid = {
    width: number;
    height: number;
    base: number;
    deepest: number;
    tile: number;
    cut: boolean;
    url: (zoom: number, x: number, y: number) => string;
};

/** Rockstar's map in one of its styles. */
export const rockstar = (style: TileStyle): Pyramid => ({
    ...TILES_WORLD,
    base: BASE_ZOOM,
    deepest: MAX_ZOOM,
    tile: TILE,
    cut: false,
    url: (zoom, x, y) => tileUrl(style, zoom, x, y),
});

/** A tile and the square it covers on the screen, edges rounded so that neighbours leave no seam. */
export type Tile = { key: string; url: string; left: number; top: number; width: number; height: number };

type View = { scale: number; x: number; y: number };
type Size = { width: number; height: number };

/** The zoom whose tiles are at least as fine as the screen, a little slack allowed, within what the pyramid holds. */
export const zoomFor = (scale: number, pixelRatio: number, pyramid: Pyramid = rockstar('atlas')) =>
    Math.min(pyramid.deepest, Math.max(0, pyramid.base + Math.ceil(Math.log2(scale * pixelRatio) - 0.3)));

/** A tile of `zoom` placed on the screen. */
const place = (pyramid: Pyramid, zoom: number, x: number, y: number, view: View): Tile => {
    // What one tile of this zoom spans, in pixels of the base zoom.
    const span = pyramid.tile * 2 ** (pyramid.base - zoom);
    const right = pyramid.cut ? Math.min((x + 1) * span, pyramid.width) : (x + 1) * span;
    const bottom = pyramid.cut ? Math.min((y + 1) * span, pyramid.height) : (y + 1) * span;
    const left = Math.round(view.x + x * span * view.scale);
    const top = Math.round(view.y + y * span * view.scale);
    return {
        key: `${zoom}/${x}/${y}`,
        url: pyramid.url(zoom, x, y),
        left,
        top,
        width: Math.round(view.x + right * view.scale) - left,
        height: Math.round(view.y + bottom * view.scale) - top,
    };
};

/** The tiles of `zoom` that show in the view, each placed on the screen. */
export const tilesAt = (pyramid: Pyramid, zoom: number, view: View, size: Size): Tile[] => {
    const span = pyramid.tile * 2 ** (pyramid.base - zoom);
    const columns = Math.ceil(pyramid.width / span);
    const rows = Math.ceil(pyramid.height / span);
    const first = (edge: number) => Math.max(0, Math.floor(-edge / view.scale / span));
    const last = (edge: number, length: number, count: number) =>
        Math.min(count - 1, Math.floor((length - edge) / view.scale / span));
    const tiles: Tile[] = [];
    for (let y = first(view.y); y <= last(view.y, size.height, rows); y += 1) {
        for (let x = first(view.x); x <= last(view.x, size.width, columns); x += 1) {
            tiles.push(place(pyramid, zoom, x, y, view));
        }
    }
    return tiles;
};

/**
 * What the map draws of a pyramid: the whole map as its one shallowest tile, which is there at once
 * and under everything, then the tiles of the zoom the view calls for.
 */
export const pyramidTiles = (
    pyramid: Pyramid,
    view: View,
    size: Size,
    pixelRatio: number,
): { under: Tile; over: Tile[]; zoom: number } => {
    let zoom = zoomFor(view.scale, pixelRatio, pyramid);
    let over = zoom === 0 ? [] : tilesAt(pyramid, zoom, view, size);
    while (over.length > MAX_TILES && zoom > 1) {
        zoom -= 1;
        over = tilesAt(pyramid, zoom, view, size);
    }
    return { under: place(pyramid, 0, 0, 0, view), over, zoom };
};

/** What the map draws of a style of Rockstar's map. */
export const tilesIn = (style: TileStyle, view: View, size: Size, pixelRatio: number) =>
    pyramidTiles(rockstar(style), view, size, pixelRatio);
