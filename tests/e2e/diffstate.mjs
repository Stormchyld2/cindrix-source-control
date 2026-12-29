// Directive 3.4: a status refresh must not re-mount the diff or discard selected lines / scroll / hunk state.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path'; import fs from 'node:fs';
import assert from 'node:assert/strict';
seed(); const s = await startServices();
const w = path.join(ROOT, 'work', 'Blackbox-Protocol-Tabletop');
await s.call('mapping.open_local', { path: w });
fs.writeFileSync(path.join(w, 'long.txt'), Array.from({ length: 300 }, (_, i) => `line ${i}`).join('\n') + '\n');
const { browser, page, errors } = await launch(s.url);
await page.dblclick('.repo:has-text("Blackbox-Protocol-Tabletop")'); await page.waitForTimeout(1000);
await page.locator('text=README.md').first().click(); await page.waitForTimeout(800);
const box = page.locator('.hunk').first(); await box.waitFor();
const cb = page.locator('[aria-label="Select line"], [aria-label="Select added line"]').first(); await cb.check();
await page.evaluate(() => { document.querySelector('.hunk').dataset.mark = 'same-node'; });
const before = await page.locator('.hunk').first().innerHTML();
const mutations = await page.evaluate(() => new Promise((res) => { let n = 0; const root = document.querySelector('.hunk').parentElement; const mo = new MutationObserver((m) => { n += m.filter((x) => x.removedNodes.length).length; }); mo.observe(root, { childList: true, subtree: true }); window.__mo = () => { mo.disconnect(); return n; }; res(0); }));
for (let i = 0; i < 3; i++) { await page.waitForTimeout(4200); await page.evaluate(() => window.dispatchEvent(new Event('focus'))); }
await page.waitForTimeout(1500);
const removed = await page.evaluate(() => window.__mo());
const stillMarked = await page.evaluate(() => document.querySelector('.hunk')?.dataset.mark);
const stillChecked = await page.locator('[aria-label="Select line"], [aria-label="Select added line"]').first().isChecked();
console.log('removed nodes during refreshes:', removed, 'same node:', stillMarked, 'selection kept:', stillChecked);
assert.equal(stillMarked, 'same-node', 'diff was re-mounted by a refresh');
assert.equal(removed, 0, 'DOM nodes were removed during unchanged refreshes (flash)');
assert.ok(stillChecked, 'selected line was lost');
await page.waitForTimeout(100);
// a real content change still updates the view
fs.appendFileSync(path.join(w, 'README.md'), 'extra line from outside\n');
await page.waitForTimeout(4200); await page.evaluate(() => window.dispatchEvent(new Event('focus'))); await page.waitForTimeout(1500);
assert.ok((await page.locator('main').innerText()).includes('extra line from outside'), 'real change must still be shown');
console.log('PASS diff state preserved across refreshes; real changes still shown', errors);
await browser.close(); s.stop();
