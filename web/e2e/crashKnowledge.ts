// The crash knowledge, on the crash the drop log already shows: the owner turns it on, explains
// the crash from its signature, reads the explanation from the log, exports the base, and imports
// a file that differs from it, taking the file's side of the conflict.
import { readFile } from 'node:fs/promises';

import { expect, test, type Page } from '@playwright/test';

import type { KnowledgeFile } from '../src/api/generated/KnowledgeFile';
import { en } from '../src/i18n/english';
import { fromRail, passwordIfAsked } from './panel';

const words = en.crashKnowledge;
/** What the crash test before made the fake's player crash with, as the normaliser signs it. */
const SIGNATURE = 'hash:GTA5_b3095.exe+1A2B3C';
const TITLE = 'Out of video memory on build 3095';
const THEIRS = 'Texture budget exceeded on build 3095';

export const crashKnowledgeFlows = (page: () => Page) => {
    let exported: KnowledgeFile | undefined;

    test('the owner turns the crash knowledge on and explains a crash from its signature', async () => {
        const at = page();
        await at.goto('/settings/features');
        const knowledge = (checked?: boolean) =>
            at.getByRole('switch', {
                name: en.settings.items.switchCrashKnowledge.label,
                exact: true,
                checked,
            });
        if (!(await knowledge().isChecked())) {
            await knowledge().click();
        }
        await passwordIfAsked(at, knowledge(true));

        // By its address: the page moves under Statistics, and its old address follows it.
        await at.goto('/drops');
        const signatures = at.getByRole('region', { name: en.drops.signatures.title, exact: true });
        const row = signatures.getByRole('row').filter({ hasText: SIGNATURE });
        await row.getByRole('button', { name: words.explain }).click();
        const editor = at.getByRole('dialog', { name: words.editor.create });
        await expect(editor.getByLabel(words.editor.signature, { exact: true })).toHaveValue(SIGNATURE);
        await editor.getByLabel(words.editor.title, { exact: true }).fill(TITLE);
        await editor.getByLabel(words.editor.cause, { exact: true }).fill('The texture budget runs out.');
        await editor.getByRole('button', { name: words.editor.submitNew, exact: true }).click();
        await passwordIfAsked(at, row.getByRole('button', { name: words.read(TITLE) }));
    });

    test('the drop log shows the explanation beside the crash, and opens it', async () => {
        const at = page();
        const log = at.getByRole('region', { name: en.drops.log.title, exact: true });
        const explained = log.getByRole('button', { name: words.read(TITLE) }).first();
        await expect(explained).toBeVisible({ timeout: 45_000 });
        await explained.click();
        const reading = at.getByRole('dialog', { name: TITLE });
        await expect(reading).toContainText('The texture budget runs out.');
        await at.keyboard.press('Escape');
        await expect(reading).toBeHidden();
    });

    test('the base exports as a file holding the explanation', async () => {
        const at = page();
        await at.getByRole('link', { name: words.open, exact: true }).click();
        await expect(at.getByRole('button', { name: words.export, exact: true })).toBeVisible();
        const download = at.waitForEvent('download');
        await at.getByRole('button', { name: words.export, exact: true }).click();
        const file = await download;
        exported = JSON.parse(await readFile(await file.path(), 'utf8')) as KnowledgeFile;
        expect(exported.format).toBe('observer.crash-knowledge');
        expect(exported.entries.map((entry) => entry.note.title)).toEqual([TITLE]);
    });

    test("a file that differs shows both sides, and the file's side replaces ours once taken", async () => {
        const at = page();
        const ours = exported;
        expect(ours).toBeDefined();
        if (ours === undefined) {
            return;
        }
        const changed: KnowledgeFile = {
            ...ours,
            entries: ours.entries.map((entry) => ({ ...entry, note: { ...entry.note, title: THEIRS } })),
        };
        await at.getByRole('button', { name: words.import, exact: true }).click();
        const dialog = at.getByRole('dialog', { name: words.importing.title });
        await dialog.getByLabel(words.importing.file, { exact: true }).setInputFiles({
            name: 'theirs.json',
            mimeType: 'application/json',
            buffer: Buffer.from(JSON.stringify(changed)),
        });
        await expect(dialog.getByText(words.importing.conflicts(1))).toBeVisible();
        await expect(dialog).toContainText(TITLE);
        await expect(dialog).toContainText(THEIRS);
        await dialog.getByLabel(words.importing.take, { exact: true }).check();
        await dialog.getByRole('button', { name: words.importing.submit, exact: true }).click();
        await passwordIfAsked(at, dialog.getByText(words.importing.done(0, 1)));
        await dialog.getByRole('button', { name: en.common.close, exact: true }).last().click();

        await expect(at.getByRole('main')).toContainText(THEIRS);
        await expect(at.getByRole('main')).not.toContainText(TITLE);
        await fromRail(at, en.nav.overview);
    });
};
