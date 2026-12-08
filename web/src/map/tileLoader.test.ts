import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { TileLoader } from './tileLoader';

/** A fetch that answers when told, and remembers what it was asked and what was aborted. */
const server = () => {
    const pending = new Map<string, { resolve: () => void; reject: () => void; signal: AbortSignal }>();
    const asked: string[] = [];
    const fetchTile = (path: string, signal: AbortSignal) =>
        new Promise<Blob>((resolve, reject) => {
            asked.push(path);
            pending.set(path, {
                resolve: () => resolve(new Blob([path])),
                reject: () => reject(new Error(path)),
                signal,
            });
            signal.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')));
        });
    const answer = async (path: string, ok = true) => {
        const call = pending.get(path)!;
        pending.delete(path);
        if (ok) {
            call.resolve();
        } else {
            call.reject();
        }
        await new Promise((resume) => setTimeout(resume, 0));
    };
    return { fetchTile, asked, pending, answer };
};

describe('TileLoader', () => {
    let made: string[];
    let revoked: string[];

    beforeEach(() => {
        made = [];
        revoked = [];
        vi.stubGlobal(
            'URL',
            class extends URL {
                static override createObjectURL() {
                    made.push(`blob:${made.length + 1}`);
                    return made.at(-1)!;
                }
                static override revokeObjectURL(url: string) {
                    revoked.push(url);
                }
            },
        );
    });

    afterEach(() => {
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('should fetch a few tiles at a time, those asked first coming first', async () => {
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 2);
        const changed = vi.fn();
        loader.subscribe(changed);

        loader.want(['a', 'b', 'c', 'd']);
        expect(tiles.asked).toEqual(['a', 'b']);
        await tiles.answer('a');

        expect(tiles.asked).toEqual(['a', 'b', 'c']);
        expect(loader.url('a')).toBe('blob:1');
        expect(loader.url('c')).toBeUndefined();
        expect(changed).toHaveBeenCalledTimes(1);
        expect(loader.version()).toBe(1);
    });

    it('should stop fetching a tile no longer in view, and fetch it again once it is back', async () => {
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 2);

        loader.want(['a', 'b']);
        loader.want(['c']);

        expect(tiles.pending.get('a')!.signal.aborted).toBe(true);
        expect(tiles.pending.get('b')!.signal.aborted).toBe(true);
        expect(tiles.asked).toEqual(['a', 'b', 'c']);
        loader.want(['a', 'c']);
        expect(tiles.asked).toEqual(['a', 'b', 'c', 'a']);
    });

    it('should not ask again at once for a tile that failed', async () => {
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 2);

        loader.want(['a']);
        await tiles.answer('a', false);
        loader.want(['a', 'b']);

        expect(tiles.asked).toEqual(['a', 'b']);
        expect(loader.url('a')).toBeUndefined();
    });

    it('should ask again after a pause for a tile that failed while it is in view, the pause doubling', async () => {
        vi.useFakeTimers();
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 2, 400, 1_000);
        const fail = async (path: string) => {
            tiles.pending.get(path)!.reject();
            await vi.advanceTimersByTimeAsync(0);
        };

        loader.want(['a', 'b']);
        await fail('a');
        await fail('b');
        loader.want(['a']);
        expect(tiles.asked).toEqual(['a', 'b']);

        // Observer is still away: a, the only one in view, fails again, and the pause doubles.
        await vi.advanceTimersByTimeAsync(1_000);
        expect(tiles.asked).toEqual(['a', 'b', 'a']);
        await fail('a');
        await vi.advanceTimersByTimeAsync(1_000);
        expect(tiles.asked).toEqual(['a', 'b', 'a']);
        await vi.advanceTimersByTimeAsync(1_000);
        expect(tiles.asked).toEqual(['a', 'b', 'a', 'a']);

        tiles.pending.get('a')!.resolve();
        await vi.advanceTimersByTimeAsync(0);
        expect(loader.url('a')).toBe('blob:1');
        loader.close();
    });

    it('should let go of the tiles out of view longest past what it keeps, never one in view', async () => {
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 6, 2);

        loader.want(['a', 'b']);
        await tiles.answer('a');
        await tiles.answer('b');
        loader.want(['c', 'a']);
        await tiles.answer('c');

        expect(revoked).toEqual(['blob:2']);
        expect(loader.url('b')).toBeUndefined();
        expect(loader.url('a')).toBe('blob:1');
        expect(loader.url('c')).toBe('blob:3');
    });

    it('should let every tile go once closed, fetch nothing more, and fetch what is in view once open again', async () => {
        const tiles = server();
        const loader = new TileLoader(tiles.fetchTile, 1);
        loader.want(['a', 'b']);
        await tiles.answer('a');

        loader.close();
        loader.want(['c']);

        expect(revoked).toEqual(['blob:1']);
        expect(loader.url('a')).toBeUndefined();
        expect(tiles.pending.get('b')!.signal.aborted).toBe(true);
        expect(tiles.asked).toEqual(['a', 'b']);
        loader.open();
        expect(tiles.asked).toEqual(['a', 'b', 'c']);
    });
});
