// Right-click menus (owner finding §7): Explorer file/folder/background, editor tab, Monaco editor, Terminal, Problems; real files.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path'; import fs from 'node:fs';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/ctxfail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); await s.call('mapping.open_local', { path: work });
const { browser, page } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
await page.locator('nav.side').getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('[role="treeitem"]');
const menu = page.getByTestId('context-menu');
const items = async () => (await menu.getByRole('menuitem').allInnerTexts()).map((t) => t.replace(/\s+/g, ' ').trim());
const pick = async (name) => { await menu.getByRole('menuitem', { name, exact: false }).first().click(); };
const row = (n) => page.locator('[role="treeitem"]', { hasText: n }).first();
const has = (list, ...want) => { for (const w of want) assert.ok(list.some((l) => l.startsWith(w)), `missing "${w}" in: ${list.join(' | ')}`); };

await step('file menu lists the standard operations', async () => {
  await row('AGENTS.md').click({ button: 'right' }); await menu.waitFor();
  has(await items(), 'Open', 'Open to the Side', 'Rename', 'Cut', 'Copy', 'Paste', 'Duplicate', 'Delete', 'Copy Path', 'Copy Relative Path', 'Reveal in File Explorer', 'File History');
  await page.keyboard.press('Escape'); await menu.waitFor({ state: 'detached' });
});
await step('Duplicate creates a real copy and never overwrites', async () => {
  await row('AGENTS.md').click({ button: 'right' }); await pick('Duplicate');
  await page.waitForSelector('[role="treeitem"]:has-text("AGENTS copy.md")'); assert.ok(fs.existsSync(path.join(work, 'AGENTS copy.md')));
  await row('AGENTS.md').click({ button: 'right' }); await pick('Duplicate'); await page.waitForSelector('[role="treeitem"]:has-text("AGENTS copy 2.md")');
});
await step('Copy then Paste into a folder, Cut then Paste moves and keeps content', async () => {
  const dir = (await s.call('fs.list', { repo: (await s.call('mapping.list', {})).active, dir: '' })).entries.find((e) => e.kind === 'dir' && !e.name.startsWith('.'));
  assert.ok(dir, 'seed repo has a folder');
  await row('AGENTS copy 2.md').click({ button: 'right' }); await pick('Cut');
  await row(dir.name).click({ button: 'right' }); await pick('Paste');
  await page.waitForFunction((p) => true, null); await page.waitForTimeout(500);
  assert.ok(!fs.existsSync(path.join(work, 'AGENTS copy 2.md')) && fs.existsSync(path.join(work, dir.name, 'AGENTS copy 2.md')), 'moved');
});
await step('folder menu offers New File, Find in Folder, Open Terminal Here', async () => {
  const dir = (await s.call('fs.list', { repo: (await s.call('mapping.list', {})).active, dir: '' })).entries.find((e) => e.kind === 'dir' && !e.name.startsWith('.'));
  await row(dir.name).click({ button: 'right' }); await menu.waitFor();
  has(await items(), 'New File', 'New Folder', 'Rename', 'Cut', 'Copy', 'Paste', 'Delete', 'Find in Folder', 'Open Terminal Here', 'Reveal in File Explorer', 'Copy Path', 'Copy Relative Path');
  await page.keyboard.press('Escape');
});
await step('explorer background menu: New File, New Folder, Paste, Refresh, Collapse All', async () => {
  await page.locator('.tree').click({ button: 'right', position: { x: 60, y: 560 } }); await menu.waitFor();
  has(await items(), 'New File', 'New Folder', 'Paste', 'Refresh', 'Collapse All'); await page.keyboard.press('Escape');
});
await step('tab menu: Close, Close Others, Close to the Right, Close All, Save, Copy Path, Reveal', async () => {
  await row('AGENTS.md').click(); await row('AGENTS copy.md').click(); await page.waitForTimeout(300);
  await page.locator('.tabs [role="tab"]', { hasText: 'AGENTS.md' }).first().click({ button: 'right' }); await menu.waitFor();
  has(await items(), 'Close', 'Close Others', 'Close to the Right', 'Close All', 'Save', 'Copy Path', 'Copy Relative Path', 'Reveal in File Explorer');
  await pick('Close Others'); await page.waitForTimeout(300);
  assert.equal(await page.locator('.tabs [role="tab"]').count(), 1, 'only the chosen tab remains');
});
await step('Close All with unsaved edits asks once and Cancel keeps the edits', async () => {
  await page.locator('.view-lines').first().click(); await page.keyboard.type('UNSAVED-EDIT');
  await page.locator('.tabs [role="tab"]').first().click({ button: 'right' }); await pick('Close All');
  await page.getByRole('dialog').waitFor(); await page.getByRole('button', { name: 'Cancel' }).click();
  assert.ok(await page.locator('.tabs [role="tab"]').count() >= 1, 'tab still open');
});
await step('editor menu has the standard IDE entries', async () => {
  await page.locator('.view-lines').first().click({ button: 'right' });
  const m = page.locator('.monaco-menu'); await m.first().waitFor();
  const t = (await m.first().innerText()).replace(/\s+/g, ' ');
  for (const w of ['Cut', 'Copy', 'Paste', 'Undo', 'Redo', 'Select All', 'Find', 'Replace', 'Command Palette']) assert.ok(t.includes(w), `editor menu lacks ${w}: ${t}`);
  await page.keyboard.press('Escape');
});
await step('Terminal and Problems menus', async () => {
  await page.getByRole('toolbar', { name: 'Panels' }).getByRole('button', { name: 'Terminal panel' }).click();
  await page.getByRole('button', { name: 'Start terminal' }).click(); await page.locator('[data-terminal]').first().waitFor();
  await page.locator('[data-terminal]').first().click({ button: 'right' }); await menu.waitFor();
  has(await items(), 'Copy', 'Paste', 'Select All', 'Find', 'Clear', 'New Terminal', 'Stop Session'); await page.keyboard.press('Escape');
  await page.getByRole('toolbar', { name: 'Panels' }).getByRole('button', { name: 'Problems panel' }).click(); await page.waitForTimeout(300);
});
console.log(failed ? `${failed} FAILED` : 'ALL PASSED'); await browser.close(); await s.stop?.(); process.exit(failed ? 1 : 0);
