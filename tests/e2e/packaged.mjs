// Drives a release-built Windows exe (portable mode) through WebView2's remote-debugging port. The binary is built from the
// same commit and the same release profile as the shipped exe; only the window's additionalBrowserArgs differ (debug port),
// because WebView2 ignores the environment-variable route when Tauri sets its own browser arguments.
// Verifies: data folder created and writable at first launch, settings persist across real restarts,
// existing user data is preserved, and an unusable data location stops startup instead of redirecting.
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
const { chromium } = createRequire(import.meta.url)('playwright');

const src = process.argv[2]; // built exe
const work = path.resolve(process.argv[3] ?? 'artifacts/packaged-check');
fs.rmSync(work, { recursive: true, force: true }); fs.mkdirSync(work, { recursive: true });
const exe = path.join(work, 'CindrixSourceControl.exe'); fs.copyFileSync(src, exe);
fs.writeFileSync(path.join(work, 'cindrix-portable.flag'), '');
const data = path.join(work, 'CindrixData');
const PORT = 9222; const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const env = { ...process.env };
let lastPid = 0;
const launch = () => { const c = spawn(exe, [], { env, stdio: 'ignore', detached: false }); lastPid = c.pid; return c; };
const kill = (p) => { try { execFileSync('taskkill', ['/PID', String(p.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {} };
let attachedOnce = false;
async function attach() {
  let last = '';
  for (let i = 0; i < 45; i++) {
    if (i === 20) { try { console.log('   listening sockets:', execFileSync('cmd', ['/c', 'netstat -ano | findstr LISTENING | findstr 127.0.0.1'], { encoding: 'utf8' }).split('\n').slice(0, 25).join(' | ')); console.log('   processes:', execFileSync('cmd', ['/c', 'tasklist | findstr /i "cindrix msedgewebview2"'], { encoding: 'utf8' }).split('\n').slice(0, 8).join(' | ')); } catch (e) { console.log('   diag failed', e.message.split('\n')[0]); } }
    if (i % 10 === 5) { try { const r = await fetch(`http://127.0.0.1:${PORT}/json/list`); console.log('   cdp targets:', (await r.text()).slice(0, 400)); } catch (e) { console.log('   cdp http not reachable:', String(e.cause?.code ?? e.message)); } }
    try { const b = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); const pg = b.contexts()[0]?.pages()[0]; if (pg) { console.log('   attached to', pg.url()); await pg.waitForSelector('.shell', { timeout: 20000 }); attachedOnce = true; return { b, pg }; } await b.close(); } catch (e) { last = String(e.message).split('\n')[0]; }
    await sleep(1000);
  }
  throw new Error('could not attach to the packaged app UI: ' + last);
}
const results = []; const step = async (n, f) => { try { await f(); results.push(1); console.log('PASS', n); } catch (e) { results.push(0); console.log('FAIL', n, '-', e.message); } };
const value = 'trunk-persist-test';

let p1 = launch();
await step('first launch: data folder created and writable', async () => {
  const { b, pg } = await attach();
  assert.ok(fs.statSync(data).isDirectory(), 'CindrixData missing');
  const dim = await pg.evaluate(() => ({ iw: window.innerWidth, ih: window.innerHeight, aw: screen.availWidth, ah: screen.availHeight, collapsed: !!document.querySelector('nav.side.collapsed') }));
  console.log('   window', JSON.stringify(dim)); assert.ok(dim.iw >= dim.aw - 24 && dim.ih >= dim.ah - 80, `window should open maximized: ${JSON.stringify(dim)}`); assert.ok(dim.collapsed, 'navigation starts collapsed');
  const probe = path.join(data, 'probe.tmp'); fs.writeFileSync(probe, 'x'); fs.unlinkSync(probe);
  await pg.click('nav.side [aria-label="Settings"]'); await pg.waitForSelector('#db');
  await pg.fill('#db', value); await pg.press('#db', 'Tab'); await sleep(1500);
  const s = fs.readFileSync(path.join(data, 'settings.json'), 'utf8'); assert.ok(s.includes(value), 'settings.json lacks the saved value');
  await b.close();
});
kill(p1); await sleep(3000);
fs.writeFileSync(path.join(data, 'user-keep.txt'), 'precious');

let p2 = launch();
await step('restart: setting persisted in UI and existing data untouched', async () => {
  const { b, pg } = await attach();
  const dim2 = await pg.evaluate(() => ({ iw: window.innerWidth, aw: screen.availWidth })); console.log('   window on second launch', JSON.stringify(dim2)); assert.ok(dim2.iw >= dim2.aw - 24, 'second launch is maximized too');
  await pg.click('nav.side [aria-label="Settings"]'); await pg.waitForSelector('#db');
  assert.equal(await pg.inputValue('#db'), value);
  assert.equal(fs.readFileSync(path.join(data, 'user-keep.txt'), 'utf8'), 'precious');
  assert.ok(fs.readFileSync(path.join(data, 'settings.json'), 'utf8').includes(value));
  await b.close();
});
await step('packaged app: real ConPTY terminal works in WebView2 and a native detached panel window shares the same session', async () => {
  const { b, pg } = await attach();
  const repoDir = path.join(path.dirname(data), 'pk-terminal-repo'); fs.mkdirSync(repoDir, { recursive: true });
  const call = (op, args) => pg.evaluate(async ([op, args]) => window.__TAURI_INTERNALS__.invoke('sc_call', { op, args, opId: null }), [op, args]);
  const m = await call('mapping.init', { path: repoDir }); const id = m.mapping.id;
  await pg.reload(); await pg.waitForSelector('.shell'); await sleep(2500);
  await pg.click('nav.side [aria-label="Repositories"]'); await sleep(600); await pg.dblclick('.repo'); await sleep(1200);
  await pg.locator('nav.side').getByRole('button', { name: 'Files', exact: true }).click(); await pg.waitForSelector('[role="treeitem"], .xplr', { timeout: 20000 }).catch(() => {});
  await pg.getByRole('toolbar', { name: 'Panels' }).getByRole('button', { name: 'Terminal panel' }).click();
  await pg.getByRole('button', { name: 'Start terminal' }).click(); await pg.locator('[data-terminal] .xterm-helper-textarea').first().waitFor({ timeout: 30000 });
  const seen = (page, re, ms = 30000) => page.waitForFunction((r) => new RegExp(r).test((document.querySelector('[data-terminal] .xterm-rows')?.textContent ?? '').replace(/\u00a0/g, ' ')), re, { timeout: ms });
  await pg.locator('[data-terminal] .xterm-helper-textarea').first().focus(); await pg.keyboard.type('Write-Output ("conpty-" + (20+22))'); await pg.keyboard.press('Enter'); await seen(pg, 'conpty-42');
  console.log('   ConPTY terminal answered in the packaged app');
  // native second window: the pop-out opens a real Tauri window (separate WebView2 target) on the same session
  await pg.getByRole('button', { name: /Open Terminal in its own window/ }).click();
  // The panel window is a separate WebView2 target; recognise it by what the host injected into it.
  const findSecond = async (browser) => { for (const pgx of browser.contexts().flatMap((c) => c.pages())) { try { if ((await pgx.evaluate(() => window.__SC_PANEL__?.panel)) === 'terminal') return pgx; } catch {} } return null; };
  let second = null; let bx = b;
  for (let i = 0; i < 30 && !second; i++) { await sleep(1000); second = await findSecond(bx); if (!second && i % 3 === 2) { try { const nb = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); if (bx !== b) await bx.close().catch(() => {}); bx = nb; } catch {} } }
  if (!second) {
    try { console.log('   toasts after click:', JSON.stringify(await pg.evaluate(() => [...document.querySelectorAll('[role="alert"], [role="status"], .toast')].map((e) => e.innerText).join(' | ').slice(0, 500)))); } catch {}
    try { console.log('   direct sc_open_panel:', JSON.stringify(await pg.evaluate(async (r) => { try { return { ok: await window.__TAURI_INTERNALS__.invoke('sc_open_panel', { panel: 'terminal', repo: r }) }; } catch (e) { return { err: String(e?.message ?? e) }; } }, id))); await sleep(4000); second = await findSecond(await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`)); console.log('   second window after direct call:', !!second); } catch (e) { console.log('   direct call failed:', e.message); }
  }
  if (!second) { try { console.log('   cdp targets:', (await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).text()).slice(0, 600)); } catch {} }
  assert.ok(second, 'a second native window with the terminal panel opened');
  await second.waitForSelector('[data-panel-window] [data-terminal] .xterm-helper-textarea', { timeout: 30000 }); await seen(second, 'conpty-42');
  await second.locator('[data-panel-window] .xterm-helper-textarea').first().focus(); await second.keyboard.type('Write-Output ("second-window-" + (30+12))'); await second.keyboard.press('Enter'); await seen(second, 'second-window-42');
  const live = await call('pty.list', {}); assert.equal(live.sessions.filter((x) => !x.exited).length, 1, 'one shared session, not a second shell');
  await call('pty.kill', { id: live.sessions[0].id }); void id;
  try { await bx.close(); } catch {} try { await b.close(); } catch {}
});
kill(p2); await sleep(3000);

await step('unusable data location stops startup and is not redirected', async () => {
  fs.rmSync(data, { recursive: true, force: true }); fs.writeFileSync(data, 'i am a file, not a folder');
  const appdata = path.join(process.env.APPDATA ?? '', 'CindrixSourceControl'); const hadAppdata = fs.existsSync(appdata);
  const p3 = launch(); await sleep(10000);
  let up = false; try { const b = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); up = !!b.contexts()[0]?.pages()[0]; await b.close(); } catch {}
  kill(p3); await sleep(1000);
  assert.ok(attachedOnce, 'positive control failed: the UI was never reachable, so this check proves nothing');
  assert.equal(up, false, 'app UI must not start when its data folder is unusable');
  assert.equal(fs.readFileSync(data, 'utf8'), 'i am a file, not a folder', 'existing path must be left alone');
  assert.equal(fs.existsSync(appdata), hadAppdata, 'data must not be silently redirected to %APPDATA%');
});
console.log(`${results.filter(Boolean).length}/${results.length} packaged-app steps passed`);
process.exit(results.every(Boolean) ? 0 : 1);
