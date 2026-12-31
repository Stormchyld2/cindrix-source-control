// Bottom tool dock is its own layout row (owner finding §6.1/6.2): no overlap, IDE pages only, sessions survive page changes.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/layoutfail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); await s.call('mapping.open_local', { path: work });
const { browser, page } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
const nav = page.locator('nav.side'); const go = (n) => nav.getByRole('button', { name: n, exact: true }).click();
const strip = () => page.getByRole('toolbar', { name: 'Panels' });
const box = async (sel) => page.locator(sel).first().boundingBox();
const overlaps = (a, b) => a && b && a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
const vh = () => page.evaluate(() => window.innerHeight);

await step('panel buttons are absent on non-IDE pages', async () => {
  for (const n of ['Repositories', 'Changes', 'History', 'Branches', 'Actions', 'Releases', 'Settings']) {
    await go(n); await page.waitForTimeout(250);
    assert.equal(await strip().count(), 0, `${n} must not show the panel strip`);
  }
});
await step('panel buttons are present on Files, Environment and Code Testing', async () => {
  for (const [n, l] of [['Files', 'Terminal panel'], ['Environment', 'Terminal panel'], ['Code Testing', 'Output panel']]) { await go(n); await strip().getByRole('button', { name: l }).waitFor(); }
});
await step('docked tray sits below the page: no overlap with status bar, no clipping at the window bottom', async () => {
  await go('Files'); await page.waitForSelector('[role="treeitem"]');
  await strip().getByRole('button', { name: 'Terminal panel' }).click(); await page.locator('section.tray').waitFor();
  const tray = await box('section.tray'); const sb = await box('.sb[role="status"]'); const st = await box('[aria-label="Panels"]');
  assert.ok(!overlaps(tray, sb), 'tray overlaps the editor status bar');
  assert.ok(sb.y + sb.height <= tray.y + 1, 'status bar must end above the tray');
  assert.ok(st.y + st.height <= (await vh()) + 0.5, 'panel strip clipped by the window bottom');
});
await step('expanding the panel shrinks the workspace and collapsing restores it', async () => {
  const withTray = (await box('.page')).height;
  await strip().getByRole('button', { name: 'Terminal panel' }).click(); await page.waitForTimeout(150);
  const without = (await box('.page')).height; assert.ok(without > withTray + 100, `workspace should grow back (${withTray} -> ${without})`);
  await strip().getByRole('button', { name: 'Terminal panel' }).click(); await page.waitForTimeout(150);
});
await step('collapsed navigation and a small window keep the strip fully visible', async () => {
  await page.getByRole('button', { name: /Collapse navigation|Expand navigation/ }).click();
  await page.setViewportSize({ width: 1280, height: 720 }); await page.waitForTimeout(250);
  const st = await box('[aria-label="Panels"]'); assert.ok(st.y + st.height <= 720.5 && st.x >= 0 && st.x + st.width <= 1280.5);
  await page.getByRole('button', { name: /Expand navigation|Collapse navigation/ }).click();
});
await step('a running task and the terminal session survive switching pages', async () => {
  await go('Files'); await strip().getByRole('button', { name: 'Terminal panel' }).waitFor();
  await s.call('proc.start', { repo: (await s.call('mapping.list', {})).active, command: process.platform === 'win32' ? 'Start-Sleep 20' : 'sleep 20', label: 'persist-check' });
  const before = (await s.call('proc.list', {})).processes.length;
  for (const n of ['Repositories', 'Branches', 'Settings', 'Files']) { await go(n); await page.waitForTimeout(150); }
  const after = (await s.call('proc.list', {})).processes.length; assert.equal(after, before, 'processes survive page changes');
});
console.log(failed ? `${failed} FAILED` : 'ALL PASSED'); await browser.close(); await s.stop?.(); process.exit(failed ? 1 : 0);
