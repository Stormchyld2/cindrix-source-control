// BUG-01 native verification: sustained operation of the packaged Windows app must not show console windows or
// steal keyboard focus, and disabling Auto-refresh must really stop scheduled Git runs.
// Uses a release build of the same commit with a WebView2 debug port (test-only window arguments).
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
const { chromium } = createRequire(import.meta.url)('playwright');

const src = process.argv[2]; const work = path.resolve(process.argv[3] ?? 'artifacts/bug01');
const PHASE_MS = Number(process.env.BUG01_PHASE_MS ?? 45000);
fs.rmSync(work, { recursive: true, force: true }); fs.mkdirSync(work, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const git = (cwd, ...a) => execFileSync('git', a, { cwd, encoding: 'utf8' }).trim();

// --- controlled test repository with a remote, local changes and an unpushed commit
const bare = path.join(work, 'remote.git'); const repo = path.join(work, 'repo');
execFileSync('git', ['init', '-q', '--bare', '--initial-branch=main', bare]);
execFileSync('git', ['init', '-q', '--initial-branch=main', repo]);
git(repo, 'config', 'user.name', 'T'); git(repo, 'config', 'user.email', 't@example.invalid');
fs.writeFileSync(path.join(repo, 'a.txt'), 'one\n'); git(repo, 'add', '.'); git(repo, 'commit', '-qm', 'one');
git(repo, 'remote', 'add', 'origin', bare); git(repo, 'push', '-q', '-u', 'origin', 'main');
fs.writeFileSync(path.join(repo, 'a.txt'), 'one\ntwo\n'); fs.writeFileSync(path.join(repo, 'new.txt'), 'x\n');

// --- monitor
const mon = path.join(work, 'monitor.jsonl'); const stopFile = path.join(work, 'monitor.stop');
const monitor = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.resolve('tests/e2e/win-monitor.ps1'), '-Out', mon, '-StopFile', stopFile], { stdio: 'ignore' });
const events = () => (fs.existsSync(mon) ? fs.readFileSync(mon, 'utf8') : '').split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l.replace(/^\uFEFF/, '')); } catch { return null; } }).filter(Boolean);
// PowerShell start-up plus compiling the Win32 helper can be slow on a busy runner: wait for the explicit ready event.
let info; for (let i = 0; i < 120 && !info; i++) { info = events().find((e) => e.kind === 'info' && e.msg === 'monitor started'); if (!info) await sleep(500); }
assert.ok(info, 'monitor did not start within 60 s');
console.log('monitor started; process start trace available:', info.trace);

// --- positive control: a deliberately visible console must be detected, otherwise this test proves nothing
const mark = Date.now();
execFileSync('powershell', ['-NoProfile', '-Command', "Start-Process -FilePath cmd.exe -ArgumentList '/c','ping -n 4 127.0.0.1 > nul' -WindowStyle Normal"]);
await sleep(3500);
const control = events().filter((e) => e.kind === 'window' && Date.parse(e.t) >= mark);
console.log('positive control windows:', JSON.stringify(control.map((e) => [e.class, e.proc, e.title])));
const controlSeen = control.some((e) => /ConsoleWindowClass|CASCADIA/.test(e.class) || /^(cmd|conhost|WindowsTerminal)$/i.test(e.proc));
const controlProc = events().some((e) => e.kind === 'process' && /^cmd\.exe$/i.test(e.name) && Date.parse(e.t) >= mark);
console.log('positive control: window detected =', controlSeen, ' process-start detected =', controlProc);
await sleep(2500);

// --- launch the packaged-style app (portable)
const app = path.join(work, 'app'); fs.mkdirSync(app);
const exe = path.join(app, 'CindrixSourceControl.exe'); fs.copyFileSync(src, exe); fs.writeFileSync(path.join(app, 'cindrix-portable.flag'), '');
const t0 = new Date();
const child = spawn(exe, [], { stdio: 'ignore' });
let browser, page;
for (let i = 0; i < 60 && !page; i++) { try { browser = await chromium.connectOverCDP('http://127.0.0.1:9222'); page = browser.contexts()[0]?.pages()[0]; if (page) await page.waitForSelector('.shell', { timeout: 20000 }); else await browser.close(); } catch { page = undefined; await sleep(1000); } }
assert.ok(page, 'could not attach to the app');
const call = (op, args = {}) => page.evaluate(async ([o, a]) => window.__TAURI_INTERNALS__.invoke('sc_call', { op: o, args: a, opId: null }), [op, args]);
const mapped = await call('mapping.open_local', { path: repo });
const id = mapped.mapping.id; await call('mapping.set_active', { id });
await page.reload(); await page.waitForSelector('.shell'); await sleep(2000);
await page.click('nav.side [aria-label="Changes"]'); await sleep(1500);

const gitStarts = () => events().filter((e) => e.kind === 'process' && /^git(-remote-https)?\.exe$/i.test(e.name));
async function sustained(label, ms, withGitOps) {
  const from = Date.now(); const before = gitStarts().length; let n = 0;
  while (Date.now() - from < ms) {
    await page.evaluate(() => window.dispatchEvent(new Event('focus'))); n++;
    if (withGitOps) {
      await call('repo.status', { repo: id }); await call('mapping.list');
      if (n % 3 === 0) await call('repo.fetch', { repo: id });
      await page.click(['nav.side [aria-label="Changes"]', 'nav.side [aria-label="History"]', 'nav.side [aria-label="Branches"]'][n % 3]);
      await page.locator('button:has-text("Fetch")').first().click().catch(() => {});
    }
    await sleep(2500);
  }
  await sleep(1500);
  const k = gitStarts().length - before; console.log(`${label}: ${n} focus events; git processes started: ${k}`); return k;
}
const onCount = await sustained('auto-refresh ON  (focus events + manual refresh + git operations)', PHASE_MS, true);
// Turn Auto-refresh off the way a user does: through the Settings screen (this also updates the UI's own state).
await page.click('nav.side [aria-label="Settings"]'); await page.getByLabel('Auto-refresh repository status').uncheck(); await sleep(1500);
assert.ok(fs.readFileSync(path.join(app, 'CindrixData', 'settings.json'), 'utf8').includes('"auto_refresh": false'), 'setting not persisted as off');
await page.click('nav.side [aria-label="Changes"]'); await sleep(8000);
const offIdle = await sustained('auto-refresh OFF (idle, focus events only)', PHASE_MS, false);
const offManual = (async () => { const b = gitStarts().length; await call('repo.status', { repo: id }); await sleep(1500); return gitStarts().length - b; })();
const manual = await offManual; console.log('auto-refresh OFF, one manual status call -> git processes started:', manual);

fs.writeFileSync(stopFile, 'x'); await sleep(2500);
try { await browser.close(); } catch {}
try { execFileSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
const all = events().filter((e) => Date.parse(e.t) >= t0.getTime());
fs.writeFileSync(path.join(work, 'summary.json'), JSON.stringify({ controlSeen, controlProc, onCount, offIdle, manual, events: all }, null, 1));

// --- verdicts
const consoleLike = (e) => /ConsoleWindowClass|CASCADIA_HOSTING/.test(e.class) || /^(git|git-remote-https|git-credential-manager|cmd|conhost|sh|bash|OpenConsole|WindowsTerminal)$/i.test(e.proc);
const badWindows = all.filter((e) => e.kind === 'window' && consoleLike(e));
const badFg = all.filter((e) => e.kind === 'foreground' && consoleLike(e));
console.log('new visible console-like windows during the app run:', badWindows.length, JSON.stringify(badWindows.slice(0, 5)));
console.log('foreground changes to console-like/git processes:', badFg.length, JSON.stringify(badFg.slice(0, 5)));
console.log('foreground sequence:', JSON.stringify([...new Set(all.filter((e) => e.kind === 'foreground').map((e) => `${e.proc}:${e.class}`))]));
let fail = 0; const check = (ok, msg) => { console.log(ok ? 'PASS' : 'FAIL', msg); if (!ok) fail++; };
check(controlSeen, 'monitor detects a deliberately visible console window (positive control)');
check(badWindows.length === 0, 'no console window appeared during sustained operation');
check(badFg.length === 0, 'keyboard focus was never taken by a console/git process');
check(onCount > 0, 'git operations were observed while auto-refresh was on (measurement works)');
check(offIdle === 0, 'auto-refresh OFF: no git process started while idle despite focus events');
check(manual > 0, 'a manual refresh still runs git when auto-refresh is OFF');
process.exit(fail ? 1 : 0);
