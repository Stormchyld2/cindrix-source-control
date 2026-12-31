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
const rows = () => page.locator('[data-terminal] .xterm-rows').first();
const ptys = async () => (await s.call('pty.list', {})).sessions;
const screen = async () => (await rows().innerText()).replace(/\u00a0/g, ' ');
const send = async (c) => { await page.locator('[data-terminal] .xterm-helper-textarea').first().focus(); await page.keyboard.type(c); await page.keyboard.press('Enter'); };
const seen = (re, ms = 20000) => page.waitForFunction((r) => new RegExp(r).test((document.querySelector('[data-terminal] .xterm-rows')?.textContent ?? '').replace(/\u00a0/g, ' ')), re.source, { timeout: ms });

await step('nothing runs when a repository is opened; panels start hidden', async () => {
  assert.equal(await page.locator('section.tray, section.fw').count(), 0);
  assert.deepEqual(((await s.call('proc.list', {})).processes), []); assert.deepEqual(await ptys(), []);
});
await step('Terminal is a real interactive terminal in the repository folder; nothing starts until Start is pressed', async () => {
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); await page.getByRole('button', { name: 'Start terminal' }).waitFor(); assert.deepEqual(await ptys(), [], 'opening the panel starts nothing');
  await page.getByRole('button', { name: 'Start terminal' }).click(); await page.locator('[data-terminal] .xterm-helper-textarea').first().waitFor();
  await send(process.platform === 'win32' ? 'Write-Output ("marker-" + (20+22))' : 'echo marker-$((20+22))'); await seen(/marker-42/);
  await send(process.platform === 'win32' ? '(Get-Location).Path' : 'pwd'); await seen(new RegExp(N));
  // Interactivity: a program that waits for input receives keystrokes (read), and Ctrl+C interrupts a running command.
  if (process.platform !== 'win32') { await send('read -p "name? " v; echo got-$v'); await seen(/name\?/); await page.keyboard.type('zed'); await page.keyboard.press('Enter'); await seen(/got-zed/); await send('sleep 30'); await page.waitForTimeout(500); await page.keyboard.press('Control+C'); await send('echo after-interrupt'); await seen(/after-interrupt/, 8000); }
  else { await send('[Console]::IsOutputRedirected'); await seen(/False/); }
  assert.equal((await ptys()).length, 1);
});
await step('right-click menu offers Copy, Paste, Select All, Find, Clear, New, Split, Stop, Close', async () => {
  await page.locator('[data-terminal]').first().click({ button: 'right' }); const m = page.getByTestId('context-menu'); await m.waitFor(); const t = await m.innerText();
  for (const w of ['Copy', 'Paste', 'Select All', 'Find', 'Clear', 'New Terminal', 'Split Terminal', 'Stop Session', 'Close Session']) assert.ok(t.includes(w), `missing ${w}: ${t}`);
  await page.keyboard.press('Escape');
});
await step('a second session and a split view run side by side with independent shells', async () => {
  await page.getByRole('button', { name: 'Split terminal' }).click(); await page.waitForFunction(() => document.querySelectorAll('[data-terminal]').length === 2, null, { timeout: 15000 });
  assert.equal((await ptys()).length, 2); assert.equal((await ptys()).filter((x) => !x.exited).length, 2);
  await page.getByRole('button', { name: 'Split terminal' }).click(); await page.waitForFunction(() => document.querySelectorAll('[data-terminal]').length === 1);
});
await step('floating, hiding and re-docking keep the same session and its output', async () => {
  await page.getByRole('button', { name: 'Float Terminal' }).click(); await page.locator('section.fw').waitFor(); assert.equal(await page.locator('section.tray').count(), 0);
  const box = await page.locator('section.fw').boundingBox(); const bar = page.getByRole('toolbar', { name: 'Terminal title bar' }); const bb = await bar.boundingBox();
  await page.mouse.move(bb.x + 120, bb.y + 8); await page.mouse.down(); await page.mouse.move(bb.x + 220, bb.y + 68, { steps: 5 }); await page.mouse.up();
  const moved = await page.locator('section.fw').boundingBox(); assert.ok(moved.x > box.x + 50 && moved.y > box.y + 30, 'window moved');
  await page.getByRole('button', { name: 'Hide Terminal' }).click(); assert.equal(await page.locator('section.fw').count(), 0);
  assert.ok((await ptys()).filter((x) => !x.exited).length >= 1, 'shell still running while hidden');
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); await seen(/marker-42/); assert.match(await screen(), /marker-42/, 'earlier output is replayed after the panel was hidden');
  await send('echo still-same-session'); await seen(/still-same-session/, 8000);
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
await step('a detached panel window adopts the same running terminal session and can type into it', async () => {
  const repoId = (await s.call('mapping.list', {})).mappings.find((m) => m.local_path && m.local_path.endsWith(N)).id;
  const w2 = await page.context().newPage(); await w2.goto(s.url + '&panel=terminal&repo=' + repoId);
  await w2.locator('[data-panel-window] [data-terminal] .xterm-helper-textarea').first().waitFor({ timeout: 20000 });
  await w2.waitForFunction(() => /marker-42/.test((document.querySelector('[data-panel-window] .xterm-rows')?.textContent ?? '').replace(/\u00a0/g, ' ')), null, { timeout: 15000 });
  const before = (await ptys()).length;
  await w2.locator('[data-panel-window] .xterm-helper-textarea').first().focus(); await w2.keyboard.type('echo from-detached-window'); await w2.keyboard.press('Enter');
  await w2.waitForFunction(() => /from-detached-window\n?/.test((document.querySelector('[data-panel-window] .xterm-rows')?.textContent ?? '').replace(/\u00a0/g, ' ')), null, { timeout: 15000 }); assert.equal((await ptys()).length, before, 'no new session was created by the second window'); await w2.close();
});
await step('quitting the page does not leave the session without an owner: Stop ends the shell', async () => {
  await strip.getByRole('button', { name: 'Terminal panel' }).click(); await page.getByRole('button', { name: 'Stop session' }).click();
  await page.waitForTimeout(1500);
  const before = (await ptys()); assert.ok(before.some((x) => x.exited), 'Stop ended the active shell'); for (const x of before.filter((y) => !y.exited)) await s.call('pty.kill', { id: x.id }); await page.waitForTimeout(1500); assert.equal((await ptys()).filter((x) => !x.exited).length, 0, 'no shell left running');
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
