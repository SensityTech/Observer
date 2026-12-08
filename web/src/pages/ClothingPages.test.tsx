import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Outlet,
    RouterProvider,
} from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ReactNode } from 'react';

import type { ClothingProjectDelta } from '../api/generated/clothing/ClothingProjectDelta';
import type { Me } from '../api/generated/Me';
import { MeContext } from '../auth/me';
import {
    ANALYSIS,
    CATALOG,
    DEPLOYMENTS,
    OVERVIEW,
    PROJECT_ID,
    UPLOAD,
    VERSIONS,
    VIEW,
} from '../clothing/fixtures';
import { clothingSearch } from '../clothing/search';
import { I18nProvider } from '../i18n/I18nProvider';
import { LiveContext } from '../live/context';
import { Realtime, type SocketEvents } from '../live/realtime';
import { ClothingEditorPage } from './ClothingEditorPage';
import { ClothingImportPage } from './ClothingImportPage';
import { ClothingPage } from './ClothingPage';
import { ClothingProjectPage } from './ClothingProjectPage';

vi.mock('../clothing/Preview3D', () => ({
    Preview3D: ({ texture, lead }: { texture: string | null; lead?: ReactNode }) => (
        <>
            <span data-testid="preview" data-texture={texture ?? ''} />
            {lead}
        </>
    ),
}));

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 0)));

const OWNER: Me = {
    id: 1,
    username: 'ada',
    isOwner: true,
    permissions: '7fffffffff',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};
// Bit 36, Clothing view: no change, no deployment.
const VIEWER: Me = {
    id: 2,
    username: 'kenji',
    isOwner: false,
    permissions: '1000000000',
    mustChangePassword: false,
    twoFactor: false,
    mustSetUpTwoFactor: false,
    discord: false,
};

const answer = (status: number, body?: unknown) =>
    new Response(body === undefined ? null : JSON.stringify(body), {
        status,
        headers: { 'content-type': 'application/json' },
    });

const PATH = '/servers/default/clothing';
/** An edit's answer that changes nothing of the view held: what a delta reads when it fits. */
const NOTHING_CHANGED: ClothingProjectDelta = {
    ...VIEW,
    project: { ...VIEW.project, items: [] },
    items: [],
    removed: [],
    order: null,
    facts: {},
    forgotten: [],
};

const SERVED: Record<string, unknown> = {
    [`GET ${PATH}`]: OVERVIEW,
    [`GET ${PATH}/catalog`]: CATALOG,
    [`GET ${PATH}/settings`]: {
        keepVersions: null,
        keepTrashDays: null,
        exports: true,
        logBuilds: false,
        textureDictionaryBudget: null,
        streamBudgetMb: null,
    },
    [`GET ${PATH}/search`]: {
        hits: [
            {
                projectId: PROJECT_ID,
                resource: 'sensity_lab',
                itemId: 'feet_001',
                label: 'feet_001',
                gender: 'male',
                slot: 'feet',
                position: 1,
                pack: 'sensity_lab',
                thumbnail: null,
            },
        ],
        truncated: false,
    },
    [`GET ${PATH}/${PROJECT_ID}`]: VIEW,
    [`GET ${PATH}/${PROJECT_ID}/deployments`]: DEPLOYMENTS,
    [`GET ${PATH}/${PROJECT_ID}/versions`]: VERSIONS,
    [`GET ${PATH}/${PROJECT_ID}/trash`]: [],
    [`POST ${PATH}/${PROJECT_ID}/edits`]: NOTHING_CHANGED,
    [`GET ${PATH}/${PROJECT_ID}/versions/6`]: {
        info: VERSIONS[1],
        project: {
            ...VIEW.project,
            items: VIEW.project.items.map((item) =>
                item.id === 'feet_001' ? { ...item, label: 'boots' } : item,
            ),
        },
        positions: VIEW.positions,
    },
    [`GET ${PATH}/${PROJECT_ID}/versions/7`]: {
        info: VERSIONS[0],
        project: VIEW.project,
        positions: VIEW.positions,
    },
    [`POST ${PATH}/${PROJECT_ID}/models/clean`]: {
        models: 1,
        textures: 2,
        before: 4096,
        after: 2048,
        failed: [],
        view: VIEW,
    },
    [`POST ${PATH}/uploads`]: UPLOAD,
    [`PUT ${PATH}/uploads/upload-1/files`]: { ...UPLOAD, files: 1, bytes: 4 },
    [`GET ${PATH}/${PROJECT_ID}/imports/upload-1`]: ANALYSIS,
    [`POST ${PATH}/${PROJECT_ID}/imports/upload-1/apply`]: VIEW,
    [`POST ${PATH}/${PROJECT_ID}/packages/upload-1`]: {
        garments: 2,
        skipped: {
            dummies: 0,
            invalid: 0,
            decorations: 3,
            facialOverlays: 0,
            unresolvedFiles: 0,
            excessTextures: 0,
        },
        view: VIEW,
    },
};

/** Observer's answers by method and route; every request made is kept, with its body. */
const serve = (replies: Record<string, unknown>) => {
    const asked: { route: string; body: unknown }[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const url = new URL(input, 'http://localhost');
            const route = `${init.method ?? 'GET'} ${url.pathname.replace(/^\/api/, '')}`;
            asked.push({
                route: `${route}${url.search}`,
                body: typeof init.body === 'string' ? JSON.parse(init.body) : init.body,
            });
            const reply = replies[route];
            return reply instanceof Response
                ? reply.clone()
                : answer(reply === undefined ? 404 : 200, reply ?? { code: 'not_found' });
        }),
    );
    return asked;
};

/** The clothing pages at `path` for `me`. */
const panel = async (path: string, me: Me = OWNER) => {
    const root = createRootRoute({ component: Outlet });
    const routes = [
        createRoute({ getParentRoute: () => root, path: '/clothing', component: ClothingPage }),
        createRoute({
            getParentRoute: () => root,
            path: '/clothing/$id',
            validateSearch: clothingSearch,
            component: ClothingProjectPage,
        }),
        createRoute({
            getParentRoute: () => root,
            path: '/clothing/$id/import',
            component: ClothingImportPage,
        }),
        createRoute({
            getParentRoute: () => root,
            path: '/clothing/$id/editor',
            component: ClothingEditorPage,
        }),
    ];
    const router = createRouter({
        routeTree: root.addChildren(routes),
        history: createMemoryHistory({ initialEntries: [path] }),
    });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    let socket: SocketEvents | undefined;
    const live = new Realtime({
        ticket: async () => 'ticket',
        connect: (_, events) => {
            socket = events;
            return { send: () => {}, close: () => {} };
        },
        refetch: () => {},
    });
    links.push(live);
    const view = render(
        <I18nProvider>
            <QueryClientProvider client={client}>
                <MeContext value={me}>
                    <LiveContext value={live}>
                        <RouterProvider router={router} />
                    </LiveContext>
                </MeContext>
            </QueryClientProvider>
        </I18nProvider>,
    );
    live.start();
    await settle();
    await settle();
    act(() => socket?.message(JSON.stringify({ type: 'hello', connectionId: 1, contract: 1 })));
    const say = (data: unknown) =>
        act(() => socket?.message(JSON.stringify({ type: 'event', topic: 'server.clothing', data })));
    return { ...view, router, say };
};

beforeEach(() => {
    // jsdom has the element but not its modal methods.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
    vi.stubGlobal(
        'IntersectionObserver',
        class {
            observe() {}
            disconnect() {}
        },
    );
});

/** Realtime links the tests started, stopped after each. */
const links: Realtime[] = [];

afterEach(() => {
    for (const live of links.splice(0)) {
        live.stop();
    }
    cleanup();
    vi.unstubAllGlobals();
});

describe('ClothingPage', () => {
    it('should list each resource with its state, its counts and each of its pictures once', async () => {
        serve(SERVED);
        const { findByRole, container } = await panel('/clothing');

        const card = (await findByRole('heading', { name: /^sensity_lab/ })).closest('.card') as HTMLElement;
        expect(within(card).getByText('Ready for the next restart')).toBeTruthy();
        expect(within(card).getByText('5 garments')).toBeTruthy();
        expect(container.querySelectorAll('.size-13')).toHaveLength(2);
        expect(within(card).getByRole('link', { name: /Open/ }).getAttribute('href')).toBe(
            `/clothing/${PROJECT_ID}`,
        );
    });

    it('should say clothing is off when the feature is', async () => {
        serve({
            ...SERVED,
            [`GET ${PATH}`]: answer(403, { code: 'feature_disabled', params: { held: 'owner' } }),
        });
        const { findByRole } = await panel('/clothing');

        expect(await findByRole('heading', { name: 'Clothing is off' })).toBeTruthy();
    });
});

describe('clothing tools', () => {
    it('should find a garment in every resource, and leave the search out once turned off', async () => {
        serve(SERVED);
        const { findByRole, getByRole, queryByRole } = await panel('/clothing');

        fireEvent.change(await findByRole('searchbox', { name: 'Find a garment in every resource' }), {
            target: { value: 'feet_001' },
        });
        const results = await findByRole('list', { name: 'Garments found' });
        expect(within(results).getByRole('link').getAttribute('href')).toBe(
            `/clothing/${PROJECT_ID}?tab=garments&item=feet_001`,
        );

        fireEvent.click(getByRole('switch', { name: /Find a garment in every resource/ }));
        expect(queryByRole('searchbox', { name: 'Find a garment in every resource' })).toBeNull();
        fireEvent.click(getByRole('switch', { name: /Find a garment in every resource/ }));
    });

    it('should add a tag to each garment picked, keeping the tags each had', async () => {
        const asked = serve(SERVED);
        const { findByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^000, feet_000, 1 texture/ }));
        fireEvent.click(getByRole('button', { name: /^001, feet_001/ }), { ctrlKey: true });
        const tag = getByRole('textbox', { name: 'Add a tag to each' });
        fireEvent.change(tag, { target: { value: 'Summer' } });
        fireEvent.keyDown(tag, { key: 'Enter' });
        await settle();

        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/edits?delta=1`)?.body,
        ).toEqual({
            baseRevision: 7,
            edits: [{ kind: 'setTags', ids: ['feet_000', 'feet_001'], tags: ['summer'] }],
        });
    });
});

describe('ClothingProjectPage', () => {
    it('should count what each part holds, and show the garments set aside', async () => {
        serve(SERVED);
        const { findByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}`);

        const parts = await findByRole('navigation', { name: 'Parts of the resource' });
        expect(
            within(parts)
                .getAllByRole('link')
                .map((link) => link.textContent),
        ).toEqual([
            'Garments6',
            'Findings2',
            'Duplicates1',
            'Changes1',
            'History',
            'Output formats',
            'Settings',
        ]);
        const aside = getByRole('region', { name: 'Set aside' });
        expect(within(aside).getByText('lowr_005')).toBeTruthy();
        expect(within(aside).getByRole('button', { name: 'Move lowr_005 to a pack' })).toBeTruthy();
    });

    it('should keep a model worn twice on purpose, as one edit at the revision read, and say it is done', async () => {
        const asked = serve(SERVED);
        const { findByRole } = await panel(`/clothing/${PROJECT_ID}?tab=duplicates`);

        fireEvent.click(await findByRole('button', { name: 'Keep them all' }));
        await settle();

        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/edits?delta=1`)?.body,
        ).toEqual({
            baseRevision: 7,
            edits: [{ kind: 'setDuplicateExclusions', assets: ['model-feet_000'] }],
        });
        expect(document.querySelector('output.sr-only')?.textContent).toMatch(/^Done: \w/);
    });

    it('should read the project again once someone else moved its head, and undo only the head it shows', async () => {
        const asked = serve({
            ...SERVED,
            [`POST ${PATH}/${PROJECT_ID}/edits`]: answer(409, {
                code: 'clothing_revision_moved',
                params: { revision: 8 },
            }),
            [`POST ${PATH}/${PROJECT_ID}/undo`]: NOTHING_CHANGED,
        });
        const { findByRole } = await panel(`/clothing/${PROJECT_ID}?tab=duplicates`);
        const reads = () => asked.filter((request) => request.route === `GET ${PATH}/${PROJECT_ID}`).length;
        const before = reads();

        fireEvent.click(await findByRole('button', { name: 'Keep them all' }));
        await settle();
        await settle();
        expect(reads()).toBe(before + 1);

        fireEvent.click(await findByRole('button', { name: /^Undo / }));
        await settle();
        expect(asked.map((request) => request.route)).toContain(
            `POST ${PATH}/${PROJECT_ID}/undo?delta=1&base=7`,
        );
    });

    it('should leave out every change for someone who may only look', async () => {
        serve(SERVED);
        const { findByRole, queryByRole, getByRole } = await panel(
            `/clothing/${PROJECT_ID}?tab=duplicates`,
            VIEWER,
        );

        expect(await findByRole('region', { name: 'The same model, 2 garments' })).toBeTruthy();
        expect(queryByRole('button', { name: 'Keep them all' })).toBeNull();
        expect(queryByRole('link', { name: 'Import garments' })).toBeNull();
        fireEvent.click(getByRole('link', { name: /^Garments/ }));
        await settle();
        expect(queryByRole('button', { name: 'Move lowr_005 to a pack' })).toBeNull();
    });
});

describe('server.clothing', () => {
    it('should read a project again once its head moves, and take a new state as it comes', async () => {
        const asked = serve(SERVED);
        const { findByRole, say, getAllByText } = await panel(`/clothing/${PROJECT_ID}`);
        await findByRole('navigation', { name: 'Parts of the resource' });
        const reads = () => asked.filter((request) => request.route === `GET ${PATH}/${PROJECT_ID}`).length;
        const before = reads();

        say({
            projects: [
                { id: PROJECT_ID, revision: 7, state: { state: 'building', version: 8, done: 3, total: 6 } },
            ],
        });
        await settle();
        expect(reads()).toBe(before);
        expect(getAllByText(/Building/).length).toBeGreaterThan(0);

        say({ projects: [{ id: PROJECT_ID, revision: 8, state: VIEW.state }] });
        await settle();
        expect(reads()).toBe(before + 1);
    });
});

describe('Gen9 coverage', () => {
    it('should count the garments FiveM Enhanced can draw, and show only those it cannot', async () => {
        const enhanced = {
            ...VIEW,
            project: {
                ...VIEW.project,
                target: 'enhanced' as const,
                items: VIEW.project.items.map((item) =>
                    item.id === 'feet_001'
                        ? {
                              ...item,
                              enhanced: { asset: 'gen9', firstPerson: null, alternates: [], textures: [] },
                          }
                        : item,
                ),
            },
        };
        serve({ ...SERVED, [`GET ${PATH}/${PROJECT_ID}`]: enhanced });
        const { findByText, getByRole, queryByRole } = await panel(`/clothing/${PROJECT_ID}`);

        expect(await findByText('3 garments without: FiveM Enhanced cannot draw them')).toBeTruthy();
        fireEvent.click(getByRole('button', { name: 'Without Gen9' }));
        await settle();
        expect(queryByRole('button', { name: /^001, feet_001/ })).toBeNull();
        expect(getByRole('button', { name: /^000, feet_000/ })).toBeTruthy();
    });

    it('should leave the coverage out of a Legacy resource until its switch is on', async () => {
        serve(SERVED);
        const { findByRole, queryByText } = await panel(`/clothing/${PROJECT_ID}`);

        await findByRole('navigation', { name: 'Parts of the resource' });
        expect(queryByText(/without: FiveM Enhanced/)).toBeNull();
    });
});

describe('versions', () => {
    it('should compare the version in place with the one before, garment by garment', async () => {
        serve(SERVED);
        const { findByRole } = await panel(`/clothing/${PROJECT_ID}?tab=history`);

        const compared = await findByRole('region', { name: 'Compare two versions' });
        await findByRole('list', { name: 'Compare two versions' });
        expect(within(compared).getByText('0 added, 1 changed, 0 taken out.')).toBeTruthy();
        expect(within(compared).getByText('boots')).toBeTruthy();
    });

    it("should list in a garment's panel the versions that changed it", async () => {
        serve(SERVED);
        const { findByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^001, feet_001/ }));
        const journal = await findByRole('list', { name: 'History' });
        expect(
            within(journal)
                .getAllByRole('listitem')
                .map((entry) => entry.textContent),
        ).toEqual([expect.stringMatching(/^v7a rename/)]);
    });
});

describe('Gen9 and model cleaning', () => {
    it("should show each resource's Gen9 coverage when it streams to Enhanced", async () => {
        serve({
            ...SERVED,
            [`GET ${PATH}`]: { projects: [{ ...OVERVIEW.projects[0], target: 'both' }] },
        });
        const { findByText } = await panel('/clothing');

        expect(await findByText('Gen9 0/5')).toBeTruthy();
    });

    it('should clean the models whose embedded textures no shader binds, and say what it took out', async () => {
        const asked = serve({
            ...SERVED,
            [`GET ${PATH}/${PROJECT_ID}`]: {
                ...VIEW,
                findings: [
                    ...VIEW.findings,
                    {
                        severity: 'message',
                        issue: {
                            code: 'embedded-unused',
                            itemId: 'feet_000',
                            asset: 'model-feet_000',
                            texture: 'x',
                        },
                    },
                ],
            },
        });
        const { findByRole, findByText } = await panel(`/clothing/${PROJECT_ID}?tab=findings`);

        fireEvent.click(await findByRole('button', { name: 'Clean 1 model' }));
        expect(await findByText(/1 model cleaned, 2 embedded textures taken out/)).toBeTruthy();
        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/models/clean`)?.body,
        ).toEqual({
            itemIds: ['feet_000'],
        });
    });
});

describe('merging the addon packs', () => {
    it('should preview the garments that change number before it merges them', async () => {
        const twoPacks = {
            ...VIEW,
            project: {
                ...VIEW.project,
                packs: [...VIEW.project.packs, { ...VIEW.project.packs[0]!, id: 'pack-two', name: 'second' }],
                items: VIEW.project.items.map((item) =>
                    item.id === 'lowr_000' || item.id === 'reserved' ? { ...item, packId: 'pack-two' } : item,
                ),
            },
        };
        const asked = serve({ ...SERVED, [`GET ${PATH}/${PROJECT_ID}`]: twoPacks });
        const { findByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}?tab=settings`);

        fireEvent.click(await findByRole('button', { name: 'Merge the addon packs…' }));
        const dialog = getByRole('dialog');
        expect(
            within(dialog).getByText(
                'second: 1 garment goes after those of sensity_lab, 1 reserved place dropped',
            ),
        ).toBeTruthy();
        fireEvent.click(within(dialog).getByRole('button', { name: 'Move 1 garment' }));
        await settle();
        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/edits?delta=1`)?.body,
        ).toEqual({
            baseRevision: 7,
            edits: [{ kind: 'mergeAddonPacks' }],
        });
    });
});

describe('models and the ped', () => {
    const keyed = {
        ...VIEW,
        facts: {
            ...VIEW.facts,
            'model-feet_000': {
                ...(VIEW.facts['model-feet_000'] as Extract<(typeof VIEW.facts)[string], { kind: 'model' }>),
                details: (
                    VIEW.facts['model-feet_000'] as Extract<(typeof VIEW.facts)[string], { kind: 'model' }>
                ).details!.map((drawable) => ({ ...drawable, keyedAlike: true })),
            },
        },
        findings: [
            ...VIEW.findings,
            {
                severity: 'message' as const,
                issue: {
                    code: 'embedded-unused' as const,
                    itemId: 'feet_000',
                    asset: 'model-feet_000',
                    texture: 'x',
                },
            },
        ],
    };

    it('should leave a model whose embedded textures share a code as it is, and say so', async () => {
        serve({ ...SERVED, [`GET ${PATH}/${PROJECT_ID}`]: keyed });
        const { findByRole, queryByRole, findByText, router } = await panel(
            `/clothing/${PROJECT_ID}?tab=findings`,
        );

        await findByRole('heading', { name: /Embedded texture unused/ });
        expect(queryByRole('button', { name: /^Clean / })).toBeNull();
        await router.navigate({ to: '/clothing/$id/editor', params: { id: PROJECT_ID } });
        fireEvent.click(await findByRole('button', { name: /^000, feet_000, 1 texture/ }));
        expect(await findByText(/share a code/)).toBeTruthy();
        expect(queryByRole('button', { name: 'LOD distances…' })).toBeNull();
    });

    it("should set a model's LOD distances, and offer the ped once its files are in", async () => {
        const asked = serve({
            ...SERVED,
            [`GET ${PATH}/settings`]: { ...(SERVED[`GET ${PATH}/settings`] as object), pedPreview: true },
            [`GET ${PATH}/ped/male`]: {
                gender: 'male',
                enabled: true,
                skeleton: true,
                parts: [{ slot: 'uppr', number: 0, textured: true }],
            },
            [`POST ${PATH}/${PROJECT_ID}/models/change`]: {
                models: 1,
                textures: 0,
                before: 10,
                after: 10,
                failed: [],
                view: VIEW,
            },
        });
        const { findByRole, findAllByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^000, feet_000, 1 texture/ }));
        expect((await findAllByRole('button', { name: 'On the ped' })).length).toBeGreaterThan(0);
        fireEvent.click(getByRole('button', { name: 'LOD distances…' }));
        const dialog = getByRole('dialog');
        for (const [index, input] of within(dialog).getAllByRole('spinbutton').entries()) {
            fireEvent.change(input, { target: { value: String([10, 30, 60, 120][index]) } });
        }
        fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
        await settle();
        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/models/change`)?.body,
        ).toEqual({
            itemIds: ['feet_000'],
            change: { kind: 'lodDistances', distances: [10, 30, 60, 120] },
        });
    });
});

describe('ped clips', () => {
    it('should offer the clips the ped plays once it is drawn, each with its length', async () => {
        serve({
            ...SERVED,
            [`GET ${PATH}/settings`]: {
                ...(SERVED[`GET ${PATH}/settings`] as object),
                pedPreview: true,
                pedAnimations: true,
            },
            [`GET ${PATH}/ped/male`]: {
                gender: 'male',
                enabled: true,
                skeleton: true,
                parts: [{ slot: 'uppr', number: 0, textured: true }],
                clips: [{ file: 'move_m@generic.ycd', name: 'walk', milliseconds: 1200, boundPercent: 96 }],
            },
        });
        const { findByRole, findAllByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^000, feet_000, 1 texture/ }));
        const toggle = (await findAllByRole('button', { name: 'On the ped' }))[0]!;
        fireEvent.click(toggle);
        const picker = (await findAllByRole('combobox', { name: 'Clip the ped plays' }))[0]!;
        expect(
            within(picker)
                .getAllByRole('option')
                .map((option) => option.textContent),
        ).toEqual(['Standing still', 'walk · 1.2s']);
        fireEvent.click(toggle);
    });
});

describe('garment filters in the address', () => {
    it('should read the narrowing from the address and write each change back to it', async () => {
        serve(SERVED);
        const { findByRole, getByRole, queryByRole, router } = await panel(
            `/clothing/${PROJECT_ID}?q=feet_001`,
        );

        expect(
            ((await findByRole('searchbox', { name: 'Name, number or file' })) as HTMLInputElement).value,
        ).toBe('feet_001');
        expect(queryByRole('button', { name: /^000, feet_000/ })).toBeNull();

        fireEvent.click(getByRole('button', { name: 'Changed' }));
        await settle();
        expect(router.state.location.search).toEqual({ q: 'feet_001', only: 'changed' });
    });
});

describe('ClothingImportPage', () => {
    it('should send the files, show what they hold, and import the garments, the unresolved file left out', async () => {
        const asked = serve(SERVED);
        const { container, findByRole, router } = await panel(`/clothing/${PROJECT_ID}/import`);
        const input = container.querySelector<HTMLInputElement>('input[type="file"]:not([webkitdirectory])');
        const file = new File(['ydd!'], 'mp_m_freemode_01_mp_m_lab^feet_002_u.ydd');

        fireEvent.change(input as HTMLInputElement, { target: { files: [file] } });
        const importing = await findByRole('button', { name: /^Import \d garments?$/ });
        expect(within(container).getByText('boots_red.ydd')).toBeTruthy();
        expect(asked.map((request) => request.route)).toEqual(
            expect.arrayContaining([
                `POST ${PATH}/uploads`,
                `PUT ${PATH}/uploads/upload-1/files?path=${encodeURIComponent(file.name)}`,
                `GET ${PATH}/${PROJECT_ID}/imports/upload-1`,
            ]),
        );

        fireEvent.click(importing);
        await waitFor(() => expect(router.state.location.pathname).toBe(`/clothing/${PROJECT_ID}`));
        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/imports/upload-1/apply`)
                ?.body,
        ).toEqual({
            packId: null,
            forcedGender: null,
            resolutions: [],
            leaveOut: ['boots_red.ydd'],
        });
    });
});

describe('ClothingImportPage with packages', () => {
    it('should add the garments of .vestfile files whole, and say what they held that could not come', async () => {
        const asked = serve(SERVED);
        const { container, findByRole } = await panel(`/clothing/${PROJECT_ID}/import`);
        const input = container.querySelector<HTMLInputElement>('input[type="file"]:not([webkitdirectory])');

        fireEvent.change(input as HTMLInputElement, {
            target: {
                files: [new File(['vest'], 'feet_000_m.vestfile'), new File(['dct'], 'hats.dctpackage')],
            },
        });

        const done = await findByRole('region', { name: 'Garments added' });
        expect(within(done).getByText('2 garments added from Vestium and DurtyClothTool files')).toBeTruthy();
        expect(within(done).getByText('3 tattoos left out: a resource holds no tattoos')).toBeTruthy();
        expect(
            asked.find((request) => request.route === `POST ${PATH}/${PROJECT_ID}/packages/upload-1`)?.body,
        ).toEqual({
            packId: null,
        });
    });

    it('should ask for the packages on their own when other files come with them', async () => {
        serve(SERVED);
        const { container, findByRole } = await panel(`/clothing/${PROJECT_ID}/import`);
        const input = container.querySelector<HTMLInputElement>('input[type="file"]:not([webkitdirectory])');

        fireEvent.change(input as HTMLInputElement, {
            target: {
                files: [new File(['vest'], 'feet_000_m.vestfile'), new File(['ydd'], 'jbib_000_u.ydd')],
            },
        });

        expect((await findByRole('alert')).textContent).toContain('on their own');
    });
});

describe('ClothingEditorPage', () => {
    it('should list the garments by slot as Vestium does, the heaviest first when asked', async () => {
        serve(SERVED);
        const { findByRole, getByRole, getAllByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);
        const shoes = () =>
            within(getByRole('list', { name: /Shoes/ }))
                .getAllByRole('button')
                .map((row) => row.getAttribute('aria-label')?.split(', ')[1]);

        expect(await findByRole('region', { name: 'Set aside' })).toBeTruthy();
        expect(getAllByRole('button', { name: /^000, / }).length).toBeGreaterThan(0);
        expect(shoes()).toEqual(['feet_000', 'feet_001', 'feet_000', 'Reserved place']);

        fireEvent.change(getByRole('combobox', { name: 'Order of the list' }), {
            target: { value: 'weight' },
        });
        expect(shoes()).toEqual(['feet_001', 'feet_000', 'feet_000', 'Reserved place']);
    });

    it('should open a garment picked in the list, with its slot and its sound', async () => {
        serve(SERVED);
        const { findByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^001, feet_001/ }));
        await settle();

        expect((getByRole('textbox', { name: 'Name of the garment' }) as HTMLInputElement).value).toBe(
            'feet_001',
        );
        expect((getByRole('combobox', { name: 'Slot' }) as HTMLSelectElement).value).toBe('feet');
        expect(
            within(getByRole('combobox', { name: 'Sound' }))
                .getAllByRole('option')
                .map((option) => option.textContent),
        ).toEqual(['Game default', 'shoe_trainers', 'cloth_lower_cotton']);
    });

    it('should draw the garment in the texture picked in its list', async () => {
        serve(SERVED);
        const { findByRole, getByRole, getAllByTestId } = await panel(`/clothing/${PROJECT_ID}/editor`);
        const worn = () => getAllByTestId('preview').map((preview) => preview.dataset.texture);

        fireEvent.click(await findByRole('button', { name: /^001, feet_001/ }));
        await settle();
        expect(worn()).toEqual(['texture-feet_001', 'texture-feet_001']);
        expect(getByRole('button', { name: /^Texture a:/ }).getAttribute('aria-pressed')).toBe('true');

        fireEvent.click(getByRole('button', { name: /^Texture b:/ }));
        await settle();
        expect(worn()).toEqual(['texture-feet_001b', 'texture-feet_001b']);
        expect(getByRole('button', { name: /^Texture b:/ }).getAttribute('aria-pressed')).toBe('true');
    });

    it('should show the triangles of each level of detail the build read', async () => {
        serve(SERVED);
        const { findByRole, getByRole } = await panel(`/clothing/${PROJECT_ID}/editor`);

        fireEvent.click(await findByRole('button', { name: /^000, feet_000, 1 texture/ }));
        await settle();

        expect(
            within(getByRole('list', { name: 'Levels of detail' }))
                .getAllByRole('listitem')
                .map((level) => level.title),
        ).toEqual([
            'High: 1,824 triangles, 1,290 vertices',
            'Medium: 912 triangles, 655 vertices',
            'Low: none',
            'Very low: none',
        ]);
    });
});
