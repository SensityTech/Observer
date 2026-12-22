import {
    createMemoryHistory,
    createRootRoute,
    createRoute,
    createRouter,
    Link,
    Outlet,
    RouterProvider,
} from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { en } from '../i18n/english';
import { I18nProvider } from '../i18n/I18nProvider';
import { leavePage } from '../lib/leaving';
import { UnsavedGuard } from './UnsavedGuard';

const words = en.common.unsaved;

const saved = vi.fn();

function Edited() {
    const [dirty, setDirty] = useState(false);
    return (
        <>
            <UnsavedGuard
                dirty={dirty}
                onSave={() => {
                    saved();
                    setDirty(false);
                }}
            />
            <p>Edited page</p>
            <button type="button" onClick={() => setDirty(true)}>
                Type
            </button>
            <button type="button" onClick={() => setDirty(false)}>
                The save ends
            </button>
            <Link to="/" hash="part">
                A part of it
            </Link>
            <Link to="/about">Elsewhere</Link>
        </>
    );
}

function OneOfTwo({ name }: { name: string }) {
    const [dirty, setDirty] = useState(false);
    return (
        <>
            <UnsavedGuard dirty={dirty} onSave={() => setDirty(false)} />
            <button type="button" onClick={() => setDirty(true)}>
                Type in the {name}
            </button>
            <button type="button" onClick={() => setDirty(false)}>
                The save of the {name} ends
            </button>
        </>
    );
}

function TwoForms() {
    return (
        <>
            <p>Two forms</p>
            <OneOfTwo name="first" />
            <OneOfTwo name="second" />
            <Link to="/about">Elsewhere</Link>
        </>
    );
}

const open = async (at = '/', shown = 'Edited page') => {
    const root = createRootRoute({ component: Outlet });
    const router = createRouter({
        routeTree: root.addChildren([
            createRoute({ getParentRoute: () => root, path: '/', component: Edited }),
            createRoute({ getParentRoute: () => root, path: '/two', component: TwoForms }),
            createRoute({
                getParentRoute: () => root,
                path: '/about',
                component: () => <p>Another page</p>,
            }),
        ]),
        history: createMemoryHistory({ initialEntries: [at] }),
    });
    render(
        <I18nProvider>
            <RouterProvider router={router} />
        </I18nProvider>,
    );
    await screen.findByText(shown);
    return router;
};

const press = () => fireEvent.keyDown(document.body, { key: 's', ctrlKey: true });

describe('UnsavedGuard', () => {
    beforeAll(() => {
        // jsdom has the element but not its modal methods.
        HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
            this.open = true;
        };
        HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
            this.open = false;
        };
    });

    afterEach(() => {
        cleanup();
        saved.mockReset();
    });

    it('should ask before another page while something is not saved, and leave only when told to', async () => {
        await open();
        fireEvent.click(screen.getByRole('button', { name: 'Type' }));

        fireEvent.click(screen.getByRole('link', { name: 'Elsewhere' }));
        fireEvent.click(await screen.findByRole('button', { name: words.stay }));
        await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
        expect(screen.getByText('Edited page')).not.toBeNull();

        fireEvent.click(screen.getByRole('link', { name: 'Elsewhere' }));
        fireEvent.click(await screen.findByRole('button', { name: words.leave }));
        expect(await screen.findByText('Another page')).not.toBeNull();
        expect(screen.queryByRole('alertdialog')).toBeNull();
    });

    it('should let go of a page with nothing to save, and of a link inside the page', async () => {
        const router = await open();
        fireEvent.click(screen.getByRole('button', { name: 'Type' }));
        fireEvent.click(screen.getByRole('link', { name: 'A part of it' }));
        await waitFor(() => expect(router.state.location.hash).toBe('part'));
        expect(screen.queryByRole('alertdialog')).toBeNull();

        press();
        fireEvent.click(screen.getByRole('link', { name: 'Elsewhere' }));
        expect(await screen.findByText('Another page')).not.toBeNull();
    });

    it('should save on Ctrl S rather than open the browser’s own, once however long it is held', async () => {
        await open();
        expect(press()).toBe(false);
        expect(saved).toHaveBeenCalledOnce();
        expect(fireEvent.keyDown(document.body, { key: 's', ctrlKey: true, repeat: true })).toBe(false);
        expect(saved).toHaveBeenCalledOnce();
    });

    it('should go on by itself once a save already on its way ends', async () => {
        await open();
        const left = vi.fn();
        fireEvent.click(screen.getByRole('button', { name: 'Type' }));
        act(() => leavePage(left));
        expect(left).not.toHaveBeenCalled();
        fireEvent.click(screen.getByText('The save ends'));
        expect(left).toHaveBeenCalledOnce();
        await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());

        fireEvent.click(screen.getByRole('button', { name: 'Type' }));
        fireEvent.click(screen.getByRole('link', { name: 'Elsewhere' }));
        expect(await screen.findByRole('alertdialog')).not.toBeNull();
        fireEvent.click(screen.getByText('The save ends'));
        expect(await screen.findByText('Another page')).not.toBeNull();
    });

    it('should still ask for one form once another of the page is saved', async () => {
        await open('/two', 'Two forms');
        const left = vi.fn();
        fireEvent.click(screen.getByText('Type in the first'));
        fireEvent.click(screen.getByText('Type in the second'));
        fireEvent.click(screen.getByText('The save of the second ends'));
        act(() => leavePage(left));
        expect(left).not.toHaveBeenCalled();
        fireEvent.click(screen.getByRole('button', { name: words.stay }));

        fireEvent.click(screen.getByText('Type in the second'));
        act(() => leavePage(left));
        fireEvent.click(screen.getByText('The save of the first ends'));
        expect(left).not.toHaveBeenCalled();
        fireEvent.click(screen.getByRole('button', { name: words.leave }));
        expect(left).toHaveBeenCalledOnce();
    });

    it('should ask once for a page that holds two forms not saved', async () => {
        await open('/two', 'Two forms');
        const left = vi.fn();
        fireEvent.click(screen.getByText('Type in the first'));
        fireEvent.click(screen.getByText('Type in the second'));
        act(() => leavePage(left));
        fireEvent.click(screen.getByRole('button', { name: words.leave }));
        expect(left).toHaveBeenCalledOnce();
        expect(screen.queryByRole('alertdialog')).toBeNull();

        fireEvent.click(screen.getByRole('link', { name: 'Elsewhere' }));
        fireEvent.click(await screen.findByRole('button', { name: words.leave }));
        expect(await screen.findByText('Another page')).not.toBeNull();
    });

    it('should ask before what leaves the page without a link, and leave only when told to', async () => {
        await open();
        const left = vi.fn();
        leavePage(left);
        expect(left).toHaveBeenCalledOnce();

        fireEvent.click(screen.getByRole('button', { name: 'Type' }));
        act(() => leavePage(left));
        expect(screen.getByRole('alertdialog', { name: words.title })).not.toBeNull();
        press();
        expect(saved).not.toHaveBeenCalled();
        expect(left).toHaveBeenCalledOnce();
        fireEvent.click(screen.getByRole('button', { name: words.leave }));
        expect(left).toHaveBeenCalledTimes(2);
    });
});
