// BUG-02 native verification on the packaged-style Windows app with the REAL Windows Credential Manager:
// a stored token + a deleted data folder must not read as "Not connected". The CI runner's GitHub API really
// rejects the dummy token (HTTP 401), so this proves the honest "rejected" path, Refresh feedback, secret hygiene,
// ordinary restart and that an explicit Disconnect stays effective. The valid-token path needs the owner's token.
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
const { chromium } = createRequire(import.meta.url)('playwright');
const [src, credTool] = [process.argv[2], path.resolve(process.argv[3])]; const work = path.resolve(process.argv[4] ?? 'artifacts/bug02');
assert.equal(process.env.SC_ALLOW_CREDMAN_WRITE, '1', 'refusing to run without SC_ALLOW_CREDMAN_WRITE=1 (CI only)');
fs.rmSync(work, { recursive: true, force: true }); fs.mkdirSync(work, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const cred = (...a) => execFileSync(credTool, a, { encoding: 'utf8', env: process.env }).trim();
const SECRET = 'github_pat_CITEST_SECRETVALUE_0123456789';
assert.equal(cred('exists', 'github-token'), 'absent', 'a github-token credential already exists on this machine: refusing to touch it');
const app = path.join(work, 'app'); fs.mkdirSync(app); const exe = path.join(app, 'CindrixSourceControl.exe');
fs.copyFileSync(src, exe); fs.writeFileSync(path.join(app, 'cindrix-portable.flag'), '', '');
const data = path.join(app, 'CindrixData');
const kill = (c) => { try { execFileSync('taskkill', ['/PID', String(c.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {} };
async function launch() {
  const child = spawn(exe, [], { stdio: 'ignore' }); let browser, page;
  for (let i = 0; i < 60 && !page; i++) { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9222'); page = browser.contexts()[0]?.pages()[0]; if (page) await page.waitForSelector('.shell', { timeout: 20000 }); else await browser.close(); } catch { page = undefined; await sleep(1000); } }
  assert.ok(page, 'could not attach'); return { child, browser, page };
}
const headerText = (page) => page.locator('body').innerText();
const waitState = async (page, re, ms = 25000) => { const t0 = Date.now(); let t = ''; while (Date.now() - t0 < ms) { t = await headerText(page); if (re.test(t)) return t; await sleep(500); } throw new Error('header never matched ' + re + '; saw: ' + t.split('\n').filter((l) => /GitHub:/.test(l)).join(' | ')); };
const call = (page, op, args = {}) => page.evaluate(async ([o, a]) => window.__TAURI_INTERNALS__.invoke('sc_call', { op: o, args: a, opId: null }), [op, args]);
const results = []; const step = async (n, f) => { try { await f(); results.push(1); console.log('PASS', n); } catch (e) { results.push(0); console.log('FAIL', n, '-', e.message); } };
const noSecret = async (page) => { assert.ok(!(await headerText(page)).includes('SECRETVALUE'), 'secret visible in UI'); for (const f of fs.existsSync(data) ? fs.readdirSync(data) : []) { const p = path.join(data, f); if (fs.statSync(p).isFile()) assert.ok(!fs.readFileSync(p, 'utf8').includes('SECRETVALUE'), 'secret written to ' + f); } };

try {
  cred('set', 'github-token', SECRET);
  assert.equal(cred('exists', 'github-token'), 'present');
  // 1. stored credential, no data folder at all (the owner's situation)
  let { child, browser, page } = await launch();
  await step('settings lost + stored token: not reported as "Not connected"', async () => {
    const t = await waitState(page, /GitHub:\s*(Sign-in expired|Connected)/i);
    assert.ok(!/GitHub:\s*Not connected/i.test(t), 'header says Not connected');
    const v = await call(page, 'github.status'); console.log('   status:', v.state, 'credential_present=', v.credential_present, 'account=', JSON.stringify(v.account));
    assert.equal(v.credential_present, true); assert.ok(['expired', 'connected'].includes(v.state));
    await noSecret(page);
  });
  await step('Settings shows an actionable message and Refresh gives visible feedback', async () => {
    await page.click('nav.side [aria-label="Settings"]'); await page.waitForSelector('text=GitHub Connection');
    const card = page.locator('section.card:has-text("GitHub Connection")');
    assert.ok(/rejected|expired|revoked/i.test(await card.innerText()), 'no actionable message in the GitHub card');
    await card.locator('button:has-text("Refresh")').click();
    await page.waitForSelector('.toast', { timeout: 15000 });
    console.log('   refresh toast:', (await page.locator('.toast').first().innerText()).replace(/\n/g, ' | '));
    assert.ok(/GitHub/i.test(await page.locator('.toast').first().innerText()));
    await noSecret(page);
  });
  await step('Repositories Refresh explains why the list is not live', async () => {
    await page.click('nav.side [aria-label="Repositories"]'); await sleep(800);
    await page.locator('button[aria-label="Refresh"]').click(); await sleep(4000);
    const toasts = (await page.locator('.toast').allInnerTexts()).join(' || '); console.log('   toasts:', toasts.replace(/\n/g, ' | '));
    assert.ok(/Could not refresh from GitHub|rejected/i.test(toasts), 'refresh stayed silent');
  });
  await browser.close(); kill(child); await sleep(3000);
  // 2. ordinary restart keeps behaving the same
  ({ child, browser, page } = await launch());
  await step('ordinary restart: same honest state, credential retained', async () => {
    await waitState(page, /GitHub:\s*(Sign-in expired|Connected)/i); assert.equal(cred('exists', 'github-token'), 'present');
  });
  // 3. explicit Disconnect stays effective even after the data folder is deleted
  await step('explicit Disconnect removes the credential and persists', async () => {
    await page.click('nav.side [aria-label="Settings"]'); await page.waitForSelector('text=GitHub Connection');
    const b = page.locator('section.card:has-text("GitHub Connection") button:has-text("Disconnect")'); assert.ok(await b.isEnabled(), 'Disconnect is disabled');
    await b.click(); await page.getByRole('button', { name: 'Disconnect', exact: true }).last().click(); await sleep(2500);
    assert.equal(cred('exists', 'github-token'), 'absent', 'credential still present after Disconnect');
  });
  await browser.close(); kill(child); await sleep(3000);
  fs.rmSync(data, { recursive: true, force: true });
  ({ child, browser, page } = await launch());
  await step('after Disconnect + deleted data folder: stays "Not connected" (nothing resurrected)', async () => {
    await waitState(page, /GitHub:\s*Not connected/i); assert.equal(cred('exists', 'github-token'), 'absent');
  });
  await browser.close(); kill(child);
} finally {
  try { if (cred('exists', 'github-token') === 'present') cred('delete', 'github-token'); } catch {}
}
console.log(`${results.filter(Boolean).length}/${results.length} BUG-02 native steps passed`);
process.exit(results.every(Boolean) ? 0 : 1);
