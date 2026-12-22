import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import type { LiveKitSettings } from '../api/generated/LiveKitSettings';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const words = en.settings.livekit;
const items = en.settings.items;

const STORED: LiveKitSettings = {
    url: 'wss://live.example.com',
    apiKey: 'APIkey',
    version: 2,
    updatedAt: '2026-12-17T03:00:00Z',
};

/** The LiveKit category over a server that holds `now`, each save kept in the list returned. */
const serve = (now: LiveKitSettings | null, refusal?: { code: string; params: object }) => {
    const sent: unknown[] = [];
    let forgotten = false;
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            if (route === 'GET /settings/livekit') {
                return Response.json(forgotten ? null : now);
            }
            if (route === 'PUT /settings/livekit') {
                const body = JSON.parse(String(init.body)) as Record<string, string>;
                sent.push(body);
                if (refusal !== undefined) {
                    return Response.json(refusal, { status: 400 });
                }
                return Response.json({ ...STORED, ...body, version: (now?.version ?? 0) + 1 });
            }
            if (route === 'DELETE /settings/livekit') {
                forgotten = true;
                return new Response(null, { status: 204 });
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const save = () => fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

describe('LiveKit settings', () => {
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

    it('should walk through the setup and send the secret on the first save', async () => {
        const sent = serve(null);
        await openSettings('/settings/livekit');

        expect(await screen.findByText(words.steps.title)).not.toBeNull();
        fireEvent.change(field(items.livekitUrl.label), { target: { value: 'wss://live.example.com' } });
        fireEvent.change(field(items.livekitKey.label), { target: { value: 'APIkey' } });
        fireEvent.change(field(items.livekitSecret.label), { target: { value: 'secret' } });
        save();

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({ url: 'wss://live.example.com', apiKey: 'APIkey', apiSecret: 'secret' });
        expect(await screen.findByText(words.turnedOn)).not.toBeNull();
        expect(screen.getByRole('button', { name: en.common.reload })).not.toBeNull();
    });

    it('should ask to load the page again once the server has another address, not another key', async () => {
        serve(STORED);
        await openSettings('/settings/livekit');

        fireEvent.change(await screen.findByLabelText(items.livekitKey.label), {
            target: { value: 'APIother' },
        });
        save();
        expect(await screen.findByText(words.saved)).not.toBeNull();
        expect(screen.queryByRole('button', { name: en.common.reload })).toBeNull();

        fireEvent.change(field(items.livekitUrl.label), { target: { value: 'wss://other.example.com' } });
        save();
        expect(await screen.findByRole('button', { name: en.common.reload })).not.toBeNull();
    });

    it('should say nothing more of the last save once the server is forgotten', async () => {
        serve(STORED);
        await openSettings('/settings/livekit');
        fireEvent.change(await screen.findByLabelText(items.livekitUrl.label), {
            target: { value: 'wss://other.example.com' },
        });
        save();
        expect(await screen.findByText(words.saved)).not.toBeNull();

        fireEvent.click(screen.getByRole('button', { name: words.forget.button }));
        fireEvent.click(await screen.findByRole('button', { name: words.forget.submit }));
        expect(await screen.findByText(words.steps.title)).not.toBeNull();
        expect(screen.queryByText(words.saved)).toBeNull();
        expect(screen.queryByRole('button', { name: en.common.reload })).toBeNull();
    });

    it('should keep the stored secret unless it is replaced', async () => {
        const sent = serve(STORED);
        await openSettings('/settings/livekit');

        expect(await screen.findByText(en.settings.secret.saved)).not.toBeNull();
        fireEvent.change(field(items.livekitUrl.label), { target: { value: 'wss://other.example.com' } });
        save();

        await waitFor(() => expect(sent).toHaveLength(1));
        expect(sent[0]).toEqual({ url: 'wss://other.example.com', apiKey: 'APIkey', version: 2 });
    });

    it('should say under the field what the server refused in it', async () => {
        serve(STORED, { code: 'invalid_livekit_settings', params: { field: 'url' } });
        await openSettings('/settings/livekit');

        fireEvent.change(await screen.findByLabelText(items.livekitUrl.label), {
            target: { value: 'https://live.example.com' },
        });
        save();

        expect(await screen.findByText(en.errors.invalid_livekit_settings({ field: 'url' }))).not.toBeNull();
        expect(field(items.livekitUrl.label).getAttribute('aria-invalid')).toBe('true');
    });
});
