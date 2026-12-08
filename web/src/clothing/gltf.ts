import { Mesh, TextureLoader, type Material, type Object3D } from 'three';
import { GLTFLoader, type GLTFParser } from 'three/examples/jsm/loaders/GLTFLoader.js';

export const meshes = (root: Object3D) => {
    const found: Mesh[] = [];
    root.traverse((node) => {
        if (node instanceof Mesh) {
            found.push(node);
        }
    });
    return found;
};

export const materialsOf = (mesh: Mesh): Material[] =>
    Array.isArray(mesh.material) ? mesh.material : [mesh.material];

/**
 * The images a `.glb` carries read through an image element: three.js would fetch their `blob:` URLs,
 * which the panel's policy refuses to `connect-src` while it lets `img-src` show them.
 */
export const imagesThroughElements = (parser: GLTFParser) => {
    const loader = new TextureLoader(parser.options.manager);
    loader.setCrossOrigin(parser.options.crossOrigin);
    loader.setWithCredentials(parser.options.withCredentials);
    loader.setRequestHeader(parser.options.requestHeader);
    parser.textureLoader = loader;
    return { name: 'observer_images_through_elements' };
};

/** What each load gives, in order: one that fails is left out instead of failing the others. */
export const allThatLoad = async <T>(loads: readonly Promise<T>[]): Promise<T[]> =>
    (await Promise.allSettled(loads)).flatMap((result) =>
        result.status === 'fulfilled' ? [result.value] : [],
    );

/** A parsed glTF readied for the stage: GTA keeps ambient occlusion and wind in the vertex colours, not a tint. */
export const readModel = async (bytes: ArrayBuffer) => {
    const gltf = await new GLTFLoader().register(imagesThroughElements).parseAsync(bytes, '');
    for (const mesh of meshes(gltf.scene)) {
        for (const material of materialsOf(mesh)) {
            material.vertexColors = false;
            material.needsUpdate = true;
        }
    }
    return { root: gltf.scene, clips: gltf.animations };
};
