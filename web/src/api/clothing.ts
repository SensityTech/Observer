import { queryOptions } from '@tanstack/react-query';

import { getJson, request, saveFile, send } from './client';
import type { ClothingCatalog } from './generated/clothing/ClothingCatalog';
import type { ClothingOverview } from './generated/clothing/ClothingOverview';
import type { ClothingProjectDelta } from './generated/clothing/ClothingProjectDelta';
import type { ClothingProjectView } from './generated/clothing/ClothingProjectView';
import type { ClothingSettings } from './generated/clothing/ClothingSettings';
import type { Deployment } from './generated/clothing/Deployment';
import type { Edit } from './generated/clothing/Edit';
import type { EmbeddedReplace } from './generated/clothing/EmbeddedReplace';
import type { FormatPreview } from './generated/clothing/FormatPreview';
import type { ImportAnalysis } from './generated/clothing/ImportAnalysis';
import type { ImportApply } from './generated/clothing/ImportApply';
import type { Gender } from './generated/clothing/Gender';
import type { LevelsPreview } from './generated/clothing/LevelsPreview';
import type { ModelsChange } from './generated/clothing/ModelsChange';
import type { ModelsClean } from './generated/clothing/ModelsClean';
import type { ModelsCleaned } from './generated/clothing/ModelsCleaned';
import type { NewProject } from './generated/clothing/NewProject';
import type { OutputFormat } from './generated/clothing/OutputFormat';
import type { PackagesImport } from './generated/clothing/PackagesImport';
import type { PackagesImported } from './generated/clothing/PackagesImported';
import type { PacksPlan } from './generated/clothing/PacksPlan';
import type { PacksPlanRequest } from './generated/clothing/PacksPlanRequest';
import type { PedView } from './generated/clothing/PedView';
import type { PruneReport } from './generated/clothing/PruneReport';
import type { ResourceCandidate } from './generated/clothing/ResourceCandidate';
import type { SearchResults } from './generated/clothing/SearchResults';
import type { StoreCheck } from './generated/clothing/StoreCheck';
import type { StoreHealth } from './generated/clothing/StoreHealth';
import type { TakeOver } from './generated/clothing/TakeOver';
import type { TakenOver } from './generated/clothing/TakenOver';
import type { TexturesAttach } from './generated/clothing/TexturesAttach';
import type { TexturesOptimise } from './generated/clothing/TexturesOptimise';
import type { TexturesOptimised } from './generated/clothing/TexturesOptimised';
import type { TrashEntry } from './generated/clothing/TrashEntry';
import type { UploadView } from './generated/clothing/UploadView';
import type { VersionInfo } from './generated/clothing/VersionInfo';
import type { VersionView } from './generated/clothing/VersionView';
import { serverPath } from '../servers/current';

const PATH = () => serverPath('/clothing');

/** Every project, its packs, how full they are and where its resource stands. */
export const clothingOverviewQuery = queryOptions({
    queryKey: ['clothing'],
    queryFn: ({ signal }) => getJson<ClothingOverview>(PATH(), signal),
});

/** What the pickers offer: the flags, the cloth sounds, Rockstar's collections, the game builds. */
export const clothingCatalogQuery = queryOptions({
    queryKey: ['clothing', 'catalog'],
    queryFn: ({ signal }) => getJson<ClothingCatalog>(`${PATH()}/catalog`, signal),
    staleTime: Infinity,
});

/** A project as it stands at its head: its items and their places, budgets, findings and state. */
export const clothingProjectQuery = (id: string) =>
    queryOptions({
        queryKey: ['clothing', 'project', id],
        queryFn: ({ signal }) => getJson<ClothingProjectView>(`${PATH()}/${id}`, signal),
    });

/** The clothing feature's settings: what is kept, what is offered, the budgets warned about. */
export const clothingSettingsQuery = queryOptions({
    queryKey: ['clothing', 'settings'],
    queryFn: ({ signal }) => getJson<ClothingSettings>(`${PATH()}/settings`, signal),
});

export const saveClothingSettings = (settings: ClothingSettings) =>
    send<ClothingSettings>('PUT', `${PATH()}/settings`, settings);

/** Takes away the versions, trash and files the settings no longer keep. */
export const pruneClothing = () => send<PruneReport>('POST', `${PATH()}/prune`);

/** The garments every word matches, in every project. */
export const searchClothing = (query: string, limit: number, signal?: AbortSignal) =>
    getJson<SearchResults>(`${PATH()}/search?q=${encodeURIComponent(query)}&limit=${limit}`, signal);

/** A project's built resource as a zip, when the settings offer it. */
export const saveExport = (id: string) => saveFile(`${PATH()}/${id}/export.zip`);

/** The resources of the server folder that stream clothing, to take one over. */
export const clothingCandidatesQuery = queryOptions({
    queryKey: ['clothing', 'candidates'],
    queryFn: ({ signal }) => getJson<ResourceCandidate[]>(`${PATH()}/candidates`, signal),
});

export const clothingVersionsQuery = (id: string) =>
    queryOptions({
        queryKey: ['clothing', 'project', id, 'versions'],
        queryFn: ({ signal }) => getJson<VersionInfo[]>(`${PATH()}/${id}/versions`, signal),
    });

/** The project as one of its versions holds it. */
export const clothingVersionQuery = (id: string, version: number) =>
    queryOptions({
        queryKey: ['clothing', 'project', id, 'versions', version],
        queryFn: ({ signal }) => getJson<VersionView>(`${PATH()}/${id}/versions/${version}`, signal),
        staleTime: Infinity,
    });

/** What Observer holds of the freemode ped of a gender, sent once from the owner's game. */
export const pedQuery = (gender: Gender) =>
    queryOptions({
        queryKey: ['clothing', 'ped', gender],
        queryFn: ({ signal }) => getJson<PedView>(`${PATH()}/ped/${gender}`, signal),
    });

/** The files of an upload made the freemode ped of a gender. */
export const setPed = (gender: Gender, upload: string) =>
    send<PedView>('POST', `${PATH()}/ped/${gender}/${upload}`);

const bodies = new Map<string, Promise<ArrayBuffer>>();

/** The freemode ped as glTF bytes, wearing the body parts named, `uppr_000`; its first of each slot when none. */
export const pedBody = (gender: Gender, parts: readonly string[], clip: PedClipChoice | null = null) => {
    const path = `${PATH()}/ped/${gender}/body.glb?parts=${parts.join(',')}${clipQuery(clip)}`;
    const known = bodies.get(path);
    if (known !== undefined) {
        return known;
    }
    const loaded = request('GET', path).then((response) => response.arrayBuffer());
    loaded.catch(() => bodies.delete(path));
    bodies.set(path, loaded);
    return loaded;
};

/** The `.ycd` files of an upload made the clips the ped plays, those sent before replaced. */
export const setPedClips = (upload: string) => send<string[]>('POST', `${PATH()}/ped-clips/${upload}`);

/** A change Vestium makes to some garments' models without Blender: LOD distances, an embedded texture renamed or taken out. */
export const changeModels = (id: string, change: ModelsChange) =>
    send<ModelsCleaned>('POST', `${PATH()}/${id}/models/change`, change);

/** What making levels of detail would come to for some garments, nothing changed. */
export const previewLevels = (id: string, change: ModelsChange) =>
    send<LevelsPreview>('POST', `${PATH()}/${id}/models/levels`, change);

/** An embedded texture of some garments' models made again from the one image an upload holds. */
export const replaceEmbedded = (id: string, upload: string, replace: EmbeddedReplace) =>
    send<ModelsCleaned>('POST', `${PATH()}/${id}/models/embedded/${upload}`, replace);

/** Some garments' models remade without the embedded textures no shader binds. */
export const cleanModels = (id: string, itemIds: string[]) =>
    send<ModelsCleaned>('POST', `${PATH()}/${id}/models/clean`, { itemIds } satisfies ModelsClean);

export const clothingTrashQuery = (id: string) =>
    queryOptions({
        queryKey: ['clothing', 'project', id, 'trash'],
        queryFn: ({ signal }) => getJson<TrashEntry[]>(`${PATH()}/${id}/trash`, signal),
    });

export const clothingDeploymentsQuery = (id: string) =>
    queryOptions({
        queryKey: ['clothing', 'project', id, 'deployments'],
        queryFn: ({ signal }) => getJson<Deployment[]>(`${PATH()}/${id}/deployments`, signal),
    });

export const clothingFormatsQuery = (id: string) =>
    queryOptions({
        queryKey: ['clothing', 'project', id, 'formats'],
        queryFn: ({ signal }) => getJson<OutputFormat[]>(`${PATH()}/${id}/formats`, signal),
    });

export const createClothingProject = (project: NewProject) =>
    send<ClothingProjectView>('POST', PATH(), project);

export const takeOverResource = (path: string, singlePack: boolean) =>
    send<TakenOver>('POST', `${PATH()}/take-over`, { path, singlePack } satisfies TakeOver);

/** Every file of the store read again against its digest, and, with `repair`, put back from a copy. */
export const checkClothingStore = (repair: boolean) =>
    send<StoreHealth>('POST', `${PATH()}/store/check`, { repair } satisfies StoreCheck);

export const deleteClothingProject = (id: string) => send('DELETE', `${PATH()}/${id}`);

/** Refused with `clothing_revision_moved` when the head moved since `baseRevision`: read the project again. */
export const editClothing = (id: string, baseRevision: number, edits: Edit[]) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/edits`, { baseRevision, edits });

export const undoClothing = (id: string) => send<ClothingProjectView>('POST', `${PATH()}/${id}/undo`);

export const redoClothing = (id: string) => send<ClothingProjectView>('POST', `${PATH()}/${id}/redo`);

/** An edit answered with what it changed of the view rather than the whole view. */
export const editClothingDelta = (id: string, baseRevision: number, edits: Edit[]) =>
    send<ClothingProjectDelta>('POST', `${PATH()}/${id}/edits?delta=1`, { baseRevision, edits });

/**
 * An Undo, or a Redo when `back` is false, answered with what it changed of the view. Refused with
 * `clothing_revision_moved` when the head moved since `baseRevision`, as an edit is.
 */
export const stepClothingDelta = (id: string, back: boolean, baseRevision: number) =>
    send<ClothingProjectDelta>(
        'POST',
        `${PATH()}/${id}/${back ? 'undo' : 'redo'}?delta=1&base=${baseRevision}`,
    );

export const restoreClothingVersion = (id: string, version: number) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/versions/${version}/restore`);

export const restoreFromTrash = (id: string, entry: string) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/trash/${entry}/restore`);

export const rollBackClothing = (id: string) => send<ClothingProjectView>('POST', `${PATH()}/${id}/rollback`);

export const previewFormat = (id: string, format: OutputFormat) =>
    send<FormatPreview>('POST', `${PATH()}/${id}/formats/preview`, format);

/** A new upload, which files and zip parts fill before an import reads it. */
export const newUpload = () => send<UploadView>('POST', `${PATH()}/uploads`);

export const uploadFile = async (upload: string, path: string, file: Blob) =>
    (await (
        await request('PUT', `${PATH()}/uploads/${upload}/files?path=${encodeURIComponent(path)}`, {
            bytes: file,
        })
    ).json()) as UploadView;

export const uploadArchivePart = async (upload: string, offset: number, part: Blob) =>
    (await (
        await request('PUT', `${PATH()}/uploads/${upload}/archive?offset=${offset}`, { bytes: part })
    ).json()) as UploadView;

export const openArchive = (upload: string) =>
    send<UploadView>('POST', `${PATH()}/uploads/${upload}/archive/open`);

export const analyseImport = (id: string, upload: string) =>
    getJson<ImportAnalysis>(`${PATH()}/${id}/imports/${upload}`);

export const applyImport = (id: string, upload: string, apply: ImportApply) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/imports/${upload}/apply`, apply);

export const attachEnhanced = (id: string, item: string, upload: string) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/items/${item}/enhanced/${upload}`);

/** An upload's one file given to a garment: a `.ydd` as its first-person model, a `.yld` as its physics. */
export const attachLinked = (id: string, item: string, upload: string) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/items/${item}/linked/${upload}`);

/** An upload's texture dictionaries given to a garment: after its textures, or in place of `replace`. */
export const attachTextures = (id: string, item: string, upload: string, replace: string | null) =>
    send<ClothingProjectView>('POST', `${PATH()}/${id}/items/${item}/textures/${upload}`, {
        replace,
    } satisfies TexturesAttach);

/** Vestium's optimiser on some garments' textures: halved, capped, compressed, given mips. */
export const optimiseTextures = (id: string, asked: TexturesOptimise) =>
    send<TexturesOptimised>('POST', `${PATH()}/${id}/textures/optimise`, asked);

/** What compacting the packs, or rebalancing the props, would move: nothing changes yet. */
export const planPacks = (id: string, plan: PacksPlanRequest) =>
    send<PacksPlan>('POST', `${PATH()}/${id}/packs/plan`, plan);

/** The garments of an upload's `.vestfile` and `.dctpackage` files added to a project. */
export const importPackages = (id: string, upload: string, packId: string | null) =>
    send<PackagesImported>('POST', `${PATH()}/${id}/packages/${upload}`, { packId } satisfies PackagesImport);

/** A project's file as it was imported, a `.ydd` or a `.ytd`. */
export const saveAssetFile = (id: string, digest: string, name: string) =>
    saveFile(`${PATH()}/${id}/assets/${digest}/file`, name);

/** A garment as Vestium's `.vestfile`, named by the server. */
export const saveVestfile = (id: string, item: string) => saveFile(`${PATH()}/${id}/items/${item}/vestfile`);

export type AssetFile = 'thumb.png' | 'texture.png' | 'model.glb';

/**
 * A file of a project as a URL the page can show: an image or a model goes by the session key, which
 * a plain `src` does not carry. The URL lives as long as the page, as a digest never changes.
 */
const assets = new Map<string, Promise<string>>();
let running = 0;
const waiting: (() => void)[] = [];
const MOST_AT_ONCE = 6;

export const assetUrl = (id: string, digest: string, file: AssetFile, size?: number) => {
    const path = `${PATH()}/${id}/assets/${digest}/${file}${size === undefined ? '' : `?size=${size}`}`;
    const known = assets.get(path);
    if (known !== undefined) {
        return known;
    }
    const loaded = (async () => {
        if (running >= MOST_AT_ONCE) {
            await new Promise<void>((resume) => waiting.push(resume));
        }
        running += 1;
        try {
            return URL.createObjectURL(await (await request('GET', path)).blob());
        } finally {
            running -= 1;
            waiting.shift()?.();
        }
    })();
    loaded.catch(() => assets.delete(path));
    assets.set(path, loaded);
    return loaded;
};

const models = new Map<string, Promise<ArrayBuffer>>();

/**
 * A garment's model as glTF bytes: read with the session key and handed to the loader as they are,
 * since the panel's content policy lets no script fetch a `blob:` address.
 */
/** A clip of a `.ycd` the owner sent, played by the ped and by a garment bound to it. */
export type PedClipChoice = { name: string; file: string };

const clipQuery = (clip: PedClipChoice | null) =>
    clip === null ? '' : `&clip=${encodeURIComponent(clip.name)}&clipFile=${encodeURIComponent(clip.file)}`;

export const modelBytes = (
    id: string,
    digest: string,
    ped: Gender | null = null,
    clip: PedClipChoice | null = null,
    levels = false,
) => {
    const query = levels ? '?lods=all' : ped === null ? '' : `?ped=${ped}${clipQuery(clip)}`;
    const path = `${PATH()}/${id}/assets/${digest}/model.glb${query}`;
    const known = models.get(path);
    if (known !== undefined) {
        return known;
    }
    const loaded = request('GET', path).then((response) => response.arrayBuffer());
    loaded.catch(() => models.delete(path));
    models.set(path, loaded);
    return loaded;
};
