import { Box, Pause, Play, RotateCcw } from 'lucide-react';
import { useContext, useEffect, useRef, useState } from 'react';
import {
    AmbientLight,
    Box3,
    DirectionalLight,
    Group,
    HemisphereLight,
    Material,
    Mesh,
    MeshStandardMaterial,
    PerspectiveCamera,
    Scene,
    SRGBColorSpace,
    TextureLoader,
    Vector3,
    WebGLRenderer,
    type Object3D,
    type Texture,
} from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';

import { assetUrl, modelBytes } from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import { Button } from '../components/Button';
import { useI18n } from '../i18n/I18nProvider';
import { useMedia } from '../lib/useMedia';
import { AssetsProject } from './AssetImage';

/** What the stage holds once the model is in: kept between renders, disposed on the way out. */
type Stage = {
    renderer: WebGLRenderer;
    camera: PerspectiveCamera;
    controls: OrbitControls;
    scene: Scene;
    model: Object3D | null;
    home: { position: Vector3; target: Vector3 } | null;
};

const meshes = (root: Object3D) => {
    const found: Mesh[] = [];
    root.traverse((node) => {
        if (node instanceof Mesh) {
            found.push(node);
        }
    });
    return found;
};

const materialsOf = (mesh: Mesh): Material[] =>
    Array.isArray(mesh.material) ? mesh.material : [mesh.material];

/**
 * A model drawn with the garment, in the same space: GTA lays every garment of the freemode ped out
 * around one origin, so another garment, or the ped itself, fits without being moved or bound.
 */
export type PreviewLayer = {
    /** Names the layer, so that the stage loads again when the layers change. */
    key: string;
    load: () => Promise<ArrayBuffer>;
    /** The digest of the texture it wears; none keeps the one the file carries. */
    texture: string | null;
};

/** A parsed glTF readied for the stage: GTA keeps ambient occlusion and wind in the vertex colours, not a tint. */
const ready = async (bytes: ArrayBuffer) => {
    const root = (await new GLTFLoader().parseAsync(bytes, '')).scene;
    for (const mesh of meshes(root)) {
        for (const material of materialsOf(mesh)) {
            material.vertexColors = false;
            material.needsUpdate = true;
        }
    }
    return root;
};

/** Puts a texture on every material of a model, its own map replaced. */
const wear = (root: Object3D, map: Texture) => {
    map.colorSpace = SRGBColorSpace;
    map.flipY = false;
    for (const mesh of meshes(root)) {
        for (const material of materialsOf(mesh)) {
            if (material instanceof MeshStandardMaterial) {
                material.map = map;
                material.needsUpdate = true;
            }
        }
    }
};

const NO_LAYERS: readonly PreviewLayer[] = [];

/**
 * A garment's model turning on a stage, wearing the texture picked: three.js and the model load only
 * when a garment is opened. Drag turns it, the wheel zooms; turning stops for reduced motion.
 */
export function Preview3D({
    model,
    texture,
    layers = NO_LAYERS,
    ped = null,
    fallback,
}: {
    /** The digest of the garment's `.ydd`. */
    model: string;
    /** Other models drawn with it in the same space: the rest of an outfit, or the ped. */
    layers?: readonly PreviewLayer[];
    /** The ped of this gender it is drawn on: the garment comes bound to its skeleton. */
    ped?: Gender | null;
    /** The digest of the texture to wear, a to z. */
    texture: string | null;
    /** Shown when the model cannot be drawn. */
    fallback: React.ReactNode;
}) {
    const { t } = useI18n();
    const words = t.clothing.preview;
    const label = words.label;
    const project = useContext(AssetsProject);
    const calm = useMedia('(prefers-reduced-motion: reduce)');
    const host = useRef<HTMLDivElement>(null);
    const stage = useRef<Stage | null>(null);
    const [state, setState] = useState<'loading' | 'ready' | 'failed'>('loading');
    const [turning, setTurning] = useState(!calm);
    const [wireframe, setWireframe] = useState(false);
    // The layers load again only when what they are changes, not with each render's new array.
    const layersKey = layers.map((layer) => layer.key).join('|');
    const latestLayers = useRef(layers);
    useEffect(() => {
        latestLayers.current = layers;
    });

    useEffect(() => {
        const at = host.current;
        if (at === null || project === null) {
            return;
        }
        let live = true;
        let frame = 0;
        const renderer = new WebGLRenderer({ antialias: true, alpha: true });
        renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        renderer.outputColorSpace = SRGBColorSpace;
        renderer.domElement.className = 'absolute inset-0 size-full';
        renderer.domElement.setAttribute('role', 'img');
        renderer.domElement.setAttribute('aria-label', label);
        at.append(renderer.domElement);
        const scene = new Scene();
        scene.add(new HemisphereLight(0xffffff, 0x404040, 1.6), new AmbientLight(0xffffff, 0.4));
        const key = new DirectionalLight(0xffffff, 1.8);
        key.position.set(2, 3, 4);
        scene.add(key);
        const camera = new PerspectiveCamera(35, 1, 0.01, 100);
        const controls = new OrbitControls(camera, renderer.domElement);
        controls.enableDamping = true;
        controls.enablePan = false;
        controls.autoRotateSpeed = 1.6;
        stage.current = { renderer, camera, controls, scene, model: null, home: null };

        const resize = () => {
            const { width, height } = at.getBoundingClientRect();
            renderer.setSize(width, height, false);
            camera.aspect = width / Math.max(1, height);
            camera.updateProjectionMatrix();
        };
        const watch = new ResizeObserver(resize);
        watch.observe(at);
        resize();
        const loop = () => {
            controls.update();
            renderer.render(scene, camera);
            frame = requestAnimationFrame(loop);
        };
        loop();

        setState('loading');
        Promise.all([
            modelBytes(project, model, ped).then(ready),
            ...latestLayers.current
                .filter((layer) => layersKey.split('|').includes(layer.key))
                .map(async (layer) => {
                    const root = await ready(await layer.load());
                    if (layer.texture !== null) {
                        wear(
                            root,
                            await new TextureLoader().loadAsync(
                                await assetUrl(project, layer.texture, 'texture.png', 1024),
                            ),
                        );
                    }
                    return root;
                }),
        ])
            .then(([root, ...others]) => {
                if (!live || root === undefined) {
                    return;
                }
                const outfit = new Group();
                outfit.add(root, ...others);
                const box = new Box3().setFromObject(outfit);
                const size = box.getSize(new Vector3());
                const center = box.getCenter(new Vector3());
                outfit.position.sub(center);
                scene.add(outfit);
                const aspect = Math.max(0.2, camera.aspect);
                const vertical = Math.tan((camera.fov * Math.PI) / 360);
                const distance =
                    Math.max(size.y / 2 / vertical, Math.max(size.x, size.z) / 2 / (vertical * aspect)) * 1.5;
                camera.position.set(0, size.y * 0.08, Math.max(distance, 0.1));
                controls.target.set(0, 0, 0);
                camera.near = distance / 100;
                camera.far = distance * 100;
                camera.updateProjectionMatrix();
                const current = stage.current;
                if (current !== null) {
                    current.model = root;
                    current.home = { position: camera.position.clone(), target: controls.target.clone() };
                }
                setState('ready');
            })
            .catch(() => live && setState('failed'));

        return () => {
            live = false;
            cancelAnimationFrame(frame);
            watch.disconnect();
            controls.dispose();
            scene.traverse((node) => {
                if (node instanceof Mesh) {
                    node.geometry.dispose();
                    for (const material of materialsOf(node)) {
                        material.dispose();
                    }
                }
            });
            renderer.dispose();
            renderer.domElement.remove();
            stage.current = null;
        };
    }, [model, project, label, layersKey, ped]);

    useEffect(() => {
        const current = stage.current;
        if (current !== null && state === 'ready') {
            current.controls.autoRotate = turning && !calm;
        }
    }, [turning, calm, state]);

    useEffect(() => {
        const root = stage.current?.model;
        if (root == null || state !== 'ready') {
            return;
        }
        for (const mesh of meshes(root)) {
            for (const material of materialsOf(mesh)) {
                if ('wireframe' in material) {
                    (material as MeshStandardMaterial).wireframe = wireframe;
                }
            }
        }
    }, [wireframe, state]);

    useEffect(() => {
        const root = stage.current?.model;
        if (root == null || texture === null || project === null || state !== 'ready') {
            return;
        }
        let live = true;
        let loaded: Texture | null = null;
        assetUrl(project, texture, 'texture.png', 1024)
            .then((url) => new TextureLoader().loadAsync(url))
            .then((map) => {
                if (!live) {
                    map.dispose();
                    return;
                }
                loaded = map;
                wear(root, map);
            })
            .catch(() => {});
        return () => {
            live = false;
            loaded?.dispose();
        };
    }, [texture, project, state]);

    if (state === 'failed') {
        return <>{fallback}</>;
    }
    return (
        <div className="absolute inset-0">
            <div ref={host} className="absolute inset-0 cursor-grab active:cursor-grabbing" />
            {state === 'loading' && (
                <span className="absolute inset-0 grid place-items-center text-small text-ink-3">
                    {words.loading}
                </span>
            )}
            {state === 'ready' && (
                <span className="absolute top-2.5 right-2.5 flex gap-1.5">
                    <Button
                        size="icon-sm"
                        icon={turning ? Pause : Play}
                        aria-pressed={turning}
                        aria-label={turning ? words.stop : words.turn}
                        title={turning ? words.stop : words.turn}
                        disabled={calm}
                        onClick={() => setTurning(!turning)}
                        className="bg-[color-mix(in_srgb,var(--surface)_75%,transparent)] backdrop-blur-sm"
                    />
                    <Button
                        size="icon-sm"
                        icon={Box}
                        aria-pressed={wireframe}
                        aria-label={words.wireframe}
                        title={words.wireframe}
                        onClick={() => setWireframe(!wireframe)}
                        className="bg-[color-mix(in_srgb,var(--surface)_75%,transparent)] backdrop-blur-sm"
                    />
                    <Button
                        size="icon-sm"
                        icon={RotateCcw}
                        aria-label={words.reset}
                        title={words.reset}
                        onClick={() => {
                            const current = stage.current;
                            if (current?.home != null) {
                                current.camera.position.copy(current.home.position);
                                current.controls.target.copy(current.home.target);
                            }
                        }}
                        className="bg-[color-mix(in_srgb,var(--surface)_75%,transparent)] backdrop-blur-sm"
                    />
                </span>
            )}
            {state === 'ready' && (
                <span className="pointer-events-none absolute right-2.5 bottom-2.5 text-meta text-ink-3 max-md:hidden">
                    {words.hint}
                </span>
            )}
        </div>
    );
}
