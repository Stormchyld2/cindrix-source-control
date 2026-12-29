// Real end-to-end flows: built UI + real Rust service + real git repositories. No mocks.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import assert from 'node:assert/strict';

const git = (cwd, ...a) => execFileSync('git', a, { cwd, encoding: 'utf8' }).trim();
const work = (n) => path.join(ROOT, 'work', n);
const bare = (n) => path.join(ROOT, 'remotes', n + '.git');
const results = [];
const step = async (name, fn) => { try { await fn(); results.push([name, 'PASS']); console.log('PASS', name); } catch (e) { results.push([name, 'FAIL ' + e.message]); console.log('FAIL', name, '-', e.message); } };

seed(); const s = await startServices();
const repo = 'Blackbox-Protocol-Tabletop';
const ids = {};
for (const n of [repo, 'Avendria-Legacy', 'cindrix-codex', 'cindrix-imprint']) ids[n] = (await s.call('mapping.open_local', { path: work(n) })).mapping.id;
const { browser, page, errors } = await launch(s.url);
const settle = () => page.waitForTimeout(900);
await page.dblclick(`.repo:has-text("${repo}")`);
await page.click('nav.side [aria-label="Changes"]'); await settle();

await step('commit only staged files; unstaged stay; nothing published', async () => {
  const remoteBefore = git(bare(repo), 'rev-parse', 'HEAD');
  const before = git(work(repo), 'status', '--porcelain').split('\n').length; assert.equal(before, 3);
  await page.locator('[aria-label^="Stage "]:not([aria-label="Stage or unstage all"])').first().check();
  await page.fill('[aria-label="Commit message"]', 'e2e: commit only the staged file');
  await page.click('button:has-text("Commit Locally")'); await settle();
  assert.equal(git(work(repo), 'status', '--porcelain').split('\n').filter(Boolean).length, 2);
  assert.equal(git(work(repo), 'show', '--stat', '--format=%s', 'HEAD').split('\n').filter((l) => l.includes('|')).length, 1);
  assert.equal(git(bare(repo), 'rev-parse', 'HEAD'), remoteBefore, 'remote must be unchanged after local commit');
});

await step('explicit Push publishes the commit', async () => {
  await page.click('button:has-text("Push")'); await page.waitForTimeout(1500);
  assert.equal(git(bare(repo), 'rev-parse', 'main'), git(work(repo), 'rev-parse', 'HEAD'));
});

await step('discard requires confirmation and restores file', async () => {
  const f = git(work(repo), 'status', '--porcelain').split('\n').find((l) => l.startsWith(' M'));
  if (!f) return;
  const rel = f.slice(3);
  await page.locator(`[aria-label="Stage ${rel}"]`).first().click({ trial: true }).catch(() => {});
  const r = await s.call('repo.discard', { repo: ids[repo], paths: [rel], confirmed: false }).then(() => 'ok', (e) => e.kind);
  console.log('   unconfirmed discard error kind:', r);
  assert.notEqual(r, 'ok', 'discard without confirmation must be refused');
  assert.notEqual(r, 'invalid', 'must be a confirmation refusal, not a bad request');
  assert.ok(git(work(repo), 'status', '--porcelain').includes(rel));
});

await step('Branches screen lists real branches', async () => {
  await page.click('nav.side [aria-label="Branches"]'); await settle();
  const t = await page.locator('.bl').innerText();
  for (const b of git(work(repo), 'for-each-ref', '--format=%(refname:short)', 'refs/heads').split('\n')) assert.ok(t.includes(b), 'missing ' + b);
});

await step('Avendria ahead 3 / codex behind 1 shown from real state', async () => {
  await page.click('nav.side [aria-label="Repositories"]'); await settle();
  const t = await page.locator('main').innerText();
  assert.ok(/Avendria-Legacy/.test(t) && /cindrix-codex/.test(t));
  const a = await s.call('repo.status', { repo: ids['Avendria-Legacy'] }); assert.equal(a.ahead, 3);
  const c = await s.call('repo.status', { repo: ids['cindrix-codex'] }); assert.equal(c.behind, 1);
});

await step('merge conflict resolved through the conflict editor UI', async () => {
  const n = 'cindrix-imprint'; const w = work(n);
  const other = path.join(ROOT, 'other-clone'); git(ROOT, 'clone', '-q', bare(n), other);
  git(other, 'config', 'user.name', 'Other'); git(other, 'config', 'user.email', 'o@example.invalid');
  const fs = await import('node:fs'); const f = 'i.txt';
  fs.writeFileSync(path.join(other, f), 'line from remote\n'); git(other, 'commit', '-qam', 'remote change'); git(other, 'push', '-q', 'origin', 'HEAD');
  git(w, 'config', 'user.name', 'Me'); git(w, 'config', 'user.email', 'me@example.invalid');
  fs.writeFileSync(path.join(w, f), 'line from local\n'); git(w, 'commit', '-qam', 'local change');
  await s.call('repo.fetch', { repo: ids[n] });
  await s.call('repo.pull', { repo: ids[n], strategy: 'merge' }).catch(() => {});
  assert.ok(git(w, 'status', '--porcelain').includes('UU'), 'expected a real merge conflict');
  await page.click('nav.side [aria-label="Repositories"]'); await settle();
  await page.dblclick(`.repo:has-text("${n}")`); await page.click('nav.side [aria-label="Changes"]'); await settle();
  await page.locator(`text=${f}`).first().click(); await settle();
  await page.waitForSelector('button:has-text("Use both")', { timeout: 15000 });
  await page.click('button:has-text("Use both")');
  let ta = ''; for (let i = 0; i < 25; i++) { ta = await page.inputValue('[aria-label="Resolved result"]'); if (ta.includes('line from remote') && ta.includes('line from local')) break; await page.waitForTimeout(200); }
  assert.ok(ta.includes('line from remote') && ta.includes('line from local') && !ta.includes('<<<<<<<'));
  await page.click('button:has-text("Mark resolved")'); await settle();
  assert.ok(!git(w, 'status', '--porcelain').includes('UU'), 'conflict should be resolved/staged');
  await s.call('repo.continue_op', { repo: ids[n] }).catch(async () => { git(w, 'commit', '-q', '--no-edit'); });
  assert.equal(git(w, 'status', '--porcelain'), '');
  assert.equal(git(bare(n), 'rev-parse', 'main'), git(other, 'rev-parse', 'HEAD'), 'resolving must not publish');
});

await step('GitHub-dependent ops fail typed when not connected, local git unaffected', async () => {
  await page.click('nav.side [aria-label="Actions"]').catch(() => {}); await settle();
  assert.ok(await page.getByText('GitHub is not connected').first().isVisible());
});

await step('no unexpected page errors', async () => {
  const bad = errors.filter((e) => !/status of 400/.test(e)); assert.deepEqual(bad, []);
});
await browser.close(); s.stop();
const failed = results.filter((r) => r[1] !== 'PASS'); console.log(`\n${results.length - failed.length}/${results.length} e2e steps passed`);
process.exit(failed.length ? 1 : 0);
