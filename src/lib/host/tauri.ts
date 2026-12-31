import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import type { ApiError, Bridge, HostAdapter, Runtime } from './types';

function toApiError(e: unknown): ApiError {
  if (e && typeof e === 'object' && 'kind' in e && 'message' in e) return e as ApiError;
  return { kind: 'internal', message: typeof e === 'string' ? e : 'Unexpected error' };
}

export function createTauriRuntime(): Runtime {
  const bridge: Bridge = {
    async call(op, args = {}, opts) {
      try { return (await invoke('sc_call', { op, args, opId: opts?.opId ?? null })) as never; }
      catch (e) { throw toApiError(e); }
    },
    async cancel(opId) { await invoke('sc_cancel', { opId }); },
  };
  const w = getCurrentWindow();
  const host: HostAdapter = {
    name: 'standalone-tauri',
    async pick(o) {
      const r = await openDialog({ directory: o.directory ?? true, multiple: false, title: o.title, defaultPath: o.defaultPath });
      return typeof r === 'string' ? r : null;
    },
    openUrl: (url) => invoke('sc_open_url', { url }),
    reveal: (path) => invoke('sc_reveal', { path }),
    confirmProjectSwitch: async () => true,
    openPanel: (panel, repo) => invoke('sc_open_panel', { panel, repo }),
    window: { minimize: () => w.minimize(), toggleMaximize: () => w.toggleMaximize(), close: () => w.close(), startDrag: () => w.startDragging() },
  };
  return { bridge, host };
}
