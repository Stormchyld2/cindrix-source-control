// Layout at the supported Windows resolutions and scale factors (directive §4.4): no horizontal overflow, nav/header/content reachable,
// panels clamp on screen. Screenshots go to E2E_SHOTS for the evidence bundle.
import { seed, startServices, ROOT, chromium } from './harness.mjs';
import path from 'node:path';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N); const shots = process.env.E2E_SHOTS ?? path.join(ROOT, 'shots'); fs.mkdirSync(shots, { recursive: true });
// css px viewports: physical resolution / Windows display scaling
const SIZES = [['1280x720 (1280x720 @100%)', 1280, 720], ['1366x768 (1366x768 @100%)', 1366, 768], ['1536x864 (1920x1080 @125%)', 1536, 864], ['1600x900 (1600x900 @100%)', 1600, 900], ['1280x720 (1920x1080 @150%)', 1280, 720], ['1920x1080 (1920x1080 @100%)', 1920, 1080], ['2560x1440 (2560x1440 @100%)', 2560, 1440], ['1707x960 (2560x1440 @150%)', 1707, 960]];
const SCREENS = ['Repositories', 'Files', 'Changes', 'History', 'Branches', 'Environment', 'Code Testing', 'Actions', 'Releases', 'Settings'];
let failed = 0; process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); await s.call('mapping.open_local', { path: work });
const browser = await chromium.launch();
for (const [label, w, h] of SIZES) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 1 }); const page = await ctx.newPage();
  await page.goto(s.url); await page.waitForSelector('.shell'); await page.waitForTimeout(1800) /* let the app restore its last page first */; await page.locator('nav.side').getByRole('button', { name: 'Repositories', exact: true }).click(); await page.waitForTimeout(500); await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(800);
  const problems = [];
  for (const name of SCREENS) {
    await page.locator('nav.side').getByRole('button', { name, exact: true }).click(); await page.waitForTimeout(450);
    if (name === 'Files') { await page.locator('[role="treeitem"]').first().waitFor(); }
    const m = await page.evaluate(() => { const d = document.documentElement; const nav = document.querySelector('nav.side')?.getBoundingClientRect(); const main = document.querySelector('main.main')?.getBoundingClientRect(); const hdr = document.querySelector('header.title')?.getBoundingClientRect();
      return { sw: d.scrollWidth, iw: window.innerWidth, bodyOverflowX: d.scrollWidth > window.innerWidth + 1, nav: nav && { w: nav.width, bottom: nav.bottom }, mainLeft: main?.left, mainW: main?.width, hdrH: hdr?.height, ih: window.innerHeight }; });
    if (m.bodyOverflowX) problems.push(`${name}: horizontal overflow (${m.sw} > ${m.iw})`);
    if (!m.nav || m.nav.w < 50 || m.nav.bottom > m.ih + 1) problems.push(`${name}: navigation not fully on screen`);
    if (m.mainW < w - 80) problems.push(`${name}: content area too narrow (${m.mainW})`);
    await page.screenshot({ path: path.join(shots, `${w}x${h}-${name.replace(/ /g, '')}-${label.includes('@125') ? '125' : label.includes('@150') ? '150' : '100'}.png`) });
  }
  // a floating tool window saved far off screen must come back on screen at this size
  const l = (await s.call('fs.layout_get', {})).layout ?? {}; l.tools = { ...(l.tools ?? {}), output: { mode: 'floating', height: 260, float: { x: 5000, y: 4000, w: 900, h: 500 } } }; await s.call('fs.layout_set', { layout: l });
  await page.reload(); await page.waitForSelector('.shell'); await page.waitForTimeout(1500); /* tool panels exist only on IDE pages (directive 6) */ await page.locator('nav.side').getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('section.fw'); const b = await page.locator('section.fw').boundingBox();
  if (!(b.x >= 0 && b.y >= 0 && b.x + b.width <= w + 1 && b.y + b.height <= h + 1)) problems.push(`floating window off screen: ${JSON.stringify(b)}`);
  l.tools.output = { mode: 'hidden', height: 260, float: { x: 100, y: 100, w: 600, h: 300 } }; await s.call('fs.layout_set', { layout: l });
  console.log(problems.length ? 'FAIL' : 'PASS', label, problems.join('; ')); if (problems.length) failed++; await ctx.close();
}
await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
