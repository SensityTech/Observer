import { act, renderHook } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { settled, useDraft } from './draft';

const STORED = { enabled: false, message: 'Ask on our Discord.', channels: ['chat'] };

const form = () => renderHook(({ stored }) => useDraft(stored), { initialProps: { stored: STORED } });

describe('useDraft', () => {
    it('should show what a colleague saved while nothing is typed', () => {
        const { result, rerender } = form();

        rerender({ stored: { ...STORED, enabled: true } });

        expect(result.current.draft).toEqual({ ...STORED, enabled: true });
    });

    it('should keep what is typed over what a colleague saved, and show the rest of it', () => {
        const { result, rerender } = form();
        act(() => result.current.setDraft({ message: 'Come back tomorrow.' }));

        rerender({ stored: { enabled: true, message: 'Closed tonight.', channels: ['chat'] } });

        expect(result.current.draft).toEqual({
            enabled: true,
            message: 'Come back tomorrow.',
            channels: ['chat'],
        });
    });

    it('should follow again a field put back to what is stored', () => {
        const { result, rerender } = form();
        act(() => result.current.setDraft({ channels: ['chat', 'police'] }));
        act(() => result.current.setDraft(({ channels }) => ({ channels: channels.slice(0, 1) })));

        rerender({ stored: { ...STORED, channels: ['chat', 'bank'] } });

        expect(result.current.draft.channels).toEqual(['chat', 'bank']);
    });

    it('should show at once what Observer stored of what was sent, and keep what was typed since', () => {
        const { result, rerender } = form();
        act(() => result.current.setDraft({ enabled: true, message: ' Closed. ' }));
        const sent = result.current.draft;
        act(() => result.current.setDraft({ enabled: false }));

        const saved = { ...sent, message: 'Closed.' };
        act(() => result.current.kept(sent, saved));
        expect(result.current.draft).toEqual({ ...saved, enabled: false });

        rerender({ stored: saved });
        rerender({ stored: { ...saved, message: 'Closed until noon.' } });
        expect(result.current.draft).toEqual({ ...saved, enabled: false, message: 'Closed until noon.' });
    });

    it('should drop what is typed for what is stored now', () => {
        const { result, rerender } = form();
        act(() => result.current.setDraft({ message: 'Come back tomorrow.' }));
        rerender({ stored: { ...STORED, message: 'Closed tonight.' } });

        act(() => result.current.discard());

        expect(result.current.draft.message).toBe('Closed tonight.');
    });
});

describe('settled', () => {
    it('should take what is stored for what was sent, and keep what was typed since', () => {
        const sent = { times: ['04:00'], warnings: [15] };

        expect(
            settled({ times: ['04:00', '18:00'], warnings: [15] }, sent, {
                times: ['04:00'],
                warnings: [15, 5],
            }),
        ).toEqual({ times: ['04:00', '18:00'], warnings: [15, 5] });
    });
});
