<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Square, Plus, Pencil, Trash2, ArrowUp, ArrowDown, ListChecks, Save, CircleCheck, CircleX, Circle, Loader } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { dev, type Detected, type StepState } from '../stores/devtasks.svelte';
  import { tools } from '../stores/tools.svelte';
  import { api } from '../api';
  import type { TaskDef, SeqDef, ToolchainReport } from '../types';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  let dirSel = $state('*'); let edit = $state<TaskDef | null>(null); let editIsNew = $state(false); let seqEdit = $state<SeqDef | null>(null); let confirmRun = $state<null | { title: string; lines: string[]; go: () => void }>(null);
  let tc = $state<ToolchainReport | null>(null);
  onMount(() => { void dev.load(); if (!dev.scanned) void dev.scan(); const r = app.activeId; if (r) api.env.toolchain(r).then((x) => (tc = x)).catch(() => {}); });
  const blocking = $derived(tc ? tc.tools.filter((t) => tc!.blocking.includes(t.id)) : []);
  const dirs = $derived([...new Set(dev.projects.map((p) => p.dir))]);
  const shown = $derived(dev.detected.filter((d) => dirSel === '*' || d.cwd === dirSel));
  const CATS: Record<string, string> = { validate: 'Validation', test: 'Testing', build: 'Build', lint: 'Lint & format', other: 'Other scripts' };
  const running = $derived(tools.runningCount > 0);
  const mark = (k: string) => dev.results[k];
  const uid = () => Math.random().toString(36).slice(2, 10);
  function newTask(from?: Detected) { editIsNew = true; edit = from ? { id: uid(), name: `${from.label}${from.cwd ? ` (${from.cwd})` : ''}`, program: from.program, args: [...from.args], cwd: from.cwd } : { id: uid(), name: '', command: '', shell: tools.shell || 'powershell', cwd: '', modifies: false }; }
  const mode = (t: TaskDef) => (t.program ? 'program' : 'shell');
  async function saveTask() {
    const t = edit!; const cleaned: TaskDef = { id: t.id, name: t.name.trim(), cwd: (t.cwd ?? '').trim() || undefined, modifies: !!t.modifies, timeout_secs: t.timeout_secs || undefined, ...(t.program ? { program: t.program.trim(), args: (t.args ?? []) } : { command: (t.command ?? '').trim(), shell: t.shell }) };
    const before = [...dev.tasks]; const i = dev.tasks.findIndex((x) => x.id === t.id); if (i >= 0) dev.tasks[i] = cleaned; else dev.tasks.push(cleaned);
    if (await dev.save()) edit = null; else dev.tasks = before;
  }
  async function delTask(t: TaskDef) { const before = [...dev.tasks], bs = [...dev.sequences]; dev.tasks = dev.tasks.filter((x) => x.id !== t.id); dev.sequences = dev.sequences.map((s) => ({ ...s, steps: s.steps.filter((x) => x !== t.id) })); if (!(await dev.save())) { dev.tasks = before; dev.sequences = bs; } }
  function runTask(t: TaskDef) { if (t.modifies) confirmRun = { title: `Run “${t.name}”?`, lines: [t.program ? `${t.program} ${(t.args ?? []).join(' ')}` : t.command ?? ''], go: () => void dev.runTaskDef(t, true) }; else void dev.runTaskDef(t); }
  function runSeq(s: SeqDef) {
    const mods = s.steps.map((id) => dev.tasks.find((t) => t.id === id)).filter((t): t is TaskDef => !!t && !!t.modifies);
    const go = () => void dev.runSequence(s, new Set(mods.map((m) => m.id)));
    if (mods.length) confirmRun = { title: `Run “${s.name}”?`, lines: mods.map((m) => `${m.name}: ${m.program ? `${m.program} ${(m.args ?? []).join(' ')}` : m.command}`), go }; else go();
  }
  function newSeq() { seqEdit = { id: uid(), name: '', steps: [], stop_on_failure: true }; }
  function preRelease() {
    const want: Detected['category'][] = ['validate', 'lint', 'test', 'build']; const picks = want.flatMap((c) => dev.detected.filter((d) => d.category === c && d.kind !== 'Cargo' || (c !== 'lint' && d.category === c && d.kind === 'Cargo' && d.label !== 'cargo clippy' )));
    if (!picks.length) { app.toast('info', 'No scripts were detected to build a sequence from', 'Add tasks yourself, then group them into a sequence.'); return; }
    const ids: string[] = []; for (const d of picks) { let t = dev.tasks.find((x) => x.program === d.program && JSON.stringify(x.args) === JSON.stringify(d.args) && (x.cwd ?? '') === d.cwd); if (!t) { t = { id: uid(), name: `${d.label}${d.cwd ? ` (${d.cwd})` : ''}`, program: d.program, args: [...d.args], cwd: d.cwd || undefined }; dev.tasks.push(t); } ids.push(t.id); }
    seqEdit = { id: uid(), name: 'Pre-release validation', steps: ids, stop_on_failure: true };
  }
  async function saveSeq() { const s = seqEdit!; if (!s.name.trim()) return; const before = [...dev.sequences], bt = [...dev.tasks]; const i = dev.sequences.findIndex((x) => x.id === s.id); const clean = { ...s, name: s.name.trim() }; if (i >= 0) dev.sequences[i] = clean; else dev.sequences.push(clean); if (await dev.save()) seqEdit = null; else { dev.sequences = before; dev.tasks = bt; } }
  async function delSeq(s: SeqDef) { const b = [...dev.sequences]; dev.sequences = dev.sequences.filter((x) => x.id !== s.id); if (!(await dev.save())) dev.sequences = b; }
  const move = (arr: string[], i: number, d: number) => { const j = i + d; if (j < 0 || j >= arr.length) return; [arr[i], arr[j]] = [arr[j], arr[i]]; };
  const stateIcon = (s: StepState) => s;
  const taskName = (id: string) => dev.tasks.find((t) => t.id === id)?.name ?? 'Removed task';
</script>
<div class="ct">
  <div class="top"><div><h2>Code Testing</h2><p class="muted">Run this project's own checks, tests and builds. Scripts are read from your manifests; nothing runs until you press Run. Output goes to the Output panel.</p></div>
    <div class="row"><label for="wd" class="muted">Working directory</label><select id="wd" class="field" bind:value={dirSel}><option value="*">All detected projects</option>{#each dirs as d}<option value={d}>{d || 'Repository root'}</option>{/each}</select></div></div>
  {#if dev.warning}<div class="banner warn">{dev.warning}</div>{/if}
  {#if blocking.length}<div class="banner warn" role="status" aria-label="Missing prerequisites"><div class="grow"><b>Some prerequisites are not ready:</b> {blocking.map((t) => `${t.label} (${t.state.replace(/_/g, ' ')})`).join(', ')}. Tasks that need them will fail until they are fixed.</div><button class="btn small" onclick={() => app.go('environment')}>Open Environment</button></div>{/if}

  <section class="card pad"><h3>Detected scripts</h3>
    {#if !shown.length}<div class="muted">{dev.scanned ? 'No package.json scripts, Cargo project or Python tests were detected here. You can still add your own tasks below.' : 'Scanning…'}</div>{/if}
    {#each Object.keys(CATS) as c}{@const items = shown.filter((d) => d.category === c)}{#if items.length}
      <div class="cat">{CATS[c]}</div>
      {#each items as d (d.key)}{@const r = mark(d.key)}<div class="item"><div class="grow"><b>{d.label}</b>{#if d.cwd}<span class="muted"> · {d.cwd}</span>{/if}<div class="muted code">{d.shown}</div></div>
        {#if r}<span class={r.ok ? 'okc' : 'badc'}>{r.ok ? 'Passed' : r.exit == null ? 'Could not start' : `Failed (exit ${r.exit})`}</span>{/if}
        <button class="btn small" onclick={() => dev.runDetected(d)}><Play size={14} /> Run</button><button class="btn small icon" title="Save as a task" aria-label="Save {d.label} as a task" onclick={() => newTask(d)}><Save size={14} /></button></div>{/each}
    {/if}{/each}
  </section>

  <section class="card pad"><div class="row"><h3>My tasks</h3><span class="grow"></span><button class="btn small" onclick={() => newTask()}><Plus size={14} /> New task</button></div>
    {#if !dev.tasks.length}<div class="muted">No tasks yet. A task is a saved command with its folder and shell. Tasks are stored with the app, not in your repository.</div>{/if}
    {#each dev.tasks as t (t.id)}{@const r = mark(`task|${t.id}`)}<div class="item"><div class="grow"><b>{t.name}</b>{#if t.modifies}<span class="chip warnc">changes files · asks first</span>{/if}<div class="muted code">{t.program ? `${t.program} ${(t.args ?? []).join(' ')}` : `${t.shell}: ${t.command}`}{t.cwd ? `   (in ${t.cwd})` : ''}</div></div>
      {#if r}<span class={r.ok ? 'okc' : 'badc'}>{r.ok ? 'Passed' : 'Failed'}</span>{/if}
      <button class="btn small" onclick={() => runTask(t)}><Play size={14} /> Run</button><button class="btn small icon" aria-label="Edit {t.name}" onclick={() => { editIsNew = false; edit = { ...t, args: [...(t.args ?? [])] }; }}><Pencil size={14} /></button><button class="btn small icon" aria-label="Delete {t.name}" onclick={() => delTask(t)}><Trash2 size={14} /></button></div>{/each}
  </section>

  <section class="card pad"><div class="row"><h3>Sequences</h3><span class="grow"></span><button class="btn small" onclick={preRelease} title="Builds an editable sequence from the validation, test and build scripts found in this repository"><ListChecks size={14} /> Pre-release validation…</button><button class="btn small" onclick={newSeq}><Plus size={14} /> New sequence</button></div>
    {#if !dev.sequences.length}<div class="muted">A sequence runs your tasks in order and can stop at the first failure. Use “Pre-release validation…” to start from what was detected, then edit it.</div>{/if}
    {#each dev.sequences as s (s.id)}<div class="seq"><div class="item"><div class="grow"><b>{s.name}</b><div class="muted">{s.steps.length} step{s.steps.length === 1 ? '' : 's'} · {s.stop_on_failure ? 'stops at the first failure' : 'runs every step'}</div></div>
        {#if dev.seqRun?.seqId === s.id && dev.seqRun.running}<button class="btn small" onclick={() => dev.cancelSequence()}><Square size={14} /> Cancel</button>{:else}<button class="btn small primary" disabled={running || !s.steps.length} onclick={() => runSeq(s)}><Play size={14} /> Run sequence</button>{/if}
        <button class="btn small icon" aria-label="Edit {s.name}" onclick={() => (seqEdit = { ...s, steps: [...s.steps] })}><Pencil size={14} /></button><button class="btn small icon" aria-label="Delete {s.name}" onclick={() => delSeq(s)}><Trash2 size={14} /></button></div>
      {#if dev.seqRun?.seqId === s.id}<ol class="steps" aria-label="Sequence progress">{#each s.steps as id, i}{@const st = dev.seqRun.states[`${i}:${id}`] ?? 'pending'}<li class={st}>{#if st === 'passed'}<CircleCheck size={15} />{:else if st === 'failed'}<CircleX size={15} />{:else if st === 'running'}<Loader size={15} />{:else}<Circle size={15} />{/if} {taskName(id)} <span class="muted">— {stateIcon(st)}</span></li>{/each}</ol>
        {#if !dev.seqRun.running}<div class="sum">{Object.values(dev.seqRun.states).every((x) => x === 'passed') ? 'All steps passed.' : `${Object.values(dev.seqRun.states).filter((x) => x === 'passed').length} of ${s.steps.length} steps passed.`}</div>{/if}{/if}</div>{/each}
  </section>
</div>

{#if edit}
  <Dialog title={editIsNew ? 'New task' : 'Edit task'} onclose={() => (edit = null)} width={620}>
    <div class="form"><label class="label" for="tn">Name</label><input id="tn" class="field" bind:value={edit.name} />
      <label class="label" for="tm">Runs as</label><select id="tm" class="field" value={mode(edit)} onchange={(e) => { if (e.currentTarget.value === 'program') { edit!.program = edit!.program || ''; edit!.args ??= []; } else { edit!.program = undefined; edit!.shell ??= tools.shell || 'powershell'; edit!.command ??= ''; } }}><option value="program">A program with arguments (no shell)</option><option value="shell">A shell command line</option></select>
      {#if edit.program !== undefined}<label class="label" for="tp">Program</label><input id="tp" class="field" bind:value={edit.program} placeholder="pnpm" /><label class="label" for="ta">Arguments (one per line)</label><textarea id="ta" class="field" rows="3" value={(edit.args ?? []).join('\n')} oninput={(e) => (edit!.args = e.currentTarget.value.split('\n').filter((x) => x.trim()))}></textarea>
      {:else}<label class="label" for="ts">Shell</label><select id="ts" class="field" bind:value={edit.shell}>{#each tools.shells as s}<option value={s.id}>{s.label}</option>{/each}</select><label class="label" for="tc">Command</label><textarea id="tc" class="field mono" rows="3" bind:value={edit.command}></textarea>{/if}
      <label class="label" for="tw">Working folder (inside the repository, blank for the root)</label><input id="tw" class="field" bind:value={edit.cwd} />
      <label class="row"><input type="checkbox" bind:checked={edit.modifies} /> This task changes files or installs software (ask me before each run)</label>
      <label class="label" for="tt">Time limit in seconds (optional)</label><input id="tt" type="number" min="1" class="field" value={edit.timeout_secs ?? ''} oninput={(e) => (edit!.timeout_secs = e.currentTarget.value ? +e.currentTarget.value : undefined)} /></div>
    {#snippet footer()}<button class="btn" onclick={() => (edit = null)}>Cancel</button><button class="btn primary" disabled={!edit?.name.trim() || (edit?.program !== undefined ? !edit.program.trim() : !edit?.command?.trim())} onclick={saveTask}>Save task</button>{/snippet}
  </Dialog>
{/if}
{#if seqEdit}
  <Dialog title="Sequence" onclose={() => (seqEdit = null)} width={620}>
    <div class="form"><label class="label" for="sn">Name</label><input id="sn" class="field" bind:value={seqEdit.name} />
      <div class="label">Steps, in order</div>
      {#each seqEdit.steps as id, i (i + id)}<div class="item"><span class="grow">{i + 1}. {taskName(id)}</span><button class="btn small icon" aria-label="Move up" disabled={i === 0} onclick={() => move(seqEdit!.steps, i, -1)}><ArrowUp size={14} /></button><button class="btn small icon" aria-label="Move down" disabled={i === seqEdit.steps.length - 1} onclick={() => move(seqEdit!.steps, i, 1)}><ArrowDown size={14} /></button><button class="btn small icon" aria-label="Remove step" onclick={() => seqEdit!.steps.splice(i, 1)}><Trash2 size={14} /></button></div>{/each}
      <select class="field" aria-label="Add a step" onchange={(e) => { if (e.currentTarget.value) seqEdit!.steps.push(e.currentTarget.value); e.currentTarget.value = ''; }}><option value="">Add a task as the next step…</option>{#each dev.tasks as t}<option value={t.id}>{t.name}</option>{/each}</select>
      <label class="row"><input type="checkbox" bind:checked={seqEdit.stop_on_failure} /> Stop at the first failing step</label></div>
    {#snippet footer()}<button class="btn" onclick={() => (seqEdit = null)}>Cancel</button><button class="btn primary" disabled={!seqEdit?.name.trim()} onclick={saveSeq}>Save sequence</button>{/snippet}
  </Dialog>
{/if}
{#if confirmRun}
  <ConfirmDialog title={confirmRun.title} confirmLabel="Run" danger={false} onconfirm={() => { const g = confirmRun!.go; confirmRun = null; g(); }} oncancel={() => (confirmRun = null)}>
    <p>These commands can change files or install software:</p>{#each confirmRun.lines as l}<p><code class="cmd">{l}</code></p>{/each}
  </ConfirmDialog>
{/if}
<style>
  .ct { display: flex; flex-direction: column; gap: 14px; padding: 18px 20px; overflow: auto; } .top { display: flex; justify-content: space-between; gap: 16px; align-items: flex-start; } .row { display: flex; gap: 10px; align-items: center; } h2, h3 { margin: 0; } .pad { padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  .cat { margin-top: 6px; color: var(--text-dim, #9fb1c3); font-size: 12.5px; text-transform: uppercase; letter-spacing: .05em; } .item { display: flex; gap: 8px; align-items: center; padding: 6px 0; border-top: 1px solid var(--border); } .code { font-family: Consolas, monospace; font-size: 12.5px; }
  .okc { color: #4ec98a; font-size: 13px; } .badc { color: #e0626b; font-size: 13px; } .chip { margin-left: 8px; border-radius: 10px; padding: 0 8px; font-size: 12px; background: #3a2e12; color: #e6b450; } .form { display: flex; flex-direction: column; gap: 6px; }
  .steps { list-style: none; margin: 4px 0 4px 8px; padding: 0; display: flex; flex-direction: column; gap: 3px; } .steps li { display: flex; gap: 6px; align-items: center; } .steps .passed { color: #4ec98a; } .steps .failed { color: #e0626b; } .steps .running { color: #4db3ff; } .sum { font-weight: 600; margin-left: 8px; }
  .cmd { background: #07101b; padding: 4px 8px; border-radius: 4px; font-family: Consolas, monospace; } .seq { border-top: 1px solid var(--border); } .seq > .item { border-top: none; }
</style>
