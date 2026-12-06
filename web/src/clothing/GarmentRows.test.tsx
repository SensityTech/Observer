/// <reference types="vitest/jsdom" />
import { cleanup, fireEvent, render } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../i18n/I18nProvider';
import { GarmentRows, type RowGarment, type RowGroup } from './GarmentRows';
import { NOTHING, type Selection } from './selection';

const row = (id: string, position: number, more: Partial<RowGarment> = {}): RowGarment => ({
    id,
    position,
    label: `Garment ${id}`,
    thumb: null,
    reserved: false,
    textures: 2,
    mark: null,
    finding: null,
    weight: '4.4 MB',
    skin: 'u',
    ...more,
});

function Harness({ onMenu }: { onMenu?: (ids: string[]) => void }) {
    const [selection, setSelection] = useState<Selection>(NOTHING);
    const [folded, setFolded] = useState<Record<string, boolean>>({});
    const groups: RowGroup[] = [
        {
            key: 'jbib',
            name: 'Tops',
            code: 'jbib',
            count: 120,
            cap: 128,
            folded: folded.jbib ?? false,
            garments: [row('t0', 0), row('t1', 1, { reserved: true })],
        },
        {
            key: 'lowr',
            name: 'Legs',
            code: 'lowr',
            count: 1,
            cap: 128,
            folded: folded.lowr ?? false,
            garments: [row('l0', 0)],
        },
    ];
    return (
        <I18nProvider>
            <GarmentRows
                groups={groups}
                selection={selection}
                onSelect={setSelection}
                onOpen={() => {}}
                onFold={(key, fold) => setFolded((was) => ({ ...was, [key]: fold }))}
                onMenu={onMenu === undefined ? undefined : (ids) => onMenu(ids)}
            />
        </I18nProvider>
    );
}

describe('GarmentRows', () => {
    afterEach(cleanup);

    it('should head each slot as Vestium does, with the places left once few remain', () => {
        const { getAllByRole } = render(<Harness />);
        const headings = getAllByRole('button', { expanded: true }).map((heading) => heading.textContent);

        expect(headings).toEqual(['Tops (jbib) — 120/1288 left', 'Legs (lowr) — 1/128']);
    });

    it('should walk down through every slot shown, and skip a folded one', () => {
        const { getByRole, queryByRole } = render(<Harness />);

        const first = getByRole('button', { name: '000, Garment t0, 2 textures' });
        fireEvent.keyDown(first, { key: 'ArrowDown' });
        fireEvent.keyDown(getByRole('button', { name: '001, Reserved place' }), { key: 'ArrowDown' });
        expect(
            getByRole('button', { name: '000, Garment l0, 2 textures' }).getAttribute('aria-pressed'),
        ).toBe('true');

        fireEvent.click(getByRole('button', { name: /^Tops/ }));
        expect(queryByRole('button', { name: '000, Garment t0, 2 textures' })).toBeNull();
    });

    it('should act on the selection a right click lands in, or else on the row alone', () => {
        const onMenu = vi.fn();
        const { getByRole } = render(<Harness onMenu={onMenu} />);
        const top = getByRole('button', { name: '000, Garment t0, 2 textures' });
        const legs = getByRole('button', { name: '000, Garment l0, 2 textures' });

        fireEvent.click(top);
        fireEvent.click(legs, { ctrlKey: true });
        fireEvent.contextMenu(legs, { clientX: 40, clientY: 50 });
        expect(onMenu).toHaveBeenLastCalledWith(['t0', 'l0']);

        fireEvent.contextMenu(getByRole('button', { name: '001, Reserved place' }), {
            clientX: 40,
            clientY: 80,
        });
        expect(onMenu).toHaveBeenLastCalledWith(['t1']);
        expect(top.getAttribute('aria-pressed')).toBe('false');
    });
});
