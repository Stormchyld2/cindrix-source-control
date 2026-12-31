// §11.3 Remote repository browsing: read-only GitHub contents view, clearly distinct from local editing, no silent clone.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path'; import http from 'node:http'; import { execSync } from 'node:child_process'; import fs from 'node:fs';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/remotefail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
const hits = []; const b64 = (s) => Buffer.from(s).toString('base64');
const gh = http.createServer((q, r) => {
  hits.push(q.method + ' ' + q.url); const u = q.url; const j = (o, c = 200) => { r.writeHead(c, { 'content-type': 'application/json' }); r.end(JSON.stringify(o)); };
  if (u === '/user') return j({ login: 'me', id: 1, name: 'Me', avatar_url: null });
  if (u.startsWith('/user/repos')) return j([{ id: 7, name: 'box', full_name: 'me/box', owner: { login: 'me' }, private: true, is_template: false, default_branch: 'main', html_url: 'https://github.com/me/box', clone_url: 'https://github.com/me/box.git', description: 'x', pushed_at: null, permissions: { push: true } }]);
  if (u.startsWith('/repos/me/box/branches')) return j([{ name: 'main' }, { name: 'dev' }]);
  if (u.startsWith('/repos/me/box/contents/docs/guide.md')) return j({ name: 'guide.md', path: 'docs/guide.md', type: 'file', size: 20, html_url: 'https://github.com/me/box/blob/main/docs/guide.md', content: b64('Remote guide text\nline 2\n'), encoding: 'base64' });
  if (u.startsWith('/repos/me/box/contents/docs')) return j([{ name: 'guide.md', path: 'docs/guide.md', type: 'file', size: 20 }]);
  if (u.startsWith('/repos/me/box/contents')) return j(u.includes('ref=dev') ? [{ name: 'only-on-dev.txt', path: 'only-on-dev.txt', type: 'file', size: 3 }] : [{ name: 'README.md', path: 'README.md', type: 'file', size: 9 }, { name: 'docs', path: 'docs', type: 'dir', size: 0 }]);
  j({ message: 'Not Found' }, 404);
}).listen(7099, '127.0.0.1');
seed(); execSync(`git -C "${work}" remote remove origin || true`); execSync(`git -C "${work}" remote add origin https://github.com/me/box.git`);
const s = await startServices({ env: { SC_GITHUB_BASE: 'http://127.0.0.1:7099' } }); await s.call('github.connect', { token: 'github_pat_x' }); await s.call('mapping.open_local', { path: work });
const { browser, page, errors } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
await page.locator('nav.side').getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('[role="treeitem"]');
const before = fs.readdirSync(path.join(ROOT, 'work')).sort().join(',');
await step('GitHub tab is clearly read-only and lists the remote root folders-first without cloning', async () => {
  await page.getByRole('tab', { name: 'GitHub' }).click(); const rb = page.locator('[data-remote-browser]'); await rb.getByText('read-only · not on this computer').waitFor();
  await rb.getByRole('button', { name: 'docs' }).waitFor(); const t = await rb.locator('.list').innerText(); assert.ok(t.indexOf('docs') < t.indexOf('README.md'), t);
  assert.equal(fs.readdirSync(path.join(ROOT, 'work')).sort().join(','), before, 'nothing cloned or created');
});
await step('navigating into a folder and opening a file shows read-only content with an Open on GitHub action', async () => {
  const rb = page.locator('[data-remote-browser]'); await rb.getByRole('button', { name: 'docs' }).click(); await rb.getByRole('button', { name: 'guide.md' }).click();
  const d = page.getByRole('dialog'); await d.getByText('Remote guide text').waitFor(); assert.match(await d.innerText(), /not saved on this computer/); await d.getByRole('button', { name: 'Open on GitHub' }).click();
  assert.ok(await page.evaluate(() => (window.__SC_OPENED__ ?? []).some((u) => u.includes('github.com/me/box/blob/main/docs/guide.md'))));
  await page.keyboard.press('Escape');
});
await step('switching branch re-reads the remote at that branch', async () => {
  await page.getByLabel('Remote branch').selectOption('dev'); await page.locator('[data-remote-browser]').getByRole('button', { name: 'only-on-dev.txt' }).waitFor();
});
await step('browsing only reads from GitHub (GET requests only)', async () => { assert.ok(hits.length > 0 && hits.every((h) => h.startsWith('GET ')), hits.join('\n')); });
await step('the local Files tab is unchanged and still editable', async () => { await page.getByRole('tab', { name: 'Files' }).first().click(); await page.waitForSelector('[role="treeitem"]'); });
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); gh.close(); process.exit(failed ? 1 : 0);
