import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { PersonStanding } from 'lucide-react';

import { useState } from 'react';

import { clothingSettingsQuery, pedBody, pedQuery, type PedClipChoice } from '../api/clothing';
import type { PedClip } from '../api/generated/clothing/PedClip';
import type { Gender } from '../api/generated/clothing/Gender';
import type { Slot } from '../api/generated/clothing/Slot';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useClothingFeatures } from './features';
import type { PreviewLayer } from './Preview3D';

const NONE: readonly PreviewLayer[] = [];

/**
 * The freemode ped garments are drawn on, once the settings allow it and the owner sent its files:
 * the body wears its first part of each slot, but in the garments' own slots, which they take.
 */
export function usePedLayers(gender: Gender, slots: readonly Slot[]) {
    const settings = useQuery(clothingSettingsQuery);
    const allowed = settings.data?.pedPreview === true;
    const ped = useQuery({ ...pedQuery(gender), enabled: allowed });
    const features = useClothingFeatures();
    const [picked, setPicked] = useState<PedClipChoice | null>(null);
    const available = allowed && ped.data?.skeleton === true;
    const missing = allowed && ped.data?.skeleton === false;
    const on = available && features.isOn('ped');
    const firsts = new Map<Slot, number>();
    for (const part of ped.data?.parts ?? []) {
        if (!slots.includes(part.slot) && (firsts.get(part.slot) ?? Infinity) > part.number) {
            firsts.set(part.slot, part.number);
        }
    }
    const parts = [...firsts].map(([part, number]) => `${part}_${String(number).padStart(3, '0')}`);
    const clips = on ? (ped.data?.clips ?? []) : [];
    const clip =
        picked === null
            ? null
            : (clips.find((one) => one.file === picked.file && one.name === picked.name) ?? null);
    const playing: PedClipChoice | null = clip === null ? null : { name: clip.name, file: clip.file };
    const key = `ped-${gender}-${parts.join(',')}-${playing === null ? '' : `${playing.file}#${playing.name}`}`;
    return {
        clips,
        clip: playing,
        pick: setPicked,
        available,
        missing,
        on,
        gender: on ? gender : null,
        toggle: () => features.set('ped', !on),
        layers: on ? [{ key, load: () => pedBody(gender, parts, playing), texture: null }] : NONE,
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
                    'inline-flex min-h-8 items-center gap-1.5 rounded-sm border border-dashed py-1 border-line-strong bg-[color-mix(in_srgb,var(--surface)_85%,transparent)] px-2.5 text-small text-ink-2 backdrop-blur-sm hover:text-ink',
                    className,
                )}
            >
                <PersonStanding size={16} aria-hidden="true" className="flex-none" />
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

/** The ped's switch and the clip it plays, when the settings allow the ped; nothing otherwise. */
export function PedControls({ ped }: { ped: ReturnType<typeof usePedLayers> }) {
    if (!ped.available && !ped.missing) {
        return null;
    }
    return (
        <>
            <PedToggle on={ped.on} missing={ped.missing} onToggle={ped.toggle} />
            <ClipPicker clips={ped.clips} clip={ped.clip} onPick={ped.pick} />
        </>
    );
}

/** The clip the ped plays under the garment, picked among the ones the owner sent. */
export function ClipPicker({
    clips,
    clip,
    onPick,
}: {
    clips: readonly PedClip[];
    clip: PedClipChoice | null;
    onPick: (clip: PedClipChoice | null) => void;
}) {
    const { t } = useI18n();
    const words = t.clothing.preview;
    if (clips.length === 0) {
        return null;
    }
    const value = clip === null ? '' : `${clip.file}#${clip.name}`;
    return (
        <select
            aria-label={words.clip}
            value={value}
            onChange={(event) => {
                const found = clips.find((one) => `${one.file}#${one.name}` === event.currentTarget.value);
                onPick(found === undefined ? null : { name: found.name, file: found.file });
            }}
            className="h-8 max-w-52 truncate rounded-sm border border-line-strong bg-[color-mix(in_srgb,var(--surface)_85%,transparent)] px-2 text-small backdrop-blur-sm"
        >
            <option value="">{words.noClip}</option>
            {clips.map((one) => (
                <option key={`${one.file}#${one.name}`} value={`${one.file}#${one.name}`}>
                    {`${one.name} · ${(one.milliseconds / 1000).toFixed(1)}s${one.boundPercent < 80 ? ` · ${one.boundPercent}%` : ''}`}
                </option>
            ))}
        </select>
    );
}
