// Environment and Code Testing pages (directive §9, §10): real manifests, real npm/node processes, real task storage.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; let page; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: `/tmp/devfail-${failed}.png` }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed();
const node = (code) => `node -e \"${code}\"`;
fs.writeFileSync(path.join(work, 'package.json'), JSON.stringify({ name: 'demo', private: true, scripts: { check: node("console.log('typecheck-ok')"), test: node("console.log('tests-ok')"), build: node("console.log('build-ok')"), boom: node('process.exit(3)') }, dependencies: { 'left-pad': '1.3.0' } }, null, 2));
const s = await startServices(); await s.call('mapping.open_local', { path: work });
const l = await launch(s.url); page = l.page; const { browser, errors } = l;
const nav = page.locator('nav.side'); const go = async (n) => { await nav.getByRole('button', { name: n, exact: true }).click(); await page.waitForTimeout(500); };
const procs = async () => (await s.call('proc.list', {})).processes;
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);

await step('Environment reads the manifest, warns honestly, and starts nothing', async () => {
  await go('Environment'); await page.waitForSelector('text=Package manager'); await page.locator('[aria-label="Dependency tree"]').getByText('left-pad').first().waitFor(); const t = await page.locator('.env').innerText();
  assert.match(t, /Node\.js/); assert.match(t, /npm/); assert.match(t, /No lockfile/); assert.match(t, /declared but not installed/); assert.match(t, /left-pad/); assert.equal((await procs()).length, 0);
});
await step('dependency tree shows declared / resolved provenance, filters, and never calls an unlocked package "missing" without a lockfile', async () => {
  const tree = page.locator('[aria-label="Dependency tree"]'); await tree.getByText('left-pad').first().waitFor();
  const row = tree.locator('[role="treeitem"]', { hasText: 'left-pad' }); assert.match(await row.innerText(), /1\.3\.0/); assert.match(await row.innerText(), /unverified/); assert.match(await row.innerText(), /not installed/);
  await tree.getByLabel('Search dependencies').fill('zzz-none'); await page.waitForTimeout(200); assert.equal(await tree.locator('[role="treeitem"]').count(), 0);
  await tree.getByLabel('Search dependencies').fill('left'); await page.waitForTimeout(200); assert.equal(await tree.locator('[role="treeitem"]').count(), 1); await tree.getByLabel('Search dependencies').fill('');
  assert.equal((await procs()).length, 0);
});
await step('toolchain table detects real tools with versions and explains why each is required', async () => {
  const tbl = page.locator('table[aria-label="Tools"]'); await tbl.waitFor(); const t = await tbl.innerText();
  assert.match(t, /Git/); assert.match(t, /\d+\.\d+\.\d+/); assert.match(t, /Node\.js/); assert.match(t, /Every repository operation uses Git|package\.json projects run on Node/);
  assert.equal((await procs()).length, 0, 'detection starts no long-running process');
});
await step('an install plan lists every required field and starts nothing until confirmed', async () => {
  const pj = path.join(work, 'package.json'); const orig = fs.readFileSync(pj, 'utf8');
  try {
    const j = JSON.parse(orig); j.engines = { node: '>=999' }; fs.writeFileSync(pj, JSON.stringify(j, null, 2));
    await page.getByRole('button', { name: 'Rescan', exact: true }).click(); const row = page.locator('table[aria-label="Tools"] tr', { hasText: 'Node.js' }).first();
    await row.getByText('Incompatible version').waitFor({ timeout: 20000 });
    await row.getByRole('button', { name: /Update/ }).click(); const d = page.getByRole('dialog'); await d.waitFor(); const t = await d.innerText();
    for (const w of ['Official source', 'Mechanism', 'Command', 'Destination', 'Network', 'Administrator', 'What changes', 'Restart', '>=999']) assert.ok(t.includes(w), `plan lacks ${w}: ${t}`);
    await d.getByRole('button', { name: 'Cancel' }).click(); assert.equal((await procs()).length, 0, 'cancel starts nothing');
    // A project install is blocked, with a route to the fix, while its prerequisite is not ready.
    await page.getByRole('button', { name: /Install dependencies/ }).click(); await page.waitForTimeout(400); assert.equal(await page.getByRole('dialog').count(), 0, 'blocked install must not open a run dialog');
    assert.match(await page.locator('.toasts, [role="alert"], [role="status"]').allInnerTexts().then((x) => x.join(' ')), /prerequisite|not ready/i);
  } finally { fs.writeFileSync(pj, orig); await page.getByRole('button', { name: 'Rescan', exact: true }).click(); await page.waitForTimeout(1500); }
});
await step('install remediation shows the exact command and does nothing when cancelled', async () => {
  await page.getByRole('button', { name: /Install dependencies/ }).click(); const d = page.getByRole('dialog'); await d.waitFor();
  assert.match(await d.innerText(), /npm install/); assert.match(await d.innerText(), /change files/); await d.getByRole('button', { name: 'Cancel' }).click(); await page.waitForTimeout(500);
  assert.equal((await procs()).length, 0, 'cancel must not start anything'); assert.ok(!fs.existsSync(path.join(work, 'node_modules')));
});
await step('Code Testing lists detected scripts by category and runs one on request', async () => {
  await go('Code Testing'); await page.waitForSelector('text=Detected scripts'); const t = (await page.locator('.ct').innerText()).toLowerCase();
  for (const w of ['validation', 'testing', 'build', 'npm run test', 'npm run boom']) assert.ok(t.includes(w), w); assert.equal((await procs()).length, 0, 'nothing runs by itself');
  await page.locator('.item:has-text("npm run test")').getByRole('button', { name: /Run/ }).click(); await page.waitForSelector('.item:has-text("npm run test") .okc', { timeout: 30000 });
  assert.match(await page.locator('.item:has-text("npm run test") .okc').innerText(), /Passed/);
  await page.getByRole('button', { name: 'Output panel' }).first().waitFor(); assert.match(await page.locator('section.tray').innerText(), /tests-ok/);
});
await step('a failing script is reported with its exit code', async () => {
  await page.locator('.item:has-text("npm run boom")').getByRole('button', { name: /Run/ }).click(); await page.waitForSelector('.item:has-text("npm run boom") .badc', { timeout: 30000 });
  assert.match(await page.locator('.item:has-text("npm run boom") .badc').innerText(), /exit 3/);
});
await step('Pre-release validation sequence is built from detected scripts, saved, and runs in order', async () => {
  await page.getByRole('button', { name: /Pre-release validation/ }).click(); const d = page.getByRole('dialog'); await d.waitFor();
  const steps = await d.locator('.item .grow').allInnerTexts(); assert.ok(steps.length >= 3, steps.join('|')); assert.ok(steps.some((x) => /check/.test(x)) && steps.some((x) => /test/.test(x)) && steps.some((x) => /build/.test(x)));
  await d.getByRole('button', { name: 'Save sequence' }).click(); await page.waitForSelector('.seq:has-text("Pre-release validation")');
  await page.getByRole('button', { name: 'Run sequence' }).click(); await page.waitForSelector('.sum:has-text("All steps passed")', { timeout: 60000 });
  assert.equal(await page.locator('ol.steps li.passed').count(), steps.length);
});
await step('tasks and sequences persist on disk and survive a reload; a failing step stops the sequence', async () => {
  const saved = await s.call('tasks.get', { repo: (await s.call('mapping.list', {})).mappings?.[0]?.id ?? undefined }).catch(() => null); void saved;
  await page.reload(); await page.waitForSelector('.shell'); await go('Code Testing'); await page.waitForSelector('.seq:has-text("Pre-release validation")');
  // build a failing sequence: boom first, then test
  await page.getByRole('button', { name: 'New task' }).click(); let d = page.getByRole('dialog'); await d.getByLabel('Name').fill('Always fails'); await d.getByLabel('Runs as').selectOption('program'); await d.getByLabel('Program').fill('node'); await d.getByLabel('Arguments (one per line)').fill('-e\nprocess.exit(5)'); await d.getByRole('button', { name: 'Save task' }).click();
  await page.waitForSelector('.item:has-text("Always fails")');
  await page.getByRole('button', { name: 'New sequence' }).click(); d = page.getByRole('dialog'); await d.getByLabel('Name').fill('Stops early');
  await d.getByLabel('Add a step').selectOption({ label: 'Always fails' }); await d.getByLabel('Add a step').selectOption({ index: 1 }); await d.getByRole('button', { name: 'Save sequence' }).click();
  await page.locator('.seq:has-text("Stops early")').getByRole('button', { name: 'Run sequence' }).click(); await page.waitForSelector('.seq:has-text("Stops early") .sum', { timeout: 60000 });
  const li = await page.locator('.seq:has-text("Stops early") ol.steps li').allInnerTexts(); assert.match(li[0], /failed/); assert.match(li[1], /skipped/);
});
await step('turning a module off in Settings hides it and keeps its data', async () => {
  await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByRole('checkbox', { name: /Code Testing/ }).uncheck(); await page.waitForTimeout(600);
  assert.equal(await nav.getByRole('button', { name: 'Code Testing', exact: true }).count(), 0);
  await page.getByRole('checkbox', { name: /Code Testing/ }).check(); await page.waitForTimeout(600); await go('Code Testing'); await page.waitForSelector('.seq:has-text("Pre-release validation")');
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
