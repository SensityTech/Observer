/** The longest pause before tiles that failed are asked for again. */
const LONGEST_PAUSE = 60_000;

/**
 * The tiles of the owner's image, fetched with the session key as `blob:` addresses: a few at a
 * time, the ones in view in the order asked, a tile no longer in view no longer fetched. What it
 * keeps is bounded: past `keep`, the tiles out of view longest are let go. A tile that failed is
 * asked for again after a pause, which doubles while tiles keep failing: Observer may be restarting.
 */
export class TileLoader {
    private readonly urls = new Map<string, string>();
    private readonly loading = new Map<string, AbortController>();
    private readonly failed = new Set<string>();
    private wanted = new Set<string>();
    private queue: string[] = [];
    private readonly listeners = new Set<() => void>();
    private changes = 0;
    private closed = false;
    private retry: ReturnType<typeof setTimeout> | undefined;
    private pause: number;

    constructor(
        private readonly fetchTile: (path: string, signal: AbortSignal) => Promise<Blob>,
        private readonly atOnce = 6,
        private readonly keep = 400,
        private readonly firstPause = 5_000,
    ) {
        this.pause = firstPause;
    }

    /** The tiles in view, the first to come first; any other is no longer fetched. */
    want(paths: readonly string[]) {
        this.wanted = new Set(paths);
        if (this.closed) {
            return;
        }
        for (const [path, controller] of this.loading) {
            if (!this.wanted.has(path)) {
                controller.abort();
                this.loading.delete(path);
            }
        }
        for (const path of paths) {
            const url = this.urls.get(path);
            if (url !== undefined) {
                // Seen again: the last to be let go.
                this.urls.delete(path);
                this.urls.set(path, url);
            }
        }
        this.queue = [...this.wanted].filter(
            (path) => !this.urls.has(path) && !this.loading.has(path) && !this.failed.has(path),
        );
        this.pump();
    }

    /** The tile's `blob:` address once it came. */
    url(path: string) {
        return this.urls.get(path);
    }

    subscribe = (listener: () => void) => {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    };

    /** Changes each time a tile comes, for `useSyncExternalStore`. */
    version = () => this.changes;

    /** Fetching again what is in view, after `close`. */
    open() {
        if (this.closed) {
            this.closed = false;
            this.want([...this.wanted]);
        }
    }

    /** Lets every tile go and fetches nothing more until `open`. */
    close() {
        this.closed = true;
        clearTimeout(this.retry);
        this.retry = undefined;
        this.failed.clear();
        for (const controller of this.loading.values()) {
            controller.abort();
        }
        this.loading.clear();
        this.queue = [];
        for (const url of this.urls.values()) {
            URL.revokeObjectURL(url);
        }
        this.urls.clear();
    }

    private pump() {
        while (this.loading.size < this.atOnce) {
            const path = this.queue.shift();
            if (path === undefined) {
                return;
            }
            this.start(path);
        }
    }

    private start(path: string) {
        const controller = new AbortController();
        this.loading.set(path, controller);
        this.fetchTile(path, controller.signal)
            .then((blob) => {
                if (this.closed || controller.signal.aborted) {
                    return;
                }
                this.urls.set(path, URL.createObjectURL(blob));
                this.pause = this.firstPause;
                this.letGo();
                this.changes += 1;
                for (const listener of this.listeners) {
                    listener();
                }
            })
            .catch(() => {
                if (!controller.signal.aborted && !this.closed) {
                    this.failed.add(path);
                    this.retryLater();
                }
            })
            .finally(() => {
                if (this.loading.get(path) === controller) {
                    this.loading.delete(path);
                }
                if (!this.closed) {
                    this.pump();
                }
            });
    }

    /** Asks again, after the pause, for the tiles that failed and are still in view. */
    private retryLater() {
        if (this.retry !== undefined) {
            return;
        }
        this.retry = setTimeout(() => {
            this.retry = undefined;
            this.failed.clear();
            this.want([...this.wanted]);
        }, this.pause);
        this.pause = Math.min(this.pause * 2, LONGEST_PAUSE);
    }

    /** The tiles out of view longest, past what it keeps. */
    private letGo() {
        for (const [path, url] of this.urls) {
            if (this.urls.size <= this.keep) {
                return;
            }
            if (!this.wanted.has(path)) {
                URL.revokeObjectURL(url);
                this.urls.delete(path);
            }
        }
    }
}
