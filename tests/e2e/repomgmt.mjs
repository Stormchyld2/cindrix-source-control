// Directive §5 through the real UI + real service + real Git: local repository creation and local branch rename.
import { seed, startServices, launch, ROOT } from './harness.mjs';
import { execFileSync } from 'node:child_process';
import path from 'node:path'; import fs from 'node:fs'; import assert from 'node:assert/strict';
const git = (cwd, ...a) => execFileSync('git', a, { cwd, encoding: 'utf8' }).trim();
seed(); const s = await startServices(); process.on('uncaughtException', (e) => { console.error(e); s.stop(); process.exit(1); });
await s.call('settings.update', { preferences: { git_user_name: 'T', git_user_email: 't@example.invalid' } });
const parent = path.join(ROOT, 'created'); fs.rmSync(parent, { recursive: true, force: true }); fs.mkdirSync(parent, { recursive: true });
const { browser, page, errors } = await launch(s.url);
await page.click('nav.side [aria-label="Repositories"]'); await page.waitForTimeout(500);
await page.getByRole('button', { name: /Create Repository/ }).first().click();
const dlg = page.getByRole('dialog', { name: 'Create Repository' }); await dlg.waitFor();
assert.equal(await dlg.getByRole('radio').count(), 4, 'four creation modes');
await dlg.getByRole('radio', { name: /Local only/ }).click();
assert.ok(await dlg.locator('text=Nothing leaves this computer').isVisible());
await dlg.locator('#rn').fill('ui-created'); await dlg.locator('#pf').fill(parent);
await page.waitForTimeout(800);
await dlg.getByRole('button', { name: 'Create locally' }).click(); await dlg.locator('text=Done.').waitFor({ timeout: 15000 });
const p = path.join(parent, 'ui-created');
assert.ok(fs.existsSync(path.join(p, 'README.md')) && fs.existsSync(path.join(p, '.git'))); assert.equal(git(p, 'log', '--format=%s'), 'Initial commit'); assert.equal(git(p, 'remote'), '');
console.log('PASS local repository created through the unified modal (initialized, README committed, no remote, mapped)');
await dlg.locator('.df button.primary').click();
// branch rename
git(p, 'branch', 'feat'); git(p, 'branch', 'taken'); fs.writeFileSync(path.join(p, 'wip.txt'), 'uncommitted\n');
await page.click('nav.side [aria-label="Branches"]'); await page.waitForTimeout(1200);
await page.locator('text=feat').first().click(); await page.waitForTimeout(400);
// discoverable: a visible button (directive 5), and the row's right-click menu offers the same action
await page.getByRole('button', { name: /Rename Branch/ }).waitFor();
await page.locator('text=feat').first().click({ button: 'right' }); await page.getByRole('menuitem', { name: /Rename branch/ }).waitFor(); await page.keyboard.press('Escape');
await page.getByRole('button', { name: /Rename Branch/ }).click();
const r = page.getByRole('dialog', { name: /Rename branch feat/ }); await r.waitFor();
await r.locator('#rnn').fill('taken'); assert.ok(await r.getByRole('button', { name: 'Rename locally' }).isDisabled(), 'collision blocks rename'); assert.ok(await r.locator('text=already exists').isVisible());
await r.locator('#rnn').fill('bad name'); assert.ok(await r.getByRole('button', { name: 'Rename locally' }).isDisabled());
await r.locator('#rnn').fill('feature-x'); await r.getByRole('button', { name: 'Rename locally' }).click(); await page.waitForTimeout(1500);
const names = git(p, 'branch', '--format=%(refname:short)').split('\n');
assert.ok(names.includes('feature-x') && !names.includes('feat') && names.includes('taken'));
assert.ok(fs.existsSync(path.join(p, 'wip.txt')), 'uncommitted work preserved');
console.log('PASS branch rename validates collisions/invalid names and preserves work', errors);
await browser.close(); s.stop();
