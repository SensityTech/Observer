/// <reference types="vitest/jsdom" />
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { I18nProvider } from '../i18n/I18nProvider';
import { HelpDialog } from './HelpDialog';

const open = async () => {
    const router = createRouter({
        routeTree: createRootRoute({
            component: () => <HelpDialog id="r1" start="guide" onClose={() => {}} />,
        }),
        history: createMemoryHistory({ initialEntries: ['/'] }),
    });
    render(
        <I18nProvider>
            <RouterProvider router={router} />
        </I18nProvider>,
    );
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
};

beforeAll(() => {
    HTMLDialogElement.prototype.showModal ??= function showModal(this: HTMLDialogElement) {
        this.setAttribute('open', '');
    };
    HTMLDialogElement.prototype.close ??= function close(this: HTMLDialogElement) {
        this.removeAttribute('open');
    };
});

afterEach(cleanup);

describe('HelpDialog', () => {
    it('should tell how a resource works, each part with the page that shows it, then the keys', async () => {
        await open();

        expect(screen.getByText('Reserved places')).toBeTruthy();
        expect(screen.getByRole('link', { name: 'Open Findings' }).getAttribute('href')).toBe(
            '/clothing/r1?tab=findings',
        );
        fireEvent.click(screen.getByRole('button', { name: 'Keyboard shortcuts' }));

        expect(screen.getByText('Replace with reserved places')).toBeTruthy();
    });
});
