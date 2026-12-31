// Terminal / Output / Problems panels (amendment §6-§8, items 8-10): real shell processes through the real service.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/toolsfail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); await s.call('mapping.open_local', { path: work });
const { browser, page, errors } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
await page.locator('nav.side').getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('[role="treeitem"]');
const strip = page.getByRole('toolbar', { name: 'Panels' });
const term = () => page.getByRole('log', { name: 'Terminal output' });
const send = async (c) => { await page.getByLabel('Terminal command').fill(c); await page.keyboard.press('Enter'); };

await step('nothing runs when a repository is opened; panels start hidden', async () => {
  assert.equal(await page.locator('section.tray, section.fw').count(), 0);
  assert.deepEqual(((await s.call('proc.list', {})).processes), []);
});
await step('Terminal runs real commands in the repository folder and shows output', async () => {
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); await page.getByLabel('Terminal command').waitFor();
  // The typed command is echoed locally, so assert on a computed value that only real shell output can contain.
  await send(process.platform === 'win32' ? 'Write-Output ("marker-" + (20+22))' : 'echo marker-$((20+22))'); await page.waitForFunction(() => /marker-42/.test(document.querySelector('[aria-label="Terminal output"]')?.textContent ?? ''), null, { timeout: 15000 });
  await send(process.platform === 'win32' ? '(Get-Location).Path' : 'pwd'); await page.waitForFunction((n) => (document.querySelector('[aria-label="Terminal output"]')?.textContent ?? '').split('\n').some((l) => l.includes(n) && !l.startsWith('>')), N, { timeout: 15000 });
});
await step('floating, hiding and re-docking keep the same session and its output', async () => {
  await page.getByRole('button', { name: 'Float Terminal' }).click(); await page.locator('section.fw').waitFor(); assert.equal(await page.locator('section.tray').count(), 0);
  const box = await page.locator('section.fw').boundingBox(); const bar = page.getByRole('toolbar', { name: 'Terminal title bar' }); const bb = await bar.boundingBox();
  await page.mouse.move(bb.x + 120, bb.y + 8); await page.mouse.down(); await page.mouse.move(bb.x + 220, bb.y + 68, { steps: 5 }); await page.mouse.up();
  const moved = await page.locator('section.fw').boundingBox(); assert.ok(moved.x > box.x + 50 && moved.y > box.y + 30, 'window moved');
  await page.getByRole('button', { name: 'Hide Terminal' }).click(); assert.equal(await page.locator('section.fw').count(), 0);
  assert.equal((await s.call('proc.list', {})).processes.filter((p) => p.running).length, 1, 'shell still running while hidden');
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); assert.match(await term().innerText(), /marker-42/);
  await send('echo still-same-session'); await page.waitForFunction(() => /still-same-session/.test(document.querySelector('[aria-label="Terminal output"]')?.textContent ?? ''), null, { timeout: 8000 });
});
await step('panel arrangement persists across a reload and never lands off screen', async () => {
  await page.getByRole('button', { name: 'Float Terminal' }).click(); await page.waitForTimeout(900);
  const cur = await s.call('fs.layout_get', {}); assert.equal(cur.layout.tools.terminal.mode, 'floating');
  // simulate a disconnected monitor: save an off-screen position, reload, expect it clamped into view
  const l = cur.layout; l.tools.terminal.float = { x: 9000, y: 7000, w: 600, h: 300 }; await s.call('fs.layout_set', { layout: l });
  await page.reload(); await page.waitForSelector('.shell'); await page.waitForSelector('section.fw');
  const b = await page.locator('section.fw').boundingBox(); const vp = page.viewportSize(); assert.ok(b.x >= 0 && b.y >= 0 && b.x + 60 <= vp.width && b.y + 40 <= vp.height, JSON.stringify(b));
});
await step('Problems explains that no language server is running when there is nothing to show', async () => {
  await page.getByRole('button', { name: 'Hide Terminal' }).click(); await strip.getByRole('button', { name: 'Problems panel' }).click();
  assert.match(await page.locator('section.tray').innerText(), /language server/);
});
await step('quitting the page does not leave the session without an owner: Stop ends the shell', async () => {
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await page.waitForFunction(async () => true); await page.waitForTimeout(1200);
  assert.equal((await s.call('proc.list', {})).processes.filter((p) => p.running).length, 0);
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
