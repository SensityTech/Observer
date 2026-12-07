/// <reference types="vitest/jsdom" />
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Item } from '../api/generated/clothing/Item';
import { I18nProvider } from '../i18n/I18nProvider';
import { DuplicatesView } from './DuplicatesView';

const item = (id: string, asset: string) =>
    ({
        id,
        label: id,
        kind: 'drawable',
        asset,
        packId: 'p',
        gender: 'male',
        slot: 'jbib',
        setAside: null,
        textures: [],
        tags: [],
    }) as unknown as Item;

const view = (items: Item[]) =>
    ({
        project: { items, packs: [{ id: 'p', name: 'pack' }], duplicateExclusions: [] },
        positions: {},
        facts: {},
    }) as unknown as ClothingProjectView;

const show = (items: Item[]) =>
    render(
        <I18nProvider>
            <DuplicatesView view={view(items)} readOnly onEdit={() => {}} onOpen={() => {}} />
        </I18nProvider>,
    );

afterEach(cleanup);

describe('DuplicatesView', () => {
    it('should show the first garments of a large group until it is unfolded', () => {
        show(Array.from({ length: 9 }, (_, index) => item(`g${index}`, 'shared')));

        expect(screen.getAllByRole('button', { name: /^g\d/ })).toHaveLength(6);
        fireEvent.click(screen.getByRole('button', { name: 'Show all 9' }));

        expect(screen.getAllByRole('button', { name: /^g\d/ })).toHaveLength(9);
    });

    it('should list forty groups at a time', () => {
        show(Array.from({ length: 90 }, (_, index) => item(`g${index}`, `model-${Math.floor(index / 2)}`)));

        expect(screen.getAllByRole('region', { name: /^The same model/ })).toHaveLength(40);
        fireEvent.click(screen.getByRole('button', { name: 'Show 5 more groups' }));

        expect(screen.getAllByRole('region', { name: /^The same model/ })).toHaveLength(45);
    });
});
