/// <reference types="vitest/jsdom" />
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../i18n/I18nProvider';
import { letterOf, moveTo, TextureList, type ListedTexture } from './TextureList';

const texture = (id: string, more: Partial<ListedTexture> = {}): ListedTexture => ({
    id,
    name: `jbib_diff_011_${id}_uni`,
    detail: '1024 × 1024 · BC7',
    warn: false,
    thumb: null,
    dummy: false,
    ...more,
});

const TEXTURES = [texture('a'), texture('b', { dummy: true }), texture('c', { warn: true })];

const list = (handlers: Partial<Parameters<typeof TextureList>[0]> = {}) =>
    render(
        <I18nProvider>
            <TextureList
                textures={TEXTURES}
                shown="a"
                onShow={() => {}}
                onMove={() => {}}
                onRemove={() => {}}
                onFiles={() => {}}
                {...handlers}
            />
        </I18nProvider>,
    );

describe('TextureList', () => {
    afterEach(cleanup);

    it('should letter the textures by their place, a held letter included', () => {
        const { getAllByRole } = list();
        const rows = getAllByRole('button', { pressed: undefined }).filter((button) =>
            button.hasAttribute('data-row'),
        );

        expect(rows.map((row) => row.textContent)).toEqual([
            'Texture a: jbib_diff_011_a_uni1024 × 1024 · BC7',
            'Texture b: Held letter, no file1024 × 1024 · BC7',
            'Texture c: jbib_diff_011_c_uni1024 × 1024 · BC7',
        ]);
        expect(rows[0]?.getAttribute('aria-pressed')).toBe('true');
    });

    it('should move a texture with Alt and the arrows, and remove one by its letter', () => {
        const onMove = vi.fn();
        const onRemove = vi.fn();
        const { getAllByRole, getByRole } = list({ onMove, onRemove });
        const rows = getAllByRole('button').filter((button) => button.hasAttribute('data-row'));

        fireEvent.keyDown(rows[1] ?? document.body, { key: 'ArrowUp', altKey: true });
        expect(onMove).toHaveBeenCalledWith(1, 0);
        fireEvent.keyDown(rows[0] ?? document.body, { key: 'ArrowUp', altKey: true });
        expect(onMove).toHaveBeenCalledTimes(1);
        fireEvent.click(getByRole('button', { name: 'Remove texture c' }));
        expect(onRemove).toHaveBeenCalledWith('c');
    });

    it('should land a dragged texture where the line shows', () => {
        expect(moveTo(4, 2)).toBe(2);
        expect(moveTo(0, 3)).toBe(2);
        expect(moveTo(2, 3)).toBe(2);
        expect(letterOf(25)).toBe('z');
    });
});
