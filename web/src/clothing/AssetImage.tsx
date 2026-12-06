import { createContext, useContext, useEffect, useRef, useState } from 'react';

import { assetUrl, type AssetFile } from '../api/clothing';
import { cn } from '../lib/cn';

/** The project the pictures of a page come from. */
export const AssetsProject = createContext<string | null>(null);

/**
 * A picture of a project's file, by its digest: fetched with the session key once it comes near
 * the screen, so that a slot of 128 garments asks only for what is seen. A `data:` URL shows as is.
 */
export function AssetImage({
    digest,
    file = 'thumb.png',
    size,
    className,
    fallback = null,
}: {
    digest: string | null;
    file?: AssetFile;
    size?: number;
    className?: string;
    fallback?: React.ReactNode;
}) {
    const project = useContext(AssetsProject);
    const holder = useRef<HTMLSpanElement>(null);
    const [loaded, setLoaded] = useState<{ digest: string; url: string } | null>(null);
    const [failed, setFailed] = useState<string | null>(null);
    const direct = digest?.startsWith('data:') === true ? digest : null;

    useEffect(() => {
        const at = holder.current;
        if (digest === null || direct !== null || project === null || at === null) {
            return;
        }
        let live = true;
        const seen = new IntersectionObserver(
            (entries) => {
                if (entries.some((entry) => entry.isIntersecting)) {
                    seen.disconnect();
                    assetUrl(project, digest, file, size)
                        .then((url) => live && setLoaded({ digest, url }))
                        .catch(() => live && setFailed(digest));
                }
            },
            { rootMargin: '300px' },
        );
        seen.observe(at);
        return () => {
            live = false;
            seen.disconnect();
        };
    }, [digest, direct, project, file, size]);

    const url = direct ?? (loaded !== null && loaded.digest === digest ? loaded.url : null);
    if (digest === null || failed === digest) {
        return <>{fallback}</>;
    }
    return url === null ? (
        <span ref={holder} aria-hidden="true" className={cn('animate-skeleton bg-surface-3', className)} />
    ) : (
        <img src={url} alt="" loading="lazy" draggable={false} className={className} />
    );
}
