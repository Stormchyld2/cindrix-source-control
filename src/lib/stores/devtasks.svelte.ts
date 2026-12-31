import { api } from '../api';
import { app } from './app.svelte';
import { tools } from './tools.svelte';
import type { EnvProject, SeqDef, TaskDef } from '../types';

export interface Detected { key: string; label: string; category: 'validate' | 'test' | 'build' | 'lint' | 'other'; program: string; args: string[]; cwd: string; shown: string; kind: string }
export type StepState = 'pending' | 'running' | 'passed' | 'failed' | 'cancelled' | 'skipped';
const cat = (n: string): Detected['category'] => (/^(test|tests|vitest|jest|e2e|unit)/i.test(n) ? 'test' : /^(build|bundle|compile|package|dist)/i.test(n) ? 'build' : /lint|format|fmt|prettier/i.test(n) ? 'lint' : /check|type|validate|verify|tsc/i.test(n) ? 'validate' : 'other');

class DevTasks {
  projects = $state<EnvProject[]>([]); scanned = $state(false); scanning = $state(false); scanError = $state('');
  tasks = $state<TaskDef[]>([]); sequences = $state<SeqDef[]>([]); warning = $state('');
  results = $state<Record<string, { ok: boolean; at: number; exit: number | null; runId: string }>>({});
  seqRun = $state<{ seqId: string; states: Record<string, StepState>; running: boolean; cancelled: boolean } | null>(null);
  private loadedFor = ''; private abort = false;

  async scan() {
    const repo = app.activeId; if (!repo) return; this.scanning = true; this.scanError = '';
    try { this.projects = (await api.env.scan(repo)).projects; this.scanned = true; } catch (e) { this.scanError = (e as Error).message; } finally { this.scanning = false; }
  }
  async load() {
    const repo = app.activeId; if (!repo || this.loadedFor === repo) return; this.loadedFor = repo;
    try { const r = await api.tasks.get(repo); this.tasks = r.tasks ?? []; this.sequences = r.sequences ?? []; this.warning = r.warning ?? ''; } catch (e) { app.fail(e); }
  }
  reset() { this.loadedFor = ''; this.scanned = false; this.projects = []; this.tasks = []; this.sequences = []; this.results = {}; this.seqRun = null; }
  async save() { const repo = app.activeId; if (!repo) return false; try { await api.tasks.set(repo, $state.snapshot(this.tasks) as TaskDef[], $state.snapshot(this.sequences) as SeqDef[]); return true; } catch (e) { app.fail(e); return false; } }

  detected = $derived.by<Detected[]>(() => {
    const out: Detected[] = [];
    for (const p of this.projects) {
      if (p.node?.scripts) { const pm = p.node.package_manager ?? 'npm'; for (const s of p.node.scripts) out.push({ key: `${p.dir}|node|${s.name}`, label: s.name, category: cat(s.name), program: pm, args: ['run', s.name], cwd: p.dir, shown: `${pm} run ${s.name}`, kind: `${pm} script` }); }
      if (p.rust) for (const [l, args, c] of [['cargo check', ['check', '--workspace'], 'validate'], ['cargo test', ['test', '--workspace'], 'test'], ['cargo build', ['build'], 'build'], ['cargo clippy', ['clippy', '--workspace'], 'lint'], ['cargo fmt --check', ['fmt', '--all', '--', '--check'], 'lint']] as [string, string[], Detected['category']][]) out.push({ key: `${p.dir}|rust|${l}`, label: l, category: c, program: 'cargo', args, cwd: p.dir, shown: `cargo ${args.join(' ')}`, kind: 'Cargo' });
      if (p.python) { if (p.python.pytest) out.push({ key: `${p.dir}|py|pytest`, label: 'pytest', category: 'test', program: 'python', args: ['-m', 'pytest'], cwd: p.dir, shown: 'python -m pytest', kind: 'Python' }); else if (p.python.has_tests) out.push({ key: `${p.dir}|py|unittest`, label: 'unittest', category: 'test', program: 'python', args: ['-m', 'unittest', 'discover'], cwd: p.dir, shown: 'python -m unittest discover', kind: 'Python' }); }
    }
    return out;
  });

  private wait(runId: string) { return new Promise<void>((res) => { const t = setInterval(() => { if (!tools.runs[runId]?.running) { clearInterval(t); res(); } }, 150); }); }
  async runDef(key: string, label: string, d: { program?: string; args?: string[]; command?: string; shell?: string; cwd?: string; modifies?: boolean; confirmed?: boolean; timeout_secs?: number; env?: Record<string, string> }): Promise<boolean> {
    const id = await tools.runTask({ label, ...d }); if (!id) { this.results[key] = { ok: false, at: Date.now(), exit: null, runId: '' }; return false; }
    await this.wait(id); const r = tools.runs[id]; const ok = !!r && r.exit_code === 0 && !r.cancelled && !r.timed_out;
    this.results[key] = { ok, at: Date.now(), exit: r?.exit_code ?? null, runId: id }; return ok;
  }
  runDetected(d: Detected) { return this.runDef(d.key, `${d.label}${d.cwd ? ` (${d.cwd})` : ''}`, { program: d.program, args: d.args, cwd: d.cwd }); }
  runTaskDef(t: TaskDef, confirmed = false) { return this.runDef(`task|${t.id}`, t.name, { ...t, confirmed }); }
  async runSequence(seq: SeqDef, confirmed: Set<string>) {
    if (this.seqRun?.running) return; this.abort = false;
    this.seqRun = { seqId: seq.id, states: Object.fromEntries(seq.steps.map((s, i) => [`${i}:${s}`, 'pending' as StepState])), running: true, cancelled: false };
    const states = this.seqRun.states; // the reactive proxy, so every update below re-renders
    let failed = false;
    for (let i = 0; i < seq.steps.length; i++) {
      const k = `${i}:${seq.steps[i]}`; const t = this.tasks.find((x) => x.id === seq.steps[i]);
      if (this.abort || (failed && seq.stop_on_failure) || !t) { states[k] = this.abort ? 'cancelled' : 'skipped'; continue; }
      states[k] = 'running'; const ok = await this.runTaskDef(t, confirmed.has(t.id)); const last = this.results[`task|${t.id}`];
      states[k] = this.abort ? 'cancelled' : ok ? 'passed' : last && tools.runs[last.runId]?.cancelled ? 'cancelled' : 'failed'; if (!ok) failed = true;
    }
    if (this.seqRun) this.seqRun.running = false;
  }
  cancelSequence() { this.abort = true; if (this.seqRun) this.seqRun.cancelled = true; const cur = tools.runList.find((r) => r.running && r.kind === 'task'); if (cur) void tools.cancel(cur.id); }
}
export const dev = new DevTasks();
