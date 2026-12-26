import type { ApiError, Bridge, HostAdapter, Runtime } from './types';

/**
 * Development/e2e runtime: talks to `sc-devserver` (the same Rust service) over loopback HTTP.
 * Pickers read from `window.__SC_PICK__` so automated tests can script native-dialog answers.
 */
export function createHttpRuntime(base: string, token: string): Runtime {
  const bridge: Bridge = {
    async call(op, args = {}, opts) {
      let r: Response;
      try {
        r = await fetch(`${base}/call/${op}`, { method: 'POST', headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` }, body: JSON.stringify({ args, op_id: opts?.opId }) });
      } catch { throw { kind: 'bridge', message: 'Cannot reach the application service.' } satisfies ApiError; }
      const body = await r.json();
      if (!r.ok) throw body as ApiError;
      return body;
    },
    async cancel(opId) { await bridge.call('cancel', {}, { opId }).catch(() => {}); },
  };
  const w = window as unknown as { __SC_PICK__?: string[]; __SC_OPENED__?: string[] };
  const host: HostAdapter = {
    name: 'dev-http',
    async pick() { return w.__SC_PICK__?.shift() ?? null; },
    async openUrl(url) { (w.__SC_OPENED__ ??= []).push(url); },
    async reveal(path) { (w.__SC_OPENED__ ??= []).push(path); },
    confirmProjectSwitch: async () => true,
  };
  return { bridge, host };
}
