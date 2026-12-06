/// <reference types="vitest/jsdom" />
import { cleanup, fireEvent, render } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../i18n/I18nProvider';
import { PlacesGrid, type Place } from './PlacesGrid';
import { NOTHING, type Selection } from './selection';

const PLACES: Place[] = [
    { position: 0, kind: 'garment', label: 'Oversized tee', thumb: null },
    { position: 1, kind: 'reserved', label: null, thumb: null },
    { position: 2, kind: 'free', label: null, thumb: null },
    { position: 3, kind: 'free', label: null, thumb: null },
];

function Harness({ onOpen }: { onOpen: (position: number) => void }) {
    const [selection, setSelection] = useState<Selection>(NOTHING);
    return (
        <I18nProvider>
            <PlacesGrid
                label="Tops"
                places={PLACES}
                selection={selection}
                onSelect={setSelection}
                onOpen={onOpen}
            />
        </I18nProvider>
    );
}

describe('PlacesGrid', () => {
    afterEach(cleanup);

    it('should name each place by its number and what holds it', () => {
        const { getAllByRole } = render(<Harness onOpen={() => {}} />);

        expect(getAllByRole('button').map((place) => place.getAttribute('aria-label'))).toEqual([
            'Place 000, Oversized tee',
            'Place 001, Reserved',
            'Place 002, Free',
            'Place 003, Free',
        ]);
    });

    it('should pick a range of places, and open only a garment', () => {
        const onOpen = vi.fn();
        const { getAllByRole } = render(<Harness onOpen={onOpen} />);
        const places = getAllByRole('button');
        const [garment, , free, last] = places;
        if (garment === undefined || free === undefined || last === undefined) {
            throw new Error('four places');
        }

        fireEvent.click(free);
        fireEvent.click(last, { shiftKey: true });
        expect(places.filter((place) => place.getAttribute('aria-pressed') === 'true')).toEqual([free, last]);
        fireEvent.keyDown(free, { key: 'Enter' });
        expect(onOpen).not.toHaveBeenCalled();
        fireEvent.doubleClick(garment);
        expect(onOpen).toHaveBeenCalledWith(0);
    });
});
