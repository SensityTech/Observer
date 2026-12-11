import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FeatureList } from '../api/generated/FeatureList';
import type { RecordingsSettings } from '../api/generated/RecordingsSettings';
import { en } from '../i18n/english';
import { openSettings } from './fixtures';

const words = en.recordings.settings;
const items = en.settings.items;

const features = (enabled: boolean): FeatureList => ({
    features: [
        {
            feature: 'recordings',
            enabled,
            running: enabled,
            held: null,
            requires: ['views'],
            turnOn: 'nextServerStart',
            turnOff: 'nextServerStart',
            changedAt: null,
            reach: {
                listens: [],
                tasks: [],
                whileOff: [],
                files: [],
                serverFolder: 'untouched',
                routes: [],
                topics: [],
            },
        },
    ],
});

/** Observer with the recordings on or off, each save of their settings kept in the list returned. */
const serve = (enabled: boolean, stored: RecordingsSettings = { minutes: 2, keep: 100, killer: true }) => {
    const sent: unknown[] = [];
    vi.stubGlobal(
        'fetch',
        vi.fn(async (input: string, init: RequestInit) => {
            const route = `${init.method ?? 'GET'} ${String(input).replace(/^\/api/, '')}`;
            if (route === 'GET /features') {
                return Response.json(features(enabled));
            }
            if (route === 'GET /servers/default/recordings/settings') {
                return Response.json(stored);
            }
            if (route === 'PUT /servers/default/recordings/settings') {
                const body = JSON.parse(String(init.body)) as RecordingsSettings;
                sent.push(body);
                return Response.json(body);
            }
            return Response.json({ code: 'not_found', params: {} }, { status: 404 });
        }),
    );
    return sent;
};

describe('Recordings settings', () => {
    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it("should save the minutes a game keeps, the recordings kept and the killer's view, refusing a count out of range", async () => {
        const sent = serve(true);
        await openSettings('/settings/features');
        await waitFor(() => expect(screen.getByText(items.recordingsMinutes.label)).not.toBeNull());

        fireEvent.click(screen.getByRole('radio', { name: words.minutes(4) }));
        const keep = screen.getByLabelText(items.recordingsKeep.label);
        fireEvent.change(keep, { target: { value: '5' } });
        fireEvent.click(screen.getByLabelText(items.recordingsKiller.label));
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        expect(screen.getByText(words.keepInvalid('10', '1,000'))).not.toBeNull();
        expect(sent).toEqual([]);

        fireEvent.change(keep, { target: { value: '250' } });
        fireEvent.click(screen.getByRole('button', { name: en.settings.bar.save }));

        await waitFor(() => expect(sent).toEqual([{ minutes: 4, keep: 250, killer: false }]));
    });

    it('should not show the settings while the recordings are off', async () => {
        serve(false);
        await openSettings('/settings/features');

        expect(screen.queryByText(items.recordingsMinutes.label)).toBeNull();
    });
});
