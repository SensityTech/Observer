/// <reference types="vitest/jsdom" />
import { cleanup, fireEvent, render } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../i18n/I18nProvider';
import { GarmentGrid, type GridGarment } from './GarmentGrid';
import { NOTHING, type Selection } from './selection';

const garment = (position: number, more: Partial<GridGarment> = {}): GridGarment => ({
    id: `g${position}`,
    position,
    label: `Garment ${position}`,
    thumb: null,
    reserved: false,
    textures: 3,
    mark: null,
    finding: null,
    ...more,
});

const GARMENTS = [
    garment(0),
    garment(1, { mark: 'new' }),
    garment(2, { reserved: true }),
    garment(3, { finding: 'error' }),
];

function Harness({ onOpen }: { onOpen: (id: string) => void }) {
    const [selection, setSelection] = useState<Selection>(NOTHING);
    return (
        <I18nProvider>
            <GarmentGrid
                label="Tops"
                garments={GARMENTS}
                selection={selection}
                onSelect={setSelection}
                onOpen={onOpen}
            />
        </I18nProvider>
    );
}

const cards = (getAllByRole: (role: string) => HTMLElement[]) => getAllByRole('button');
const selected = (options: HTMLElement[]) =>
    options
        .filter((option) => option.getAttribute('aria-pressed') === 'true')
        .map((option) => option.dataset.id);
const at = (options: HTMLElement[], index: number) => {
    const option = options[index];
    if (option === undefined) {
        throw new Error(`no card ${index}`);
    }
    return option;
};

describe('GarmentGrid', () => {
    afterEach(cleanup);

    it('should say each card: its place, name, textures, mark and finding', () => {
        const { getAllByRole } = render(<Harness onOpen={() => {}} />);
        const names = cards(getAllByRole).map((option) => option.getAttribute('aria-label'));

        expect(names).toEqual([
            '000, Garment 0, 3 textures',
            '001, Garment 1, 3 textures, New',
            '002, Reserved place',
            '003, Garment 3, 3 textures, Has an error',
        ]);
    });

    it('should select with a click, add with Ctrl and range with Shift', () => {
        const { getAllByRole } = render(<Harness onOpen={() => {}} />);
        const options = cards(getAllByRole);

        fireEvent.click(at(options, 1));
        expect(selected(options)).toEqual(['g1']);
        fireEvent.click(at(options, 3), { ctrlKey: true });
        expect(selected(options)).toEqual(['g1', 'g3']);
        fireEvent.click(at(options, 0));
        fireEvent.click(at(options, 2), { shiftKey: true });
        expect(selected(options)).toEqual(['g0', 'g1', 'g2']);
    });

    it('should move with the arrows, select the slot with Ctrl A, and open with Enter', () => {
        const onOpen = vi.fn();
        const { getAllByRole } = render(<Harness onOpen={onOpen} />);
        const options = cards(getAllByRole);

        expect(at(options, 0).tabIndex).toBe(0);
        fireEvent.keyDown(at(options, 0), { key: 'ArrowRight' });
        expect(selected(options)).toEqual(['g1']);
        expect(document.activeElement).toBe(at(options, 1));
        fireEvent.keyDown(at(options, 1), { key: 'End', shiftKey: true });
        expect(selected(options)).toEqual(['g1', 'g2', 'g3']);
        fireEvent.keyDown(at(options, 3), { key: 'a', ctrlKey: true });
        expect(selected(options)).toEqual(['g0', 'g1', 'g2', 'g3']);
        fireEvent.keyDown(at(options, 3), { key: 'Enter' });
        expect(onOpen).toHaveBeenCalledWith('g3');
    });
});
