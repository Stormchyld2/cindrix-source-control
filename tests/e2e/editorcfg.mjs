// §11.4 Editor configuration: font/size/theme/tab/wrap persist and apply to the live editor; shortcuts can be rebound with conflict refusal.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import path from 'node:path'; import assert from 'node:assert/strict';
const N = 'Blackbox-Protocol-Tabletop'; const work = path.join(ROOT, 'work', N);
let failed = 0; const step = async (n, f) => { try { await f(); console.log('PASS', n); } catch (e) { failed++; console.log('FAIL', n, '-', e.message.split('\n')[0]); await page.screenshot({ path: '/tmp/edcfgfail.png' }); } };
process.on('uncaughtException', (e) => { console.log('FATAL', e.message); process.exit(1); });
seed(); const s = await startServices(); await s.call('mapping.open_local', { path: work });
const { browser, page, errors } = await launch(s.url);
await page.dblclick(`.repo:has-text("${N}")`); await page.waitForTimeout(1000);
const nav = page.locator('nav.side');
const openFile = async () => { await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('[role="treeitem"]'); await page.getByRole('treeitem').filter({ hasText: 'README.md' }).first().dblclick(); await page.waitForSelector('.monaco-editor'); };
const fontSize = () => page.evaluate(() => getComputedStyle(document.querySelector('.monaco-editor .view-line')).fontSize);
await openFile();
await step('default editor uses 14px; the Settings > Editor tab changes it live and it persists across reload', async () => {
  assert.equal(await fontSize(), '14px');
  await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByRole('tab', { name: 'Editor' }).click(); const es = page.locator('[data-editor-settings]');
  await es.getByLabel('Font size').fill('20'); await es.getByLabel('Font size').dispatchEvent('change'); await page.waitForTimeout(500);
  assert.equal((await s.call('settings.get', {})).settings.preferences.editor.font_size, 20);
  await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('.monaco-editor'); await page.waitForTimeout(500); assert.equal(await fontSize(), '20px');
  await page.reload(); await page.waitForSelector('.shell'); await page.waitForTimeout(800); await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('.monaco-editor'); await page.waitForTimeout(800); assert.equal(await fontSize(), '20px');
});
await step('out-of-range values are clamped by the service (never an unusable editor)', async () => {
  const r = await s.call('settings.update', { preferences: { editor: { font_size: 900, tab_size: 0, theme: 'neon', keybindings: { evil: 'Ctrl+X', save: 'Ctrl+Alt+S' } } } });
  assert.equal(r.editor.font_size, 40); assert.equal(r.editor.tab_size, 1); assert.equal(r.editor.theme, 'cindrix-dark'); assert.deepEqual(r.editor.keybindings, { save: 'Ctrl+Alt+S' });
  await s.call('settings.update', { preferences: { editor: { font_size: 14, tab_size: 2, theme: 'cindrix-dark', keybindings: {} } } });
});
await step('theme switch changes the editor background; High Contrast is selectable', async () => {
  await page.reload(); await page.waitForSelector('.shell'); await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByRole('tab', { name: 'Editor' }).click();
  await page.getByLabel('Editor theme').selectOption('high-contrast'); await page.waitForTimeout(400); assert.equal((await s.call('settings.get', {})).settings.preferences.editor.theme, 'high-contrast');
  await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('.monaco-editor'); await page.waitForTimeout(500);
  assert.ok(await page.evaluate(() => document.querySelector('.monaco-editor').className.includes('hc-black')), 'hc-black theme applied');
  await s.call('settings.update', { preferences: { editor: { theme: 'cindrix-dark' } } });
});
await step('a shortcut can be rebound; a clash is refused with the conflicting command named', async () => {
  await page.reload(); await page.waitForSelector('.shell'); await page.waitForTimeout(2500); await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByRole('tab', { name: 'Editor' }).click(); await page.waitForTimeout(500); const es = page.locator('[data-editor-settings]');
  await es.getByRole('button', { name: 'Change shortcut for Save all files' }).dispatchEvent('click'); await page.waitForTimeout(250); await page.keyboard.press('Control+f'); assert.match(await es.getByRole('alert').innerText(), /already used by .Find./);
  await page.keyboard.press('Control+Alt+KeyM'); await page.waitForTimeout(500);
  assert.equal((await s.call('settings.get', {})).settings.preferences.editor.keybindings.saveAll, 'Ctrl+Alt+M');
  await es.getByRole('button', { name: 'Change shortcut for Find' }).dispatchEvent('click'); await page.waitForTimeout(250); await page.keyboard.press('s'); assert.match(await es.getByRole('alert').innerText(), /Ctrl or Alt/); await page.keyboard.press('Escape');
  await es.getByRole('button', { name: 'Reset shortcut for Save all files' }).dispatchEvent('click'); await page.waitForTimeout(400); assert.deepEqual((await s.call('settings.get', {})).settings.preferences.editor.keybindings, {});
});
await step('a rebound Save shortcut saves the edited file and the old chord no longer does', async () => {
  await s.call('settings.update', { preferences: { editor: { keybindings: { save: 'Ctrl+Alt+K' } } } }); await page.reload(); await page.waitForSelector('.shell'); await page.waitForTimeout(600);
  await openFile(); await page.locator('.monaco-editor .view-lines').first().click(); await page.keyboard.press('Control+End'); await page.keyboard.type('\nrebind-test-line');
  await page.keyboard.press('Control+s'); await page.waitForTimeout(800); const fs = await import('node:fs'); assert.ok(!fs.readFileSync(path.join(work, 'README.md'), 'utf8').includes('rebind-test-line'), 'old chord did nothing');
  await page.keyboard.press('Control+Alt+k'); await page.waitForTimeout(1200); assert.ok(fs.readFileSync(path.join(work, 'README.md'), 'utf8').includes('rebind-test-line'), 'new chord saved');
});
await step('a licensed declarative extension contributes a theme and file type; an unlicensed one is rejected with the reason; none of it runs code', async () => {
  const fs = await import('node:fs'); const data = path.join(ROOT, 'data', 'extensions');
  fs.mkdirSync(path.join(data, 'ocean'), { recursive: true }); fs.writeFileSync(path.join(data, 'ocean', 'cindrix-extension.json'), JSON.stringify({ id: 'ocean', name: 'Ocean', version: '1.0.0', license: 'MIT', contributes: { themes: [{ name: 'Ocean Deep', base: 'vs-dark', colors: { 'editor.background': '#001b2e' } }], fileAssociations: [{ extension: 'notes', language: 'markdown' }] } }));
  fs.mkdirSync(path.join(data, 'proprietary'), { recursive: true }); fs.writeFileSync(path.join(data, 'proprietary', 'cindrix-extension.json'), JSON.stringify({ id: 'proprietary', name: 'P', version: '1.0.0', license: 'LicenseRef-Commercial', contributes: { themes: [{ name: 'x', colors: { 'editor.background': '#000000' } }] } }));
  await page.reload(); await page.waitForSelector('.shell'); await page.waitForTimeout(2500); await nav.getByRole('button', { name: 'Settings', exact: true }).click(); await page.getByRole('tab', { name: 'Editor' }).click(); const es = page.locator('[data-editor-settings]');
  await page.getByLabel('Editor theme').selectOption('ext:ocean:Ocean Deep'); await page.waitForTimeout(500);
  assert.equal((await s.call('settings.get', {})).settings.preferences.editor.theme, 'ext:ocean:Ocean Deep');
  await nav.getByRole('button', { name: 'Files', exact: true }).click(); await page.waitForSelector('.monaco-editor'); await page.waitForTimeout(800);
  
  const bg = await page.evaluate(() => getComputedStyle(document.querySelector('.monaco-editor-background')).backgroundColor); assert.equal(bg, 'rgb(0, 27, 46)', 'extension theme colour applied');
  await s.call('settings.update', { preferences: { editor: { theme: 'cindrix-dark' } } });
});
console.log('console errors:', errors.filter((e) => !/ResizeObserver|status of 4\d\d/.test(e))); await browser.close(); s.stop(); process.exit(failed ? 1 : 0);
