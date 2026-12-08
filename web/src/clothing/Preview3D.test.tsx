/// <reference types="vitest/jsdom" />
import { act, cleanup, render, screen } from '@testing-library/react';
import { Group } from 'three';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { AssetsProject } from './AssetImage';
import { Preview3D, type PreviewLayer } from './Preview3D';

const models = vi.hoisted(() => ({ fails: false }));

vi.mock('three', async (actual) => ({
    ...(await actual<typeof import('three')>()),
    WebGLRenderer: class {
        domElement = document.createElement('canvas');
        outputColorSpace = '';
        setPixelRatio() {}
        setSize() {}
        render() {}
        dispose() {}
    },
}));

vi.mock('three/examples/jsm/controls/OrbitControls.js', async () => {
    const { Vector3 } = await import('three');
    return {
        OrbitControls: class {
            target = new Vector3();
            enableDamping = false;
            enablePan = false;
            autoRotate = false;
            autoRotateSpeed = 0;
            update() {}
            dispose() {}
        },
    };
});

vi.mock('../api/clothing', () => ({
    modelBytes: () =>
        models.fails ? Promise.reject(new Error('unreadable')) : Promise.resolve(new ArrayBuffer(8)),
    assetUrl: () => Promise.resolve('blob:texture'),
}));

vi.mock('./gltf', async (actual) => ({
    ...(await actual<typeof import('./gltf')>()),
    readModel: () => Promise.resolve({ root: new Group(), clips: [] }),
}));

const layer = (key: string, loads: boolean): PreviewLayer => ({
    key,
    load: () => (loads ? Promise.resolve(new ArrayBuffer(8)) : Promise.reject(new Error('unreadable'))),
    texture: null,
});

const stage = (layers: readonly PreviewLayer[]) => (
    <I18nProvider>
        <AssetsProject value="project-lab">
            <Preview3D
                model="model-jbib_000"
                texture={null}
                layers={layers}
                fallback={<span>flat picture</span>}
            />
        </AssetsProject>
    </I18nProvider>
);

const drawn = () => screen.findByRole('button', { name: en.clothing.preview.reset });

beforeEach(() => {
    models.fails = false;
    vi.stubGlobal(
        'ResizeObserver',
        class {
            observe() {}
            disconnect() {}
        },
    );
});

afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
});

describe('Preview3D', () => {
    it('should draw the garment when a garment worn with it does not load', async () => {
        render(stage([layer('outfit-lowr', false), layer('outfit-feet', true)]));

        expect(await drawn()).toBeTruthy();
        expect(screen.queryByText('flat picture')).toBeNull();
    });

    it('should draw again once what it is drawn with changes, after its model could not be read', async () => {
        models.fails = true;
        const { rerender } = render(stage([layer('outfit-lowr', true)]));
        expect(await screen.findByText('flat picture')).toBeTruthy();

        models.fails = false;
        await act(async () => {
            rerender(stage([]));
        });

        expect(await drawn()).toBeTruthy();
        expect(screen.queryByText('flat picture')).toBeNull();
    });
});
