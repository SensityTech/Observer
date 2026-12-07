import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { PersonStanding } from 'lucide-react';

import { clothingSettingsQuery, pedBody, pedQuery } from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import type { Slot } from '../api/generated/clothing/Slot';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useClothingFeatures } from './features';
import type { PreviewLayer } from './Preview3D';

const NONE: readonly PreviewLayer[] = [];

/**
 * The freemode ped a garment is drawn on, once the settings allow it and the owner sent its files:
 * the body wears its first part of each slot, but the garment's own, which the garment replaces.
 */
export function usePedLayers(gender: Gender, slot: Slot) {
    const settings = useQuery(clothingSettingsQuery);
    const allowed = settings.data?.pedPreview === true;
    const ped = useQuery({ ...pedQuery(gender), enabled: allowed });
    const features = useClothingFeatures();
    const available = allowed && ped.data?.skeleton === true;
    const missing = allowed && ped.data?.skeleton === false;
    const on = available && features.isOn('ped');
    const firsts = new Map<Slot, number>();
    for (const part of ped.data?.parts ?? []) {
        if (part.slot !== slot && (firsts.get(part.slot) ?? Infinity) > part.number) {
            firsts.set(part.slot, part.number);
        }
    }
    const parts = [...firsts].map(([part, number]) => `${part}_${String(number).padStart(3, '0')}`);
    const key = `ped-${gender}-${parts.join(',')}`;
    return {
        available,
        missing,
        on,
        gender: on ? gender : null,
        toggle: () => features.set('ped', !on),
        layers: on ? [{ key, load: () => pedBody(gender, parts), texture: null }] : NONE,
    };
}

/**
 * The switch over a garment's preview that puts it on the ped, or takes it off; while no ped was
 * sent, it says so and leads to the settings instead.
 */
export function PedToggle({
    on,
    missing = false,
    onToggle,
    className,
}: {
    on: boolean;
    missing?: boolean;
    onToggle: () => void;
    className?: string;
}) {
    const { t } = useI18n();
    if (missing) {
        return (
            <Link
                to="/settings/$category"
                params={{ category: 'clothing' }}
                className={cn(
                    'inline-flex h-8 items-center gap-1.5 rounded-sm border border-dashed border-line-strong bg-[color-mix(in_srgb,var(--surface)_85%,transparent)] px-2.5 text-small text-ink-2 backdrop-blur-sm hover:text-ink',
                    className,
                )}
            >
                <PersonStanding size={16} aria-hidden="true" />
                {t.clothing.preview.noPed}
            </Link>
        );
    }
    return (
        <button
            type="button"
            aria-pressed={on}
            title={t.clothing.preview.onPedAbout}
            onClick={onToggle}
            className={cn(
                'inline-flex h-8 items-center gap-1.5 rounded-sm border border-line-strong bg-[color-mix(in_srgb,var(--surface)_85%,transparent)] px-2.5 text-ui font-medium backdrop-blur-sm hover:bg-surface-2',
                on && 'border-transparent bg-accent text-on-accent hover:bg-accent',
                className,
            )}
        >
            <PersonStanding size={16} aria-hidden="true" />
            {t.clothing.preview.onPed}
        </button>
    );
}
