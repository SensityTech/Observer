import { useSyncExternalStore } from 'react';

/** The clothing tools the panel offers beyond Vestium's, each turned on or off in this browser. */
export const CLOTHING_FEATURES = ['search', 'batch', 'journal', 'gen9', 'ped'] as const;
export type ClothingFeature = (typeof CLOTHING_FEATURES)[number];

const KEY = 'observer.clothing.off';
const listeners = new Set<() => void>();

const readOff = (): string => {
    try {
        return localStorage.getItem(KEY) ?? '';
    } catch {
        return '';
    }
};

let snapshot = readOff();

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    const fromOtherTab = (event: StorageEvent) => {
        if (event.key === KEY) {
            snapshot = readOff();
            listener();
        }
    };
    window.addEventListener('storage', fromOtherTab);
    return () => {
        listeners.delete(listener);
        window.removeEventListener('storage', fromOtherTab);
    };
};

/** Tools off until someone turns them on. */
const OFF_FIRST: ReadonlySet<ClothingFeature> = new Set(['gen9', 'ped']);

/** Which clothing tools are on: each its default, until someone switches it. */
export function useClothingFeatures() {
    const off = useSyncExternalStore(subscribe, () => snapshot);
    const flipped = (feature: ClothingFeature) => off.split(',').includes(feature);
    const isOn = (feature: ClothingFeature) => flipped(feature) === OFF_FIRST.has(feature);
    const set = (feature: ClothingFeature, on: boolean) => {
        const next = CLOTHING_FEATURES.filter(
            (other) => (other === feature ? on : isOn(other)) === OFF_FIRST.has(other),
        ).join(',');
        try {
            localStorage.setItem(KEY, next);
        } catch {
            // Storage blocked: the choice lasts for this page only.
        }
        snapshot = next;
        for (const listener of listeners) {
            listener();
        }
    };
    return { isOn, set };
}
