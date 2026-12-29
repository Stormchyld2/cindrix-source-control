// Navigation + Switch Workspace behaviour (owner amendment §2–§4, acceptance items 1–5, 13): real service, real repos.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
import assert from 'node:assert/strict';
const work = (n) => path.join(ROOT, 'work', n);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); } };
seed(); const s = await startServices();
for (const n of ['Blackbox-Protocol-Tabletop', 'Avendria-Legacy']) await s.call('mapping.open_local', { path: work(n) });
const { browser, page, errors } = await launch(s.url);
const nav = page.locator('nav.side');
const width = async () => (await nav.boundingBox()).width;
const SECTIONS = { Repositories: 'text=Repositories', Changes: '[aria-label="Commit message"]', History: 'text=History', Branches: 'text=Branches', Actions: 'text=Actions', Releases: 'text=Releases', Settings: 'text=GitHub Connection' };

await step('1 first launch is collapsed (~56px), icon-only, with tooltips and an expand control', async () => {
  const w = await width(); assert.ok(w >= 54 && w <= 60, `width ${w}`);
  assert.equal(await nav.locator('span.grow').count(), 0, 'no text labels while collapsed');
  assert.ok(await nav.getByRole('button', { name: 'Expand navigation' }).isVisible());
  assert.equal(await nav.getByRole('button', { name: 'Switch workspace' }).count(), 1);
  assert.match(await nav.getByRole('button', { name: 'Changes' }).getAttribute('title'), /Changes/);
});
await step('2 every collapsed icon opens its own section', async () => {
  await page.dblclick('.repo:has-text("Blackbox-Protocol-Tabletop")'); await page.waitForTimeout(1000);
  for (const [name, sel] of Object.entries(SECTIONS)) {
    await nav.getByRole('button', { name, exact: true }).click(); await page.waitForTimeout(500);
    assert.equal(await nav.getByRole('button', { name, exact: true }).getAttribute('aria-current'), 'page', name + ' not active');
    await page.locator(sel).first().waitFor({ timeout: 4000 });
  }
});
await step('4 expanding/collapsing keeps the page and unsaved typing', async () => {
  await nav.getByRole('button', { name: 'Changes', exact: true }).click(); await page.waitForTimeout(600);
  await page.fill('[aria-label="Commit message"]', 'half-written message');
  await nav.getByRole('button', { name: 'Expand navigation' }).click(); await page.waitForTimeout(300);
  assert.equal(await page.inputValue('[aria-label="Commit message"]'), 'half-written message');
  await nav.getByRole('button', { name: 'Collapse navigation' }).click(); await page.waitForTimeout(300);
  assert.equal(await page.inputValue('[aria-label="Commit message"]'), 'half-written message');
});
await step('3 expanded shows labels, order and the full Workspace card', async () => {
  await nav.getByRole('button', { name: 'Expand navigation' }).click(); await page.waitForTimeout(300);
  assert.ok((await width()) >= 220);
  const labels = await nav.locator('button.nav').allInnerTexts();
  const order = ['Repositories', 'Changes', 'History', 'Branches', 'Actions', 'Releases', 'Settings'];
  let last = -1; for (const o of order) { const i = labels.findIndex((l) => l.includes(o)); assert.ok(i > last, `${o} out of order: ${labels}`); last = i; }
  const card = await nav.locator('.ws').innerText(); assert.match(card, /Blackbox-Protocol-Tabletop/); assert.match(card, /uncommitted|Clean/);
});
await step('5 Switch Workspace modal works from the expanded card and the collapsed icon (no dropdown)', async () => {
  for (const collapsedMode of [false, true]) {
    if (collapsedMode) { await nav.getByRole('button', { name: 'Collapse navigation' }).click(); await page.waitForTimeout(300); }
    await nav.getByRole('button', { name: 'Switch workspace' }).click();
    const dlg = page.getByRole('dialog', { name: 'Switch Workspace' }); await dlg.waitFor();
    assert.ok(await dlg.locator('text=Active').first().isVisible());
    await dlg.getByLabel('Search workspaces').fill('avendria');
    assert.equal(await dlg.getByRole('option').count(), 1);
    assert.match(await dlg.innerText(), /Branch:/);
    await dlg.getByRole('option').click(); await page.waitForTimeout(800);
    assert.equal(await page.getByRole('dialog').count(), 0);
    assert.match(await page.locator('.repo-header, header.rh, main').first().innerText(), /Avendria|Select/);
    // switch back
    await nav.getByRole('button', { name: 'Switch workspace' }).click();
    const d2 = page.getByRole('dialog', { name: 'Switch Workspace' }); await d2.getByRole('option', { name: /Blackbox/ }).click(); await page.waitForTimeout(600);
  }
  await nav.getByRole('button', { name: 'Switch workspace' }).click(); await page.keyboard.press('Escape'); await page.waitForTimeout(200);
  assert.equal(await page.getByRole('dialog').count(), 0, 'Escape cancels');
});
await step('13 the chosen configuration survives a restart (reload of the app)', async () => {
  await nav.getByRole('button', { name: 'Expand navigation' }).click(); await page.waitForTimeout(500);
  await page.reload(); await page.waitForTimeout(1500);
  assert.ok((await width()) >= 220, 'expanded after reload');
  await nav.getByRole('button', { name: 'Collapse navigation' }).click(); await page.waitForTimeout(500);
  await page.reload(); await page.waitForTimeout(1500);
  assert.ok((await width()) <= 60, 'collapsed after reload');
});
await step('UI-01 token type selector opens the matching GitHub page and shows matching guidance', async () => {
  await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.waitForSelector('#tt');
  assert.match(await page.locator('.guide').innerText(), /Contents[\s\S]*Read and write/); assert.equal(await page.inputValue('#tt'), 'fine');
  const open = async () => { await page.evaluate(() => { window.__SC_OPENED__ = []; }); await page.getByRole('button', { name: /token on GitHub/ }).click(); return (await page.evaluate(() => window.__SC_OPENED__))[0]; };
  assert.equal(await open(), 'https://github.com/settings/personal-access-tokens/new');
  await page.selectOption('#tt', 'classic'); assert.match(await page.locator('.guide').innerText(), /repo[\s\S]*workflow/);
  assert.match(await open(), /^https:\/\/github\.com\/settings\/tokens\/new\?scopes=repo,workflow/);
  assert.equal(await page.locator('#tk').getAttribute('type'), 'password');
});
console.log('console errors:', errors); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
