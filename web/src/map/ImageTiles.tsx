import { useEffect, useState, useSyncExternalStore } from 'react';

import type { MapImage } from '../api/generated/MapImage';
import { fetchMapTile, mapTilePath } from '../api/map';
import { TileLoader } from './tileLoader';
import { pyramidTiles, tilesAt, type Pyramid } from './tiles';

type View = { scale: number; x: number; y: number };
type Size = { width: number; height: number };

/** The owner's image as Observer cut it: the image at its own size at the deepest zoom. */
export const imagePyramid = (image: MapImage, tiles: { deepest: number; size: number }): Pyramid => ({
    width: image.width,
    height: image.height,
    base: tiles.deepest,
    deepest: tiles.deepest,
    tile: tiles.size,
    cut: true,
    url: (zoom, x, y) => mapTilePath(image.version, zoom, x, y),
});

/**
 * The owner's image as the tiles it was cut into, only those in view fetched. While the finer
 * ones come, the coarser ones already there show under them.
 */
export function ImageTiles({ pyramid, view, size }: { pyramid: Pyramid; view: View; size: Size }) {
    // One loader for each image: the map keys this by the image's version.
    const [loader] = useState(() => new TileLoader(fetchMapTile));
    useEffect(() => {
        loader.open();
        return () => loader.close();
    }, [loader]);
    return <Drawn loader={loader} pyramid={pyramid} view={view} size={size} />;
}

function Drawn({
    loader,
    pyramid,
    view,
    size,
}: {
    loader: TileLoader;
    pyramid: Pyramid;
    view: View;
    size: Size;
}) {
    useSyncExternalStore(loader.subscribe, loader.version);
    const { under, over, zoom } = pyramidTiles(pyramid, view, size, window.devicePixelRatio || 1);
    const wanted = [under, ...over].map((tile) => tile.url).join('\n');
    useEffect(() => {
        loader.want(wanted.split('\n'));
    }, [loader, wanted]);
    const coarser = zoom > 1 ? tilesAt(pyramid, zoom - 1, view, size) : [];
    return (
        <div aria-hidden="true" className="pointer-events-none absolute inset-0">
            {[under, ...coarser, ...over].map((tile) => {
                const src = loader.url(tile.url);
                return (
                    src !== undefined && (
                        <img
                            key={tile.key}
                            src={src}
                            alt=""
                            draggable={false}
                            decoding="async"
                            className="absolute block max-w-none"
                            style={{ left: tile.left, top: tile.top, width: tile.width, height: tile.height }}
                        />
                    )
                );
            })}
        </div>
    );
}
