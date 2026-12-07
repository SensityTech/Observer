import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { keepStamps } from './fold';

describe('keepStamps', () => {
    afterEach(cleanup);

    it('should keep each day and time of a sentence on one line, and leave the rest free to wrap', () => {
        const { container } = render(
            <p>{keepStamps('4 at the peak, at 2026-12-07 11:26. Percentiles since 2026-12-06.')}</p>,
        );

        const kept = [...container.querySelectorAll('span.whitespace-nowrap')].map(
            (span) => span.textContent,
        );
        expect(kept).toEqual(['2026-12-07 11:26', '2026-12-06']);
        expect(container.textContent).toBe(
            '4 at the peak, at 2026-12-07 11:26. Percentiles since 2026-12-06.',
        );
    });
});
