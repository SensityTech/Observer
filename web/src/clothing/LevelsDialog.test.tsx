/// <reference types="vitest/jsdom" />
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { clothingProjectQuery } from '../api/clothing';
import type { LevelsPreview } from '../api/generated/clothing/LevelsPreview';
import type { ModelsCleaned } from '../api/generated/clothing/ModelsCleaned';
import { I18nProvider } from '../i18n/I18nProvider';
import { PROJECT_ID, VIEW } from './fixtures';
import { LevelsDialog } from './LevelsDialog';

const PREVIEW: LevelsPreview = {
    levels: [
        {
            itemId: 'feet_000',
            asset: 'model-feet_000',
            drawable: 0,
            level: 1,
            highTriangles: 1288,
            triangles: 644,
            error: 0.0042,
            skipped: null,
            copiedFrom: null,
        },
        {
            itemId: 'feet_000',
            asset: 'model-feet_000',
            drawable: 0,
            level: 2,
            highTriangles: 1288,
            triangles: 0,
            error: 0,
            skipped: 'the level is made already',
            copiedFrom: null,
        },
        {
            itemId: 'feet_000',
            asset: 'model-feet_000',
            drawable: 0,
            level: 3,
            highTriangles: 1288,
            triangles: 28,
            error: 0,
            skipped: null,
            copiedFrom: 2,
        },
    ],
    failed: [],
};

const DONE: ModelsCleaned = {
    models: 1,
    textures: 0,
    levels: 2,
    before: 2048,
    after: 3072,
    failed: [],
    view: VIEW,
};

const json = (body: unknown) =>
    new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });

beforeAll(() => {
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
        this.open = true;
    };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
        this.open = false;
    };
});

afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
});

describe('LevelsDialog', () => {
    it('should show what each level would come to, then make them as one change', async () => {
        const asked: { route: string; body: unknown }[] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (input: string, init: RequestInit) => {
                const route = `${init.method} ${new URL(input, 'http://localhost').pathname}`;
                asked.push({ route, body: JSON.parse(String(init.body)) });
                return json(route.endsWith('/models/levels') ? PREVIEW : DONE);
            }),
        );
        const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
        client.setQueryData(clothingProjectQuery(PROJECT_ID).queryKey, VIEW);
        render(
            <QueryClientProvider client={client}>
                <I18nProvider>
                    <LevelsDialog project={PROJECT_ID} itemIds={['feet_000']} onClose={() => {}} />
                </I18nProvider>
            </QueryClientProvider>,
        );

        expect(await screen.findByText('1,288 → 644')).toBeTruthy();
        expect(screen.getByText('4.2 mm')).toBeTruthy();
        expect(screen.getByText(/the level is made already/)).toBeTruthy();
        expect(screen.getByText('1,288 → 28')).toBeTruthy();
        expect(screen.getByText('Copies the low level, which is lighter')).toBeTruthy();
        fireEvent.click(screen.getByRole('button', { name: 'Make 2 levels' }));

        expect(await screen.findByText(/2 levels made in 1 model, as one version/)).toBeTruthy();
        expect(asked.map((one) => one.route.replace(/^.*\/clothing\/[^/]+/, ''))).toEqual([
            '/models/levels',
            '/models/change',
        ]);
        expect(asked[1]?.body).toEqual({ itemIds: ['feet_000'], change: { kind: 'generateLods' } });
    });

    it('should say in words why a model was left as it was, with OpenRage’s own beside', async () => {
        const preview: LevelsPreview = {
            ...PREVIEW,
            failed: [
                {
                    itemId: 'feet_000',
                    asset: 'model-feet_000',
                    cause: 'unreadable',
                    reason: 'Invalid RSC7 magic',
                },
            ],
        };
        vi.stubGlobal(
            'fetch',
            vi.fn(async () => json(preview)),
        );
        const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
        client.setQueryData(clothingProjectQuery(PROJECT_ID).queryKey, VIEW);
        render(
            <QueryClientProvider client={client}>
                <I18nProvider>
                    <LevelsDialog project={PROJECT_ID} itemIds={['feet_000']} onClose={() => {}} />
                </I18nProvider>
            </QueryClientProvider>,
        );

        expect(await screen.findByText(/OpenRage does not read the file/)).toBeTruthy();
        expect(screen.getByText('(Invalid RSC7 magic)')).toBeTruthy();
    });

    it('should ask for one level again at the share of triangles picked', async () => {
        const asked: unknown[] = [];
        vi.stubGlobal(
            'fetch',
            vi.fn(async (_: string, init: RequestInit) => {
                asked.push(JSON.parse(String(init.body)));
                return json(PREVIEW);
            }),
        );
        const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
        render(
            <QueryClientProvider client={client}>
                <I18nProvider>
                    <LevelsDialog project={PROJECT_ID} itemIds={['feet_000']} onClose={() => {}} />
                </I18nProvider>
            </QueryClientProvider>,
        );
        await screen.findByText('1,288 → 644');

        fireEvent.click(screen.getByRole('button', { name: 'One level again' }));
        fireEvent.change(screen.getByRole('combobox', { name: 'Level' }), { target: { value: '2' } });
        await screen.findByText('1,288 → 644');

        expect(asked.at(-1)).toEqual({
            itemIds: ['feet_000'],
            change: { kind: 'decimateLod', level: 2, ratio: 0.25 },
        });
    });
});
