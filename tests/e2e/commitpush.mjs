// Commit & Push (directive §8): commit failure => no push; push failure => local commit kept and retry works. Real Git, real bare remote, real hooks.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N); const bare = path.join(ROOT, 'remotes', N + '.git');
const git = (cwd, ...a) => execFileSync('git', a, { cwd, encoding: 'utf8' }).trim();
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/cpfail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); const id = (await s.call('mapping.open_local', { path: work })).mapping.id;
const { browser, page, errors } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
await page.locator('nav.side').getByRole('button', { name: 'Changes', exact: true }).click(); await page.waitForSelector('[aria-label="Commit message"]');
const remoteHead = () => git(bare, 'rev-parse', 'main'); const localHead = () => git(work, 'rev-parse', 'HEAD');
const hook = (dir, name, body) => { const p = path.join(dir, 'hooks', name); fs.writeFileSync(p, `#!/bin/sh\n${body}\n`); fs.chmodSync(p, 0o755); };
const stageAgents = async () => { await s.call('repo.stage', { repo: id, paths: ['AGENTS.md'] }); await page.waitForTimeout(600); };
const cp = () => page.getByRole('button', { name: /Commit & Push/ }).first();

await step('Commit & Push commits the staged file and pushes it to the remote', async () => {
  await stageAgents(); const before = remoteHead();
  await page.fill('[aria-label="Commit message"]', 'Commit and push works'); await cp().click();
  await page.waitForFunction(() => /pushed/i.test(document.body.innerText), null, { timeout: 15000 });
  assert.notEqual(remoteHead(), before); assert.equal(remoteHead(), localHead()); assert.match(git(bare, 'log', '-1', '--format=%s', 'main'), /Commit and push works/);
});
await step('when the commit fails (pre-commit hook), nothing is pushed', async () => {
  fs.appendFileSync(path.join(work, 'AGENTS.md'), 'again\n'); hook(path.join(work, '.git'), 'pre-commit', 'echo "blocked by test hook" >&2; exit 1');
  await page.waitForTimeout(1500); await stageAgents(); const rBefore = remoteHead(), lBefore = localHead();
  await page.fill('[aria-label="Commit message"]', 'Should not commit'); await cp().click(); await page.waitForTimeout(2500);
  assert.equal(localHead(), lBefore); assert.equal(remoteHead(), rBefore);
  fs.rmSync(path.join(work, '.git', 'hooks', 'pre-commit'));
  for (const b of await page.getByRole('button', { name: 'Dismiss' }).all()) await b.click({ timeout: 1500 }).catch(() => {});
});
await step('when the push is rejected, the local commit is kept and Push can retry afterwards', async () => {
  hook(bare, 'pre-receive', 'echo "remote says no" >&2; exit 1'); const rBefore = remoteHead(), lBefore = localHead();
  await page.fill('[aria-label="Commit message"]', 'Commit kept when push fails'); await cp().click();
  await page.waitForFunction(() => /created locally but the push did not complete/i.test(document.body.innerText), null, { timeout: 15000 });
  assert.ok(await page.locator('.toast, [role="alert"]').filter({ hasText: /remote|rejected|denied/i }).count(), 'push failure explained');
  assert.notEqual(localHead(), lBefore, 'local commit exists'); assert.equal(remoteHead(), rBefore, 'remote untouched');
  assert.match(git(work, 'log', '-1', '--format=%s'), /Commit kept when push fails/);
  fs.rmSync(path.join(bare, 'hooks', 'pre-receive')); for (const b of await page.getByRole('button', { name: 'Dismiss' }).all()) await b.click({ timeout: 1500 }).catch(() => {}); await page.locator('header.rh button:has-text("Push")').click();
  await page.waitForFunction(() => /Pushed to the remote/i.test(document.body.innerText), null, { timeout: 15000 }); assert.equal(remoteHead(), localHead());
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
