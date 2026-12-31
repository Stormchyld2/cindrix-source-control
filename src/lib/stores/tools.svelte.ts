import { api } from '../api';
import { app } from './app.svelte';
import { layout, type ToolId } from './layout.svelte';
import { parseProblems, type Problem } from '../tools/problems';
import type { ProcInfo } from '../types';

export interface Seg { s: 'stdout' | 'stderr' | 'in' | 'meta'; t: string }
export interface Run extends ProcInfo { kind: 'task' | 'terminal'; segs: Seg[]; next: number; dropped: number }
const MAX_SEGS = 6000;

/** Shared state for Terminal, Output and Problems. Processes live in the backend; this only mirrors them, so hiding, docking or floating a panel never touches a running process. */
class ToolsState {
  runs = $state<Record<string, Run>>({});
  order = $state<string[]>([]);
  outputSel = $state<string | null>(null);
  terminals = $state<Record<string, string>>({}); // repo id -> terminal run id
  shells = $state<{ id: string; label: string; path: string }[]>([]);
  shell = $state('');
  history = $state<string[]>([]);
  trayActive = $state<ToolId>('output');
  private timer: ReturnType<typeof setInterval> | null = null; private busy = false;

  runList = $derived(this.order.map((id) => this.runs[id]).filter((r): r is Run => !!r));
  runningCount = $derived(this.runList.filter((r) => r.running).length);
  problems = $derived.by<Problem[]>(() => this.runList.filter((r) => r.kind === 'task').flatMap((r) => parseProblems(r.segs.filter((x) => x.s !== 'meta' && x.s !== 'in').map((x) => x.t).join(''), r.label)));

  async init() {
    if (this.shells.length) return;
    try { this.shells = (await api.proc.shells()).shells; this.shell = this.shells.find((s) => s.id === 'powershell')?.id ?? this.shells[0]?.id ?? ''; } catch { /* shown when a terminal is opened */ }
    await this.adopt();
    this.start();
  }
  /** After a reload the backend may still own running processes and their buffered output: pick them up again instead of orphaning them. */
  async adopt() {
    try {
      for (const p of (await api.proc.list()).processes) {
        if (this.runs[p.id]) continue; const kind = p.command ? 'task' : 'terminal';
        const r = await api.proc.poll(p.id, 0).catch(() => null); if (!r) continue;
        this.runs[p.id] = { ...p, kind, segs: [{ s: 'meta', t: '(reconnected after the window reloaded)\n' }, ...r.chunks.map((c) => ({ s: c.stream, t: c.text }) as Seg)], next: r.next, dropped: r.dropped, running: r.running };
        this.order.push(p.id); if (kind === 'terminal' && p.running && p.repo) this.terminals[p.repo] = p.id; if (kind === 'task') this.outputSel = p.id;
      }
    } catch { /* nothing to adopt */ }
  }
  private start() { if (!this.timer) this.timer = setInterval(() => void this.tick(), 300); }
  private async tick() {
    if (this.busy) return; const live = this.runList.filter((r) => r.running); if (!live.length) return; this.busy = true;
    try {
      for (const r of live) {
        let p; try { p = await api.proc.poll(r.id, r.next); } catch { r.running = false; continue; }
        for (const c of p.chunks) r.segs.push({ s: c.stream, t: c.text });
        if (r.segs.length > MAX_SEGS) r.segs.splice(0, r.segs.length - MAX_SEGS);
        r.next = p.next; r.running = p.running; r.exit_code = p.exit_code; r.elapsed_ms = p.elapsed_ms; r.cancelled = p.cancelled; r.timed_out = p.timed_out; r.dropped = p.dropped;
        if (!p.running) { r.segs.push({ s: 'meta', t: p.cancelled ? '\n— Cancelled —\n' : p.timed_out ? '\n— Stopped: it ran longer than the allowed time —\n' : `\n— Finished with exit code ${p.exit_code ?? 'unknown'} in ${(p.elapsed_ms / 1000).toFixed(1)} s —\n` }); void app.refreshStatus(); }
      }
    } finally { this.busy = false; }
  }
  private add(info: ProcInfo, kind: Run['kind'], intro: string) {
    this.runs[info.id] = { ...info, kind, segs: [{ s: 'meta', t: intro }], next: 0, dropped: 0 }; this.order.push(info.id); this.start();
  }
  /** Run one command (a task). Nothing here runs without an explicit call from a button the user pressed. */
  async runTask(a: { label: string; command?: string; program?: string; args?: string[]; shell?: string; cwd?: string; modifies?: boolean; confirmed?: boolean; timeout_secs?: number; env?: Record<string, string> }): Promise<string | null> {
    const repo = app.activeId; if (!repo) return null; await this.init();
    try {
      const { id } = await api.proc.start(repo, { shell: a.shell ?? this.shell, ...a });
      const shown = a.program ? `${a.program} ${(a.args ?? []).join(' ')}` : a.command ?? '';
      this.add({ id, label: a.label, shell: a.shell ?? this.shell, command: shown, cwd: a.cwd ?? '', repo, modifies: !!a.modifies, running: true, exit_code: null, cancelled: false, timed_out: false, elapsed_ms: 0, started_at: '' }, 'task', `$ ${shown}${a.cwd ? `   (in ${a.cwd})` : ''}\n`);
      this.outputSel = id; if (layout.data.tools.output.mode === 'hidden') { layout.data.tools.output.mode = 'docked'; layout.touch(); } this.trayActive = 'output';
      return id;
    } catch (e) { app.fail(e); return null; }
  }
  async openTerminal(restart = false, cwd?: string): Promise<string | null> {
    const repo = app.activeId; if (!repo) return null; await this.init();
    const cur = this.terminals[repo]; if (cur && !restart && this.runs[cur]?.running) return cur;
    if (cur && restart) { try { await api.proc.cancel(cur); } catch { /* already gone */ } }
    try {
      const { id } = await api.proc.start(repo, { shell: this.shell, interactive: true, label: 'Terminal', ...(cwd ? { cwd } : {}) });
      this.add({ id, label: 'Terminal', shell: this.shell, command: '', cwd: '', repo, modifies: false, running: true, exit_code: null, cancelled: false, timed_out: false, elapsed_ms: 0, started_at: '' }, 'terminal', `${this.shells.find((s) => s.id === this.shell)?.label ?? this.shell} — commands you type run in this repository's folder.\n`);
      this.terminals[repo] = id; return id;
    } catch (e) { app.fail(e); return null; }
  }
  async send(id: string, line: string) {
    const r = this.runs[id]; if (!r) return; r.segs.push({ s: 'in', t: `> ${line}\n` }); if (line.trim() && this.history[this.history.length - 1] !== line) this.history.push(line);
    try { await api.proc.write(id, line + '\n'); } catch (e) { app.fail(e); }
  }
  async cancel(id: string) { try { await api.proc.cancel(id); } catch (e) { app.fail(e); } }
  clearFinished() { for (const id of [...this.order]) { const r = this.runs[id]; if (r && !r.running && r.kind === 'task') { delete this.runs[id]; this.order = this.order.filter((x) => x !== id); void api.proc.remove(id).catch(() => {}); } } if (this.outputSel && !this.runs[this.outputSel]) this.outputSel = this.order.filter((i) => this.runs[i]?.kind === 'task').at(-1) ?? null; }
  text(id: string) { return (this.runs[id]?.segs ?? []).map((s) => s.t).join(''); }
}
export const tools = new ToolsState();
