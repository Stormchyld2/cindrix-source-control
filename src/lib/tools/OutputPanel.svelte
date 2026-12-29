<script lang="ts">
  import { tick } from 'svelte';
  import { Square, Trash2, Copy } from '@lucide/svelte';
  import { tools } from '../stores/tools.svelte';
  const list = $derived(tools.runList.filter((r) => r.kind === 'task'));
  const run = $derived(tools.outputSel ? tools.runs[tools.outputSel] : null);
  let box: HTMLDivElement; let stick = true;
  $effect(() => { run?.segs.length; if (stick) void tick().then(() => box && (box.scrollTop = box.scrollHeight)); });
  const copy = () => run && navigator.clipboard?.writeText(tools.text(run.id));
</script>
<div class="op">
  <div class="bar">
    <select class="field small" aria-label="Choose a run" value={tools.outputSel ?? ''} onchange={(e) => (tools.outputSel = e.currentTarget.value || null)}>
      {#if !list.length}<option value="">No runs yet</option>{/if}
      {#each list as r (r.id)}<option value={r.id}>{r.label}{r.running ? ' — running' : r.cancelled ? ' — cancelled' : r.exit_code === 0 ? ' — passed' : ` — exit ${r.exit_code}`}</option>{/each}
    </select>
    {#if run}<span class="muted">{run.running ? 'Running' : run.cancelled ? 'Cancelled' : run.exit_code === 0 ? 'Succeeded' : `Failed (exit ${run.exit_code})`} · {(run.elapsed_ms / 1000).toFixed(1)} s</span>{/if}
    <span class="grow"></span>
    <button class="btn small" disabled={!run?.running} onclick={() => run && tools.cancel(run.id)}><Square size={14} /> Cancel</button>
    <button class="btn small icon" aria-label="Copy output" title="Copy output" disabled={!run} onclick={copy}><Copy size={15} /></button>
    <button class="btn small icon" aria-label="Clear finished runs" title="Clear finished runs" onclick={() => tools.clearFinished()}><Trash2 size={15} /></button>
  </div>
  <div class="out selectable" bind:this={box} onscroll={() => (stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 20)} role="log" aria-label="Task output">
    {#if !run}<div class="muted pad">Output from tasks you run (Code Testing, Environment checks) appears here. Nothing runs by itself.</div>
    {:else}{#if run.dropped}<div class="muted">Older output was dropped to keep memory small ({run.dropped} blocks).</div>{/if}<pre>{#each run.segs as g}<span class={g.s}>{g.t}</span>{/each}</pre>{/if}
  </div>
</div>
<style>
  .op { display: flex; flex-direction: column; flex: 1; min-height: 0; } .bar { display: flex; gap: 8px; align-items: center; padding: 6px 8px; border-bottom: 1px solid var(--border); } .bar select { max-width: 360px; }
  .out { flex: 1; overflow: auto; background: #07101b; } pre { margin: 0; padding: 8px 12px; font: 13px/1.45 'Cascadia Code', Consolas, monospace; white-space: pre-wrap; word-break: break-word; } .stderr { color: #ffb4a8; } .meta { color: #7fb4e8; } .in { color: #9ee493; } .pad { padding: 14px; }
</style>
