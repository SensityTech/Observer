// The Cloth Resource Manager from end to end, on the page the flows signed in: a resource made
// from real garments of a Vestium build, built, put in place at the next start of the fake
// FXServer, put back, a version restored, a garment brought back from the trash and a level of detail
// made again. Skipped
// unless E2E_CLOTHING_RESOURCE names the folder of a resource Vestium built, whose `stream/` the
// garments are taken from: they are not the project's to ship.
import { appendFileSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import type { ClothingProjectView } from '../src/api/generated/clothing/ClothingProjectView';
import type { Deployment } from '../src/api/generated/clothing/Deployment';
import type { ImportAnalysis } from '../src/api/generated/clothing/ImportAnalysis';
import type { LevelsPreview } from '../src/api/generated/clothing/LevelsPreview';
import type { ModelsCleaned } from '../src/api/generated/clothing/ModelsCleaned';
import type { TrashEntry } from '../src/api/generated/clothing/TrashEntry';
import type { UploadView } from '../src/api/generated/clothing/UploadView';
import type { VersionInfo } from '../src/api/generated/clothing/VersionInfo';
import type { VersionView } from '../src/api/generated/clothing/VersionView';
import { en } from '../src/i18n/english';
import { api, inTurn, ok, restart } from './panel';

const RESOURCE = 'e2e_clothes';
const patience = 120_000;

/** A male top of the build and its textures, by the names Vestium gave them. */
const garmentFiles = (resource: string) => {
    const stream = join(resource, 'stream');
    const collection = readdirSync(stream).find(
        (name) => name.startsWith('mp_m_freemode_01') && !name.endsWith('.ymt'),
    );
    if (collection === undefined) {
        throw new Error(`${stream} holds no male collection`);
    }
    const tops = join(stream, collection, 'jbib');
    const names = readdirSync(tops);
    for (const model of names.filter((name) => /\^jbib_\d{3}_u\.ydd$/.test(name))) {
        const number = /_(\d{3})_u\.ydd$/.exec(model)?.[1];
        const textures = names.filter(
            (name) => name.includes(`^jbib_diff_${number}_`) && name.endsWith('.ytd'),
        );
        if (textures.length > 0) {
            return [model, ...textures].map((name) => ({ name, path: join(tops, name) }));
        }
    }
    throw new Error(`${tops} holds no top with its textures`);
};

const project = async (page: Page, id: string) =>
    ok<ClothingProjectView>(await api(page, 'GET', `/servers/default/clothing/${id}`), 'the project');

const ready = (page: Page, id: string) =>
    expect
        .poll(async () => (await project(page, id)).state.state, { timeout: patience, intervals: [500] })
        .toBe('ready');

/** The latest deployment once it is `version`'s, ended as `wanted`. */
const deployed = (page: Page, id: string, version: number, wanted: Deployment['outcome']) =>
    expect
        .poll(
            async () => {
                const history = ok<Deployment[]>(
                    await api(page, 'GET', `/servers/default/clothing/${id}/deployments`),
                    'the deployments',
                );
                const latest = history.at(0);
                return latest === undefined ? null : `${latest.version} ${latest.outcome}`;
            },
            { timeout: patience, intervals: [500] },
        )
        .toBe(`${version} ${wanted}`);

export const clothingFlows = (page: () => Page, env: (name: string) => string) => {
    const resource = process.env.E2E_CLOTHING_RESOURCE;
    const skipped = 'E2E_CLOTHING_RESOURCE names no Vestium build';
    let id = '';

    test('a resource made from real garments builds, goes in place at the next start and comes back', async () => {
        test.skip(resource === undefined, skipped);
        test.setTimeout(patience * 3);
        const at = page();
        const created = ok<ClothingProjectView>(
            await api(at, 'POST', '/servers/default/clothing', {
                resource: RESOURCE,
                category: '[clothes]',
                target: 'legacy',
            }),
            'the project',
        );
        id = created.project.id;

        const upload = ok<UploadView>(
            await api(at, 'POST', '/servers/default/clothing/uploads'),
            'an upload',
        ).id;
        // One after the other: the files of one upload are written to one list.
        await inTurn(garmentFiles(resource ?? ''), async (file) => {
            const path = encodeURIComponent(`male/${file.name}`);
            ok<UploadView>(
                await api(
                    at,
                    'PUT',
                    `/servers/default/clothing/uploads/${upload}/files?path=${path}`,
                    undefined,
                    [...readFileSync(file.path)],
                ),
                file.name,
            );
        });
        const analysis = ok<ImportAnalysis>(
            await api(at, 'GET', `/servers/default/clothing/${id}/imports/${upload}`),
            'the analysis',
        );
        expect(analysis.garments).toBe(1);
        const imported = ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/imports/${upload}/apply`, {}),
            'the import',
        );
        expect(imported.project.items).toHaveLength(1);
        const model = imported.project.items[0].asset ?? '';
        expect(imported.facts[model]?.kind).toBe('model');

        await ready(at, id);
        // FXServer starts the resource only once its cfg ensures it.
        appendFileSync(join(env('E2E_SERVER_DATA'), 'server.cfg'), `ensure ${RESOURCE}\n`);
        await restart(at);
        await deployed(at, id, imported.revision, 'started');
        const manifest = readFileSync(
            join(env('E2E_SERVER_DATA'), 'resources', '[clothes]', RESOURCE, 'fxmanifest.lua'),
            'utf8',
        );
        expect(manifest).toContain('observer_clothing.lua');

        await at.getByRole('link', { name: en.nav.clothing, exact: true }).click();
        await expect(at.getByText(RESOURCE).first()).toBeVisible();
        await at.screenshot({ path: 'e2e/results/clothing-list.png' });
    });

    test('a second version goes in place, is put back on request, and the first comes back', async () => {
        test.skip(resource === undefined, skipped);
        test.setTimeout(patience * 3);
        const at = page();
        const head = await project(at, id);
        const item = head.project.items[0];
        const renamed = ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/edits`, {
                baseRevision: head.revision,
                edits: [{ kind: 'renameItem', id: item.id, label: 'E2E hoodie' }],
            }),
            'a rename',
        );
        await ready(at, id);
        await restart(at);
        await deployed(at, id, renamed.revision, 'started');

        const asked = ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/rollback`),
            'the roll back',
        );
        expect(asked.state.state).toBe('rollingBack');
        await restart(at);
        await deployed(at, id, renamed.revision, 'rolledBack');
    });

    test('an old version is restored and a deleted garment comes back from the trash', async () => {
        test.skip(resource === undefined, skipped);
        const at = page();
        const versions = ok<VersionInfo[]>(
            await api(at, 'GET', `/servers/default/clothing/${id}/versions`),
            'the versions',
        );
        const imported = versions.find((version) => version.cause.kind === 'imported');
        expect(imported).toBeDefined();
        const restored = ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/versions/${imported?.number}/restore`),
            'the restore',
        );
        expect(restored.project.items[0].label).not.toBe('E2E hoodie');

        const item = restored.project.items[0];
        ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/edits`, {
                baseRevision: restored.revision,
                edits: [{ kind: 'removeItems', ids: [item.id] }],
            }),
            'the removal',
        );
        const trash = ok<TrashEntry[]>(
            await api(at, 'GET', `/servers/default/clothing/${id}/trash`),
            'the trash',
        );
        expect(trash.map((entry) => entry.id)).toContain(item.id);
        const back = ok<ClothingProjectView>(
            await api(at, 'POST', `/servers/default/clothing/${id}/trash/${item.id}/restore`),
            'the trash restore',
        );
        expect(
            back.project.items.some((garment) => garment.id === item.id && garment.kind === 'drawable'),
        ).toBe(true);
    });

    test("a garment's medium level of detail is made again from its high level, previewed first, and goes in place at the next start", async () => {
        test.skip(resource === undefined, skipped);
        test.setTimeout(patience * 3);
        const at = page();
        const head = await project(at, id);
        // The garment the trash gave back, wherever it now stands among the project's items.
        const item = head.project.items.find((garment) => garment.asset !== null);
        if (item === undefined) {
            throw new Error(`no garment of ${id} holds a model`);
        }
        const change = { itemIds: [item.id], change: { kind: 'decimateLod', level: 1, ratio: 0.5 } };

        const preview = ok<LevelsPreview>(
            await api(at, 'POST', `/servers/default/clothing/${id}/models/levels`, change),
            'the preview',
        );
        const medium = preview.levels.find((level) => level.level === 1 && level.skipped === null);
        expect(medium, JSON.stringify(preview)).toBeDefined();
        expect(medium?.triangles).toBeLessThan(medium?.highTriangles ?? 0);
        expect((await project(at, id)).revision, 'a preview changes nothing').toBe(head.revision);

        const made = ok<ModelsCleaned>(
            await api(at, 'POST', `/servers/default/clothing/${id}/models/change`, change),
            'the level made',
        );
        expect(made.levels).toBeGreaterThan(0);
        const remade = made.view.project.items.find((garment) => garment.id === item.id);
        expect(remade?.asset).not.toBe(item.asset);
        const versions = ok<VersionInfo[]>(
            await api(at, 'GET', `/servers/default/clothing/${id}/versions`),
            'the versions',
        );
        expect(versions.find((version) => version.head)?.touched).toContain(item.id);
        // The version before keeps the model as it was, to restore or roll back to.
        const before = ok<VersionView>(
            await api(at, 'GET', `/servers/default/clothing/${id}/versions/${String(head.revision)}`),
            'the version before',
        );
        expect(before.project.items.find((garment) => garment.id === item.id)?.asset).toBe(item.asset);

        await ready(at, id);
        await restart(at);
        await deployed(at, id, made.view.revision, 'started');
    });
};
