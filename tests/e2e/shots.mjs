import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path';
const out = process.argv[2] ?? '/tmp/shots'; import fs from 'node:fs'; fs.mkdirSync(out, { recursive: true });
seed(); const s = await startServices();
for (const n of ['Blackbox-Protocol-Tabletop', 'Cindrix-ttrpg-foundation', 'Avendria-Legacy', 'cindrix-codex', 'cindrix-imprint'])
  await s.call('mapping.open_local', { path: path.join(ROOT, 'work', n) });
const { browser, page, errors } = await launch(s.url);
await page.waitForTimeout(1200);
const shot = async (n) => { await page.waitForTimeout(700); await page.screenshot({ path: `${out}/${n}.png` }); };
await shot('01-repositories');
await page.dblclick('.repo:has-text("Blackbox-Protocol-Tabletop")');
for (const [nav, name] of [['Changes', '02-changes'], ['History', '03-history'], ['Branches', '04-branches'], ['Actions', '05-actions'], ['Releases', '06-releases'], ['Settings', '07-settings']]) { await page.click(`nav.side [aria-label="${nav}"]`); await shot(name); }
console.log('console errors:', errors); await browser.close(); s.stop();
