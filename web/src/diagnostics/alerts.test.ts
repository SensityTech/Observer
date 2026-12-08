import { describe, expect, it } from 'vitest';

import type { Alert } from '../api/generated/Alert';
import { onDiagnostics } from './alerts';
import { CRASH_ALERT, SHELL_ALERT } from './fixtures';

const NOT_LISTED: Alert = {
    key: 'listing:3',
    kind: 'notListed',
    at: '2026-10-29T13:50:00Z',
    lastAt: '2026-10-29T14:05:30Z',
    count: 32,
    name: null,
    parent: null,
    crash: null,
};

describe('onDiagnostics', () => {
    it('should keep the alerts the Diagnostics page shows, and leave the server list to the console findings', () => {
        expect(onDiagnostics([NOT_LISTED, SHELL_ALERT, CRASH_ALERT])).toEqual([SHELL_ALERT, CRASH_ALERT]);
        expect(onDiagnostics([NOT_LISTED])).toEqual([]);
    });
});
