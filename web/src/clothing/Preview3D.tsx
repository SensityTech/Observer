import { Box, Pause, Play, RotateCcw } from 'lucide-react';
import { useContext, useEffect, useRef, useState } from 'react';
import {
    AmbientLight,
    Box3,
    AnimationMixer,
    DirectionalLight,
    Group,
    HemisphereLight,
    Mesh,
    MeshStandardMaterial,
    PerspectiveCamera,
    Scene,
    SRGBColorSpace,
    TextureLoader,
    Timer,
    Vector3,
    WebGLRenderer,
    type Object3D,
    type Texture,
} from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';

import { assetUrl, modelBytes, type PedClipChoice } from '../api/clothing';
import type { Gender } from '../api/generated/clothing/Gender';
import { Button } from '../components/Button';
import { Segmented } from '../components/Segmented';
import { useI18n } from '../i18n/I18nProvider';
import { cn } from '../lib/cn';
import { useMedia } from '../lib/useMedia';
import { AssetsProject } from './AssetImage';
import { allThatLoad, materialsOf, meshes, readModel } from './gltf';

/** What the stage holds once the model is in: kept between renders, disposed on the way out. */
type Stage = {
    renderer: WebGLRenderer;
    camera: PerspectiveCamera;
    controls: OrbitControls;
    scene: Scene;
    model: Object3D | null;
    home: { position: Vector3; target: Vector3 } | null;
    /** One a model that moves: the ped and the garment bound to it play the same clip together. */
    mixers: AnimationMixer[];
};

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
const LEVEL_KEYS = ['l0', 'l1', 'l2', 'l3'] as const;

/** The level of detail a mesh of an every-level model belongs to, read from its name or its parents'. */
const levelOf = (node: Object3D | null): number | null => {
    for (let at = node; at !== null; at = at.parent) {
        const found = /_lod(\d)(?:_|$)/i.exec(at.name);
        if (found !== null) {
            return Number(found[1]);
        }
    }
    return null;
};

/**
 * A garment's model turning on a stage, wearing the texture picked: three.js and the model load only
 * when a garment is opened. Drag turns it, the wheel zooms; turning stops for reduced motion.
 */
export function Preview3D({
    model,
    texture,
    layers = NO_LAYERS,
    ped = null,
    clip = null,
    levels = 1,
    lead = null,
    fallback,
}: {
    /** The digest of the garment's `.ydd`. */
    model: string;
    /** Other models drawn with it in the same space: the rest of an outfit, or the ped. */
    layers?: readonly PreviewLayer[];
    /** The ped of this gender it is drawn on: the garment comes bound to its skeleton. */
    ped?: Gender | null;
    /** The clip the garment plays with the ped. */
    clip?: PedClipChoice | null;
    /** The digest of the texture to wear, a to z. */
    texture: string | null;
    /** How many levels of detail the model has: past one, each can be shown on its own. */
    levels?: number;
    /** Shown when the model cannot be drawn. */
    fallback: React.ReactNode;
    /** Controls drawn first in the row of the stage's own buttons, which wraps rather than covers them. */
    lead?: React.ReactNode;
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
    const [length, setLength] = useState(0);
    const [playing, setPlaying] = useState(!calm);
    const [time, setTime] = useState(0);
    const [level, setLevel] = useState(0);
    const names = t.clothing.panel.lodNames;
    // A level below the high one comes from the model with every level, drawn alone, off the ped.
    const byLevel = level > 0;
    const playingNow = useRef(playing);
    useEffect(() => {
        playingNow.current = playing;
    });
    const clipKey = clip === null ? '' : `${clip.file}#${clip.name}`;
    const latestClip = useRef(clip);
    useEffect(() => {
        latestClip.current = clip;
    });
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
        stage.current = { renderer, camera, controls, scene, model: null, home: null, mixers: [] };
        const timer = new Timer();
        timer.connect(document);
        let shown = 0;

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
            timer.update();
            const delta = timer.getDelta();
            const mixers = stage.current?.mixers ?? [];
            if (playingNow.current && mixers.length > 0) {
                for (const mixer of mixers) {
                    mixer.update(delta);
                }
                const now = performance.now();
                if (now - shown > 100) {
                    shown = now;
                    setTime(mixers[0]?.time ?? 0);
                }
            }
            controls.update();
            renderer.render(scene, camera);
            frame = requestAnimationFrame(loop);
        };
        loop();

        setState('loading');
        setLength(0);
        // Only the garment's own model fails the stage: a layer that does not load is left out, and
        // one whose texture does not load keeps its own.
        Promise.all([
            (byLevel
                ? modelBytes(project, model, null, null, true)
                : modelBytes(project, model, ped, clipKey === '' ? null : latestClip.current)
            ).then(readModel),
            allThatLoad(
                latestLayers.current
                    .filter((layer) => !byLevel && layersKey.split('|').includes(layer.key))
                    .map(async (layer) => {
                        const loaded = await readModel(await layer.load());
                        if (layer.texture !== null) {
                            const map = await assetUrl(project, layer.texture, 'texture.png', 1024)
                                .then((url) => new TextureLoader().loadAsync(url))
                                .catch(() => null);
                            if (map !== null) {
                                wear(loaded.root, map);
                            }
                        }
                        return loaded;
                    }),
            ),
        ])
            .then(([main, others]) => {
                if (!live) {
                    return;
                }
                const root = main.root;
                const outfit = new Group();
                outfit.add(root, ...others.map((other) => other.root));
                const mixers = [main, ...others].flatMap(({ root: moving, clips }) => {
                    const first = clips[0];
                    if (first === undefined) {
                        return [];
                    }
                    const mixer = new AnimationMixer(moving);
                    mixer.clipAction(first).play();
                    return [mixer];
                });
                setLength(
                    Math.max(
                        0,
                        ...[main, ...others].flatMap(({ clips }) => clips.map((one) => one.duration)),
                    ),
                );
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
                    current.mixers = mixers;
                    current.home = { position: camera.position.clone(), target: controls.target.clone() };
                }
                setState('ready');
            })
            .catch(() => {
                if (live) {
                    cancelAnimationFrame(frame);
                    setState('failed');
                }
            });

        return () => {
            live = false;
            cancelAnimationFrame(frame);
            timer.dispose();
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
    }, [model, project, label, layersKey, ped, clipKey, byLevel]);

    useEffect(() => {
        const root = stage.current?.model;
        if (root == null || state !== 'ready') {
            return;
        }
        for (const mesh of meshes(root)) {
            const own = levelOf(mesh);
            mesh.visible = !byLevel || own === null || own === level;
        }
    }, [level, byLevel, state]);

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

    const leading = lead !== null && (
        <span className="pointer-events-auto flex min-w-0 flex-wrap gap-1.5">{lead}</span>
    );
    // The stage stays mounted when the model could not be drawn, so that the next change draws again.
    const failed = state === 'failed';
    return (
        <>
            {failed && fallback}
            {failed && leading !== false && (
                <div className="pointer-events-none absolute inset-x-2.5 top-2.5 flex">{leading}</div>
            )}
            <div className={cn('absolute inset-0', failed && 'hidden')}>
                <div ref={host} className="absolute inset-0 cursor-grab active:cursor-grabbing" />
                {state === 'loading' && (
                    <span className="absolute inset-0 grid place-items-center text-small text-ink-3">
                        {words.loading}
                    </span>
                )}
                <div className="pointer-events-none absolute inset-x-2.5 top-2.5 flex flex-wrap items-start gap-1.5">
                    {!failed && leading}
                    {state === 'ready' && (
                        <span className="pointer-events-auto ml-auto flex gap-1.5">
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
                </div>
                {levels > 1 && (
                    <span
                        className={cn(
                            'absolute left-2.5 flex rounded-sm border border-line bg-[color-mix(in_srgb,var(--surface)_75%,transparent)] p-0.5 backdrop-blur-sm',
                            state === 'ready' && length > 0 ? 'bottom-14' : 'bottom-2.5',
                        )}
                    >
                        <Segmented
                            label={words.level}
                            choices={LEVEL_KEYS.slice(0, levels)}
                            value={LEVEL_KEYS[level] ?? 'l0'}
                            words={{
                                l0: names[0] ?? 'l0',
                                l1: names[1] ?? 'l1',
                                l2: names[2] ?? 'l2',
                                l3: names[3] ?? 'l3',
                            }}
                            onChange={(key) => setLevel(LEVEL_KEYS.indexOf(key))}
                        />
                    </span>
                )}
                {state === 'ready' && length === 0 && levels <= 1 && (
                    <span className="pointer-events-none absolute right-2.5 bottom-2.5 text-meta text-ink-3 max-md:hidden">
                        {words.hint}
                    </span>
                )}
                {state === 'ready' && length > 0 && (
                    <div className="absolute right-2.5 bottom-2.5 left-2.5 flex items-center gap-2 rounded-sm border border-line bg-[color-mix(in_srgb,var(--surface)_85%,transparent)] px-2 py-1.5 backdrop-blur-sm">
                        <Button
                            size="icon-sm"
                            tone="ghost"
                            icon={playing ? Pause : Play}
                            aria-pressed={playing}
                            aria-label={playing ? words.pauseClip : words.playClip}
                            title={playing ? words.pauseClip : words.playClip}
                            onClick={() => setPlaying(!playing)}
                        />
                        <input
                            type="range"
                            min={0}
                            max={length}
                            step={0.01}
                            value={Math.min(time % length, length)}
                            aria-label={words.clipTime}
                            onChange={(event) => {
                                const at = Number(event.currentTarget.value);
                                setPlaying(false);
                                setTime(at);
                                for (const mixer of stage.current?.mixers ?? []) {
                                    mixer.setTime(at);
                                }
                            }}
                            className="min-w-0 flex-1 accent-[var(--accent)]"
                        />
                        <span className="w-16 flex-none text-right font-mono text-caption text-ink-2">
                            {words.clipAt((time % length).toFixed(2), length.toFixed(2))}
                        </span>
                    </div>
                )}
            </div>
        </>
    );
}
