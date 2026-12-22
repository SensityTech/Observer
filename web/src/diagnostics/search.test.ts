import { describe, expect, it } from 'vitest';

import { parseDiagnosticsSearch } from './search';

describe('parseDiagnosticsSearch', () => {
    it('should read the crash a link names, and leave out what names none', () => {
        expect(parseDiagnosticsSearch({ crash: 12 })).toEqual({ crash: 12 });
        expect(parseDiagnosticsSearch({ crash: '12' })).toEqual({ crash: 12 });
        for (const crash of [undefined, null, '', 'last', '-3', 0, -1, 1.5, 2 ** 60, [12]]) {
            expect(parseDiagnosticsSearch({ crash })).toEqual({});
        }
    });
});
