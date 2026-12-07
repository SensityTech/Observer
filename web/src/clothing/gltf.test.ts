import { Mesh, MeshStandardMaterial } from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { readModel } from './gltf';

const IMAGE = 'blob:http://127.0.0.1/ped-skin';

const pad = (length: number) => Math.ceil(length / 4) * 4;

/** One textured triangle whose image lives in the binary chunk, as the server's models carry theirs. */
const texturedTriangle = (): ArrayBuffer => {
    const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]);
    const uvs = new Float32Array([0, 0, 1, 0, 0, 1]);
    const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    const binary = new Uint8Array(positions.byteLength + uvs.byteLength + png.byteLength);
    binary.set(new Uint8Array(positions.buffer), 0);
    binary.set(new Uint8Array(uvs.buffer), positions.byteLength);
    binary.set(png, positions.byteLength + uvs.byteLength);
    const json = {
        asset: { version: '2.0' },
        scene: 0,
        scenes: [{ nodes: [0] }],
        nodes: [{ mesh: 0, name: 'uppr_000_lod0_model0' }],
        meshes: [{ primitives: [{ attributes: { POSITION: 0, TEXCOORD_0: 1 }, material: 0 }] }],
        materials: [{ pbrMetallicRoughness: { baseColorTexture: { index: 0 } } }],
        textures: [{ source: 0 }],
        images: [{ bufferView: 2, mimeType: 'image/png' }],
        accessors: [
            { bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 0, 0], max: [1, 1, 0] },
            { bufferView: 1, componentType: 5126, count: 3, type: 'VEC2' },
        ],
        bufferViews: [
            { buffer: 0, byteOffset: 0, byteLength: positions.byteLength },
            { buffer: 0, byteOffset: positions.byteLength, byteLength: uvs.byteLength },
            { buffer: 0, byteOffset: positions.byteLength + uvs.byteLength, byteLength: png.byteLength },
        ],
        buffers: [{ byteLength: binary.byteLength }],
    };
    const text = new TextEncoder().encode(JSON.stringify(json));
    const jsonLength = pad(text.byteLength);
    const binaryLength = pad(binary.byteLength);
    const total = 12 + 8 + jsonLength + 8 + binaryLength;
    const out = new ArrayBuffer(total);
    const view = new DataView(out);
    const bytes = new Uint8Array(out);
    view.setUint32(0, 0x46546c67, true);
    view.setUint32(4, 2, true);
    view.setUint32(8, total, true);
    view.setUint32(12, jsonLength, true);
    view.setUint32(16, 0x4e4f534a, true);
    bytes.fill(0x20, 20, 20 + jsonLength);
    bytes.set(text, 20);
    view.setUint32(20 + jsonLength, binaryLength, true);
    view.setUint32(24 + jsonLength, 0x004e4942, true);
    bytes.set(binary, 28 + jsonLength);
    return out;
};

describe('readModel', () => {
    const objectUrls = Object.getOwnPropertyDescriptors(URL);

    afterEach(() => {
        vi.restoreAllMocks();
        vi.unstubAllGlobals();
        for (const name of ['createObjectURL', 'revokeObjectURL'] as const) {
            const kept = objectUrls[name];
            if (kept === undefined) {
                Reflect.deleteProperty(URL, name);
            } else {
                Object.defineProperty(URL, name, kept);
            }
        }
    });

    it('wears the images a model carries though the panel refuses to fetch blob URLs', async () => {
        vi.stubGlobal('createImageBitmap', vi.fn());
        const fetched = vi.fn(() => Promise.reject(new TypeError('Refused to connect: connect-src')));
        vi.stubGlobal('fetch', fetched);
        Object.defineProperty(URL, 'createObjectURL', { configurable: true, value: () => IMAGE });
        Object.defineProperty(URL, 'revokeObjectURL', { configurable: true, value: () => {} });
        const shown: string[] = [];
        vi.spyOn(HTMLImageElement.prototype, 'src', 'set').mockImplementation(function (
            this: HTMLImageElement,
            url: string,
        ) {
            shown.push(url);
            setTimeout(() => this.dispatchEvent(new Event('load')));
        });

        const { root } = await readModel(texturedTriangle());

        const mesh = root.getObjectByName('uppr_000_lod0_model0');
        expect(mesh).toBeInstanceOf(Mesh);
        const material = (mesh as Mesh).material as MeshStandardMaterial;
        expect(material.map?.image).toBeInstanceOf(HTMLImageElement);
        expect(shown).toEqual([IMAGE]);
        expect(fetched).not.toHaveBeenCalled();
    });
});
