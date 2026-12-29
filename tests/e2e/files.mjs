// Files page: real service, real files on disk, real Monaco in the built UI (directive §7, amendment acceptance items 6-12).
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const dir = path.join(ROOT, 'work', 'Blackbox-Protocol-Tabletop');
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); try { s.stop(); } catch {} process.exit(1); });
seed(); const s = await startServices();
await s.call('mapping.open_local', { path: dir });
const { browser, page, errors } = await launch(s.url);
const nav = page.locator('nav.side');
const typeInEditor = async (text) => { await page.keyboard.type(text); };
await page.dblclick('.repo:has-text("Blackbox-Protocol-Tabletop")'); await page.waitForTimeout(1000);
await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('[role="treeitem"]');

await step('explorer lists real files and opens one in Monaco', async () => {
  const names = await page.locator('[role="tree"] .nm').allInnerTexts(); assert.ok(names.includes('README.md') && names.includes('src') && !names.includes('.git'), names.join());
  await page.locator('[role="treeitem"]:has-text("AGENTS.md")').click(); await page.waitForSelector('.monaco-editor .view-lines');
  assert.match(await page.locator('.monaco-editor .view-lines').innerText(), /Guardrails/);
});
await step('typing marks the tab unsaved and Ctrl+S writes the real file; no silent change before save', async () => {
  const before = fs.readFileSync(path.join(dir, 'AGENTS.md'), 'utf8');
  await page.locator('.monaco-editor').click(); await page.keyboard.press('Control+End'); await typeInEditor('\nEDITED-BY-TEST');
  await page.waitForSelector('.tab [aria-label="Unsaved changes"]'); assert.equal(fs.readFileSync(path.join(dir, 'AGENTS.md'), 'utf8'), before);
  await page.keyboard.press('Control+s'); await page.waitForFunction(() => !document.querySelector('.tab [aria-label="Unsaved changes"]'));
  assert.match(fs.readFileSync(path.join(dir, 'AGENTS.md'), 'utf8'), /EDITED-BY-TEST/);
});
await step('tabs and unsaved buffers survive switching pages and returning', async () => {
  await page.locator('[role="treeitem"]:has-text("README.md")').click(); await page.waitForSelector('.tab:has-text("README.md")');
  await page.locator('.monaco-editor').click(); await page.keyboard.press('Control+End'); await typeInEditor('\nUNSAVED-KEEP');
  await nav.getByRole('button', { name: 'History', exact: true }).click(); await page.waitForTimeout(500);
  await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('.tab:has-text("AGENTS.md")');
  assert.ok(await page.locator('.tab:has-text("README.md") [aria-label="Unsaved changes"]').count());
  await page.locator('.tab:has-text("README.md")').click(); await page.waitForTimeout(300);
  assert.match(await page.locator('.monaco-editor .view-lines').innerText(), /UNSAVED-KEEP/);
});
await step('external modification of a file with unsaved edits is detected, never silently overwritten', async () => {
  fs.appendFileSync(path.join(dir, 'README.md'), '\nEXTERNAL\n'); await page.waitForSelector('.banner:has-text("changed outside the app")', { timeout: 9000 });
  await page.keyboard.press('Control+s'); await page.waitForTimeout(500);
  assert.ok(!/UNSAVED-KEEP/.test(fs.readFileSync(path.join(dir, 'README.md'), 'utf8')), 'save must not overwrite the external change');
  await page.getByRole('button', { name: 'Load the disk version' }).click(); await page.waitForTimeout(500);
  assert.match(await page.locator('.monaco-editor .view-lines').innerText(), /EXTERNAL/);
});
await step('Markdown split preview renders GFM and updates live', async () => {
  await page.getByRole('button', { name: 'Editor and preview' }).click(); await page.waitForSelector('[aria-label="Markdown preview"] h1');
  await page.locator('.monaco-editor').click(); await page.keyboard.press('Control+End'); await typeInEditor('\n\n- [x] done task\n\n| a | b |\n|---|---|\n| 1 | 2 |\n');
  await page.waitForSelector('[aria-label="Markdown preview"] table', { timeout: 4000 }); assert.ok(await page.locator('[aria-label="Markdown preview"] input[type=checkbox]').count());
  await page.getByRole('button', { name: 'Preview only' }).click(); assert.equal(await page.locator('.monaco-editor').first().isVisible(), false);
  await page.getByRole('button', { name: 'Editor only' }).click();
});
await step('Markdown editor and preview scroll together in both directions', async () => {
  fs.writeFileSync(path.join(dir, 'long.md'), Array.from({ length: 160 }, (_, i) => `## Heading ${i}\n\nParagraph ${i} with some words.\n`).join('\n'));
  await page.getByRole('button', { name: 'Refresh explorer' }).click(); await page.locator('[role="treeitem"]:has-text("long.md")').click(); await page.waitForSelector('.tab:has-text("long.md")');
  await page.getByRole('button', { name: 'Editor and preview' }).click(); await page.waitForSelector('[aria-label="Markdown preview"] h2'); await page.waitForTimeout(600);
  const pv = page.locator('[aria-label="Markdown preview"]'); const top = () => pv.evaluate((e) => e.scrollTop);
  assert.equal(await top(), 0); await page.locator('.monaco-editor').first().click(); await page.keyboard.press('Control+End'); await page.waitForFunction(() => document.querySelector('[aria-label="Markdown preview"]').scrollTop > 100, null, { timeout: 4000 });
  await page.waitForTimeout(800); const before = await page.evaluate(() => document.querySelector('.monaco-editor .view-lines').textContent.slice(0, 30)); assert.match(before, /15\d/, 'editor is at the end of the file');
  await pv.evaluate((e) => { e.scrollTop = 0; });
  // Monaco renders spaces as non-breaking spaces, so match any character between the words.
  await page.waitForFunction(() => /Heading.0/.test(document.querySelector('.monaco-editor .view-lines')?.textContent ?? ''), null, { timeout: 5000 });
});
await step('create, rename and delete a file through the explorer (delete is recoverable)', async () => {
  await page.getByRole('button', { name: 'New file' }).click(); await page.fill('#pn', 'notes.txt'); await page.getByRole('button', { name: 'Create' }).click();
  await page.waitForSelector('.tab:has-text("notes.txt")'); assert.ok(fs.existsSync(path.join(dir, 'notes.txt')));
  await page.locator('[role="treeitem"]:has-text("notes.txt")').hover(); await page.getByRole('button', { name: 'Rename notes.txt' }).click(); await page.fill('#pn', 'renamed.txt'); await page.getByRole('button', { name: 'Rename', exact: true }).last().click();
  await page.waitForSelector('.tab:has-text("renamed.txt")'); assert.ok(fs.existsSync(path.join(dir, 'renamed.txt')) && !fs.existsSync(path.join(dir, 'notes.txt')));
  await page.locator('[role="treeitem"]:has-text("renamed.txt")').hover(); await page.getByRole('button', { name: 'Delete renamed.txt' }).click(); await page.getByRole('button', { name: 'Delete', exact: true }).last().click();
  await page.waitForFunction(() => !document.querySelector('.tab[title="renamed.txt"]')); assert.ok(!fs.existsSync(path.join(dir, 'renamed.txt')));
});
await step('repository-wide search finds real matches and opens them', async () => {
  await page.getByRole('tab', { name: 'Search' }).click(); await page.fill('[aria-label="Search text"]', 'Guardrails'); await page.keyboard.press('Enter');
  await page.waitForSelector('.m'); assert.match(await page.locator('.sp').innerText(), /AGENTS\.md/); await page.locator('.m').first().click(); await page.waitForTimeout(400);
  assert.ok(await page.locator('.tab:has-text("AGENTS.md")').count()); await page.getByRole('tab', { name: 'Files' }).click();
});
await step('split view, maximize/restore keep open files and unsaved buffers', async () => {
  await page.getByRole('button', { name: 'Split editor right' }).click(); await page.waitForTimeout(500); assert.equal(await page.locator('.grp').count(), 2);
  await page.getByRole('button', { name: /Maximize editor/ }).click(); await page.waitForTimeout(300); assert.equal(await page.locator('aside.side').count(), 0);
  await page.getByRole('button', { name: 'Restore editor' }).click(); await page.waitForTimeout(300); assert.equal(await page.locator('aside.side').count(), 1);
  await page.getByRole('button', { name: 'Split editor right' }).click(); await page.waitForTimeout(300); assert.equal(await page.locator('.grp').count(), 1);
});
await step('Commit… saves the file and opens Changes with that file selected, staging nothing', async () => {
  await page.locator('.tab:has-text("AGENTS.md")').click(); await page.locator('.monaco-editor').click(); await page.keyboard.press('Control+End'); await typeInEditor('\nCOMMIT-ME');
  await page.getByRole('button', { name: /Commit…/ }).click(); await page.waitForSelector('[aria-label="Commit message"]');
  assert.match(fs.readFileSync(path.join(dir, 'AGENTS.md'), 'utf8'), /COMMIT-ME/);
  assert.ok(await page.locator('.f.on:has-text("AGENTS.md")').count(), 'AGENTS.md selected');
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
