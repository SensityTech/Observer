import type { ClothingCatalog } from '../api/generated/clothing/ClothingCatalog';
import type { ClothingOverview } from '../api/generated/clothing/ClothingOverview';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Deployment } from '../api/generated/clothing/Deployment';
import type { ImportAnalysis } from '../api/generated/clothing/ImportAnalysis';
import type { Item } from '../api/generated/clothing/Item';
import type { UploadView } from '../api/generated/clothing/UploadView';
import type { VersionInfo } from '../api/generated/clothing/VersionInfo';

// One addon pack of shoes and trousers, read from the clothing lab: a model worn twice, a reserved
// place, a garment changed since the last deployment, and trousers set aside after their pack went.

export const PROJECT_ID = 'project-lab';
export const PACK_ID = 'pack-main';

const garment = (id: string, more: Partial<Item>): Item => ({
    id,
    kind: 'drawable',
    gender: 'male',
    slot: 'feet',
    skin: 'u',
    label: id,
    asset: `model-${id}`,
    firstPerson: null,
    physics: null,
    alternates: [],
    textures: [{ id: `${id}-t0`, kind: 'file', asset: `texture-${id}`, sourceLetter: 'a' }],
    highHeels: null,
    hairSwitch: null,
    hairScale: null,
    behaviourFlags: 0,
    audioPreset: null,
    propRenderAlpha: false,
    shopHidden: false,
    tags: [],
    sourceFileName: `mp_m_freemode_01_mp_m_c_rivtech_pack_01^${id}_u.ydd`,
    creator: null,
    creatorUrl: null,
    packId: PACK_ID,
    setAside: null,
    enhanced: null,
    ...more,
});

export const ITEMS: Item[] = [
    garment('feet_000', {}),
    garment('feet_001', {
        textures: [
            { id: 'feet_001-t0', kind: 'file', asset: 'texture-feet_001', sourceLetter: 'a' },
            { id: 'feet_001-t1', kind: 'file', asset: 'texture-feet_001b', sourceLetter: 'b' },
        ],
    }),
    garment('feet_000_copy', { label: 'feet_000', asset: 'model-feet_000', textures: [] }),
    garment('reserved', {
        kind: 'dummy',
        label: 'reserved',
        skin: null,
        asset: null,
        textures: [],
        sourceFileName: null,
    }),
    garment('lowr_000', { slot: 'lowr', skin: 'r', textures: [] }),
    garment('lowr_005', { slot: 'lowr', skin: 'r', packId: null, setAside: 'slot-overflow' }),
];

export const VIEW: ClothingProjectView = {
    project: {
        id: PROJECT_ID,
        resource: 'sensity_lab',
        category: '[clothes]',
        target: 'legacy',
        description: '',
        options: {
            replaceDeletedWithDummy: true,
            replaceDummiesOnAdd: true,
            extendedSlots: true,
            skipCreatureMeta: false,
            skipAlternateVariations: false,
            frozen: false,
            gamebuild: null,
        },
        packs: [
            {
                id: PACK_ID,
                name: 'sensity_lab',
                mode: 'addon',
                replaceTarget: null,
                gen9Locks: [],
                autoSplit: false,
            },
        ],
        items: ITEMS,
        duplicateExclusions: [],
        rules: { disabled: [], waivers: [] },
        formats: null,
    },
    revision: 7,
    positions: [0, 1, 2, 3, 0, null],
    facts: {
        'model-feet_000': {
            kind: 'model',
            size: 112_935,
            drawables: 1,
            enhanced: false,
            details: [
                {
                    lods: [1824, 912, null, null],
                    vertices: [1290, 655, null, null],
                    skinned: true,
                    shaders: ['ped'],
                    anySampler: true,
                    diffuseSampler: true,
                    normalSampler: false,
                    specSampler: false,
                    embedded: [],
                    used: ['feet_diff_000_e_uni'],
                    keyedAlike: false,
                },
            ],
        },
        'model-feet_001': { kind: 'model', size: 408_000, drawables: 1, enhanced: false, details: null },
        'model-lowr_000': { kind: 'model', size: 149_500, drawables: 1, enhanced: false, details: null },
        'model-lowr_005': { kind: 'model', size: 233_000, drawables: 1, enhanced: false, details: null },
        'texture-feet_000': {
            kind: 'textures',
            size: 21_198,
            textures: [{ name: 'feet_diff_000_e_uni', width: 256, height: 256, mips: 7, format: 'DXT5' }],
            enhanced: false,
        },
        'texture-feet_001': {
            kind: 'textures',
            size: 30_069,
            textures: [{ name: 'feet_diff_001_a_uni', width: 512, height: 512, mips: 8, format: 'DXT5' }],
            enhanced: false,
        },
    },
    budgets: {
        slots: [
            { packId: PACK_ID, gender: 'male', slot: 'lowr', garments: 1, dummies: 0, locked: 0, cap: 255 },
            { packId: PACK_ID, gender: 'male', slot: 'feet', garments: 3, dummies: 1, locked: 0, cap: 255 },
        ],
        ymt: {
            perPack: [{ packId: PACK_ID, male: 1, female: 0 }],
            usedMale: 1,
            usedFemale: 0,
            free: null,
            approximate: false,
        },
        textureDictionaries: 3,
        largestTextureFile: { itemId: 'feet_001', asset: 'texture-feet_001', bytes: 30_069 },
        txdStore: { clothing: 3, increase: 0, base: 105_500 },
    },
    findings: [
        {
            severity: 'warning',
            issue: {
                code: 'duplicate-model',
                asset: 'model-feet_000',
                itemIds: ['feet_000', 'feet_000_copy'],
            },
        },
        { severity: 'warning', issue: { code: 'no-textures', itemId: 'lowr_000' } },
    ],
    state: { state: 'ready', version: 7, builtAt: '2026-12-06T21:01:08Z' },
    history: { undo: { kind: 'edited', edit: 'renameItem', count: 1 }, redo: null },
    changed: ['feet_001'],
};

export const OVERVIEW: ClothingOverview = {
    projects: [
        {
            id: PROJECT_ID,
            resource: 'sensity_lab',
            category: '[clothes]',
            target: 'legacy',
            frozen: false,
            state: VIEW.state,
            garments: 5,
            textures: 4,
            bytes: 955_000,
            findings: { errors: 0, warnings: 2, messages: 0 },
            packs: [
                {
                    id: PACK_ID,
                    name: 'sensity_lab',
                    mode: 'addon',
                    replaceTarget: null,
                    male: 5,
                    female: 0,
                    fullest: {
                        packId: PACK_ID,
                        gender: 'male',
                        slot: 'feet',
                        garments: 3,
                        dummies: 1,
                        locked: 0,
                        cap: 255,
                    },
                    locks: 0,
                },
            ],
            gen9: { covered: 0, garments: 5 },
            thumbnails: ['texture-feet_000', 'texture-feet_001', 'texture-feet_000'],
        },
    ],
};

export const CATALOG: ClothingCatalog = {
    behaviourFlags: [
        { key: 'bulky', bit: 1 },
        { key: 'notInCar', bit: 32 },
    ],
    audioPresets: [
        { name: 'cloth_lower_cotton', family: 'lower' },
        { name: 'shoe_trainers', family: 'shoe' },
    ],
    rockstarCollections: [{ name: 'mp2025_02', title: 'Money Fronts', gamebuild: 3717 }],
    gamebuilds: [{ build: 3717, freeYmt: 4, approximate: true }],
};

export const DEPLOYMENTS: Deployment[] = [
    { version: 6, at: '2026-12-06T20:05:43Z', outcome: 'started', generation: 2 },
];

export const VERSIONS: VersionInfo[] = [
    {
        number: 7,
        at: '2026-12-06T21:00:00Z',
        by: 'baphomet',
        cause: { kind: 'edited', edit: 'renameItem', count: 1 },
        items: 6,
        head: true,
        deployed: false,
        touched: ['feet_001'],
    },
    {
        number: 6,
        at: '2026-12-06T20:00:00Z',
        by: 'baphomet',
        cause: { kind: 'imported', garments: 5 },
        items: 6,
        head: false,
        deployed: true,
        touched: [],
    },
];

export const UPLOAD: UploadView = { id: 'upload-1', files: 0, bytes: 0, archive: 0 };

export const ANALYSIS: ImportAnalysis = {
    upload: 'upload-1',
    garments: 3,
    textures: 2,
    others: 0,
    duplicates: 0,
    placed: [{ packId: PACK_ID, gender: 'male', slot: 'feet', count: 2, overflowed: false }],
    unplaced: 0,
    unresolved: [
        {
            file: 'boots_red.ydd',
            reason: 'unrecognized-name',
            genderHint: 'male',
            suggestion: null,
            linked: ['boots_red_diff_a.ytd'],
        },
    ],
};
