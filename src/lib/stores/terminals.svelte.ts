import { ptyApi } from '../api';
import { app } from './app.svelte';
import { tools } from './tools.svelte';

export interface TermMeta { id: string; repo: string; label: string; shell: string; cwd: string; exited: boolean; exit_code: number | null }
const dec = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
const enc = (s: string) => { const b = new TextEncoder().encode(s); let t = ''; for (const x of b) t += String.fromCharCode(x); return btoa(t); };
const MAX_REPLAY = 2 * 1024 * 1024;

/** Terminal sessions live in the backend. This store only remembers which ones exist, keeps a replay copy of their output so a
 *  terminal widget can be re-created (panel hidden, floated, page changed) without losing anything, and feeds live output. */
class Terminals {
  sessions = $state<TermMeta[]>([]);
  active = $state<Record<string, string | undefined>>({});  // repo -> active session id
  split = $state<Record<string, string | undefined>>({});   // repo -> second visible session id
  private replay = new Map<string, { chunks: Uint8Array[]; bytes: number; next: number }>();
  private sinks = new Map<string, Set<(b: Uint8Array) => void>>();
  private timer: ReturnType<typeof setInterval> | null = null; private busy = false; private adopted = false;

  forRepo(repo: string | null | undefined) { return repo ? this.sessions.filter((s) => s.repo === repo) : []; }
  attach(id: string, sink: (b: Uint8Array) => void) {
    const r = this.replay.get(id); if (r) for (const c of r.chunks) sink(c);
    let set = this.sinks.get(id); if (!set) this.sinks.set(id, (set = new Set())); set.add(sink);
    return () => { set!.delete(sink); };
  }
  async init() {
    if (!this.timer) this.timer = setInterval(() => void this.tick(), 70);
    if (this.adopted) return; this.adopted = true;
    try { for (const s of (await ptyApi.list()).sessions) if (s.repo && !this.sessions.some((x) => x.id === s.id)) { this.sessions.push({ id: s.id, repo: s.repo, label: s.label, shell: s.shell, cwd: s.cwd, exited: s.exited, exit_code: s.exit_code }); this.active[s.repo] ??= s.id; } } catch { /* nothing to adopt */ }
  }
  async start(o: { shell?: string; cwd?: string; label?: string } = {}): Promise<string | null> {
    const repo = app.activeId; if (!repo) return null; await this.init(); await tools.init();
    const shell = o.shell ?? tools.shell;
    try {
      const r = await ptyApi.start(repo, { shell, cwd: o.cwd, label: o.label ?? tools.shells.find((s) => s.id === shell)?.label ?? shell, cols: 100, rows: 28 });
      this.sessions.push({ id: r.id, repo, label: o.label ?? tools.shells.find((s) => s.id === shell)?.label ?? shell, shell, cwd: o.cwd ?? '', exited: false, exit_code: null });
      this.active[repo] = r.id; return r.id;
    } catch (e) { app.fail(e); return null; }
  }
  async write(id: string, text: string) { try { await ptyApi.write(id, enc(text)); } catch { /* session ended: the widget shows it */ } }
  resize(id: string, cols: number, rows: number) { void ptyApi.resize(id, cols, rows).catch(() => {}); }
  async kill(id: string) { try { await ptyApi.kill(id); } catch (e) { app.fail(e); } }
  async close(id: string) {
    const s = this.sessions.find((x) => x.id === id); if (!s) return;
    if (!s.exited) await this.kill(id);
    for (let i = 0; i < 20 && !this.sessions.find((x) => x.id === id)?.exited; i++) await new Promise((r) => setTimeout(r, 100));
    await ptyApi.remove(id).catch(() => {}); this.sessions = this.sessions.filter((x) => x.id !== id); this.replay.delete(id); this.sinks.delete(id);
    const rest = this.sessions.filter((x) => x.repo === s.repo); if (this.active[s.repo] === id) this.active[s.repo] = rest[0]?.id; if (this.split[s.repo] === id) this.split[s.repo] = undefined;
  }
  private async tick() {
    if (this.busy) return; const live = this.sessions.filter((s) => !s.exited); if (!live.length) return; this.busy = true;
    try {
      for (const s of live) {
        const rp = this.replay.get(s.id) ?? { chunks: [], bytes: 0, next: 0 }; this.replay.set(s.id, rp);
        const r = await ptyApi.poll(s.id, rp.next).catch(() => null); if (!r) continue;
        for (const c of r.chunks) { const b = dec(c.data); rp.chunks.push(b); rp.bytes += b.length; while (rp.bytes > MAX_REPLAY && rp.chunks.length > 1) rp.bytes -= rp.chunks.shift()!.length; for (const k of this.sinks.get(s.id) ?? []) k(b); }
        rp.next = r.next; if (r.exited) { s.exited = true; s.exit_code = r.exit_code; for (const k of this.sinks.get(s.id) ?? []) k(new TextEncoder().encode(`\r\n\x1b[2m[session ended${r.exit_code != null ? `, exit code ${r.exit_code}` : ''}]\x1b[0m\r\n`)); }
      }
    } finally { this.busy = false; }
  }
}
export const terms = new Terminals();
