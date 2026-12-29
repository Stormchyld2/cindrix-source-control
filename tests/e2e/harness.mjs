// Shared harness: starts the real Rust service (sc-devserver) + the built UI, drives it with Playwright.
import { createRequire } from 'node:module';
import { spawn, execSync } from 'node:child_process';
import { mkdirSync, writeFileSync, existsSync } from 'node:fs';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
export const { chromium } = require('playwright');

export const ROOT = process.env.E2E_ROOT ?? '/tmp/e2e';
export const REPO = path.resolve(fileURLToPath(new URL('../..', import.meta.url)));
const exe = process.platform === 'win32' ? '.exe' : '';
export const DEV = process.env.SC_DEVSERVER ?? path.join(REPO, 'target', 'debug', 'sc-devserver' + exe);

export function seed() { execSync(`bash "${path.join(REPO, 'tests/e2e/seed.sh')}" "${ROOT}"`, { stdio: 'inherit' }); }

export async function startServices({ port = 7071, ui = 4173, env = {} } = {}) {
  const data = path.join(ROOT, 'data'); fs.rmSync(data, { recursive: true, force: true }); mkdirSync(data, { recursive: true });
  const svc = spawn(DEV, [data, String(port), 'dev'], { stdio: ['ignore', 'inherit', 'inherit'], env: { ...process.env, ...env } });
  const dist = path.join(REPO, 'dist');
  const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.ttf': 'font/ttf', '.woff2': 'font/woff2', '.woff': 'font/woff' };
  const srv = http.createServer((q, r) => {
    let p = path.join(dist, decodeURIComponent(q.url.split('?')[0])); if (!p.startsWith(dist) || !existsSync(p) || fs.statSync(p).isDirectory()) p = path.join(dist, 'index.html');
    r.writeHead(200, { 'content-type': mime[path.extname(p)] ?? 'application/octet-stream' }); fs.createReadStream(p).pipe(r);
  }).listen(ui, '127.0.0.1');
  await new Promise((r) => setTimeout(r, 400));
  return { url: `http://127.0.0.1:${ui}/?bridge=http://127.0.0.1:${port}&token=dev`, call: async (op, args = {}) => { const r = await fetch(`http://127.0.0.1:${port}/call/${op}`, { method: 'POST', headers: { authorization: 'Bearer dev', 'content-type': 'application/json' }, body: JSON.stringify({ args }) }); const b = await r.json(); if (!r.ok) throw Object.assign(new Error(b.message), b); return b; }, stop: () => { svc.kill(); srv.close(); } };
}
export async function launch(url, { width = 1672, height = 941 } = {}) {
  const browser = await chromium.launch(); const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1 }); const page = await ctx.newPage();
  const errors = []; page.on('pageerror', (e) => errors.push(String(e))); page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto(url); await page.waitForSelector('.shell', { timeout: 10000 });
  return { browser, page, errors };
}
