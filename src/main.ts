import { mount } from 'svelte';
import './lib/styles/tokens.css';
import './lib/styles/base.css';
import App from './App.svelte';
import PanelWindow from './PanelWindow.svelte';
import { setRuntime } from './lib/host/runtime';
import { createHttpRuntime } from './lib/host/http';

async function start() {
  const q = new URLSearchParams(location.search);
  if ('__TAURI_INTERNALS__' in window) {
    const { createTauriRuntime } = await import('./lib/host/tauri');
    setRuntime(createTauriRuntime());
  } else if (q.get('bridge')) {
    setRuntime(createHttpRuntime(q.get('bridge')!, q.get('token') ?? 'dev'));
  } else {
    document.body.innerHTML = '<p style="padding:24px;font:16px sans-serif;color:#ddd">Cindrix Source Control must run inside its desktop shell (or with ?bridge=… for development).</p>';
    return;
  }
  // A native panel window receives its panel and workspace from the host (window.__SC_PANEL__); the dev bridge uses the query string.
  const injected = (window as unknown as { __SC_PANEL__?: { panel?: string; repo?: string } }).__SC_PANEL__;
  const panel = injected?.panel ?? q.get('panel');
  if (panel && ['terminal', 'output', 'problems'].includes(panel)) mount(PanelWindow, { target: document.getElementById('app')!, props: { panel, repo: injected?.repo ?? q.get('repo') ?? '' } });
  else mount(App, { target: document.getElementById('app')! });
}
void start();
