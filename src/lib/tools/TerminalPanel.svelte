<script lang="ts">
  import { tick, onMount } from 'svelte';
  import { RotateCcw, Square, TerminalSquare } from '@lucide/svelte';
  import { tools } from '../stores/tools.svelte';
  import { app } from '../stores/app.svelte';
  const id = $derived(app.activeId ? tools.terminals[app.activeId] ?? null : null);
  const run = $derived(id ? tools.runs[id] : null);
  let line = $state(''); let hi = $state(-1); let box: HTMLDivElement; let input: HTMLInputElement;
  onMount(() => { void tools.init(); });
  $effect(() => { run?.segs.length; void tick().then(() => box && (box.scrollTop = box.scrollHeight)); });
  async function submit() { let t = id; if (!t || !run?.running) t = await tools.openTerminal(); if (!t) return; const l = line; line = ''; hi = -1; await tools.send(t, l); input?.focus(); }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter') { e.preventDefault(); void submit(); }
    else if (e.key === 'ArrowUp' && tools.history.length) { e.preventDefault(); hi = hi < 0 ? tools.history.length - 1 : Math.max(0, hi - 1); line = tools.history[hi]; }
    else if (e.key === 'ArrowDown' && hi >= 0) { e.preventDefault(); hi = hi + 1; if (hi >= tools.history.length) { hi = -1; line = ''; } else line = tools.history[hi]; }
    else if (e.key === 'c' && e.ctrlKey && run?.running && !window.getSelection()?.toString()) { e.preventDefault(); void tools.cancel(run.id); }
  }
</script>
<div class="tp">
  <div class="bar">
    <label class="muted" for="shsel">Shell</label>
    <select id="shsel" class="field small" bind:value={tools.shell} disabled={!!run?.running} title="Choose before starting a session">{#each tools.shells as s (s.id)}<option value={s.id}>{s.label}</option>{/each}</select>
    <span class="muted">{run ? (run.running ? 'Session running' : 'Session ended') : 'No session yet'}</span><span class="grow"></span>
    <button class="btn small" onclick={() => tools.openTerminal(true)}><RotateCcw size={14} /> {run ? 'New session' : 'Start session'}</button>
    <button class="btn small" disabled={!run?.running} title="Stop the shell and anything it started" onclick={() => run && tools.cancel(run.id)}><Square size={14} /> Stop</button>
  </div>
  <div class="out selectable" bind:this={box} role="log" aria-label="Terminal output" onclick={() => { if (!window.getSelection()?.toString()) input?.focus(); }}>
    {#if !run}<div class="muted pad"><TerminalSquare size={16} /> Type a command below and press Enter to start a session in this repository's folder. Nothing runs until you do. This terminal is line based: programs that take over the screen (editors, pagers) are not supported yet.</div>
    {:else}<pre>{#each run.segs as g}<span class={g.s}>{g.t}</span>{/each}</pre>{/if}
  </div>
  <div class="in"><span class="pr">&gt;</span><input bind:this={input} class="cmd" aria-label="Terminal command" placeholder="Type a command" spellcheck="false" autocomplete="off" bind:value={line} onkeydown={key} /></div>
</div>
<style>
  .tp { display: flex; flex-direction: column; flex: 1; min-height: 0; } .bar { display: flex; gap: 8px; align-items: center; padding: 6px 8px; border-bottom: 1px solid var(--border); }
  .out { flex: 1; overflow: auto; background: #07101b; } pre { margin: 0; padding: 8px 12px; font: 13px/1.45 'Cascadia Code', Consolas, monospace; white-space: pre-wrap; word-break: break-word; } .stderr { color: #ffb4a8; } .meta { color: #7fb4e8; } .in { color: #9ee493; } .pad { padding: 14px; }
  .in { display: flex; align-items: center; gap: 8px; padding: 6px 10px; border-top: 1px solid var(--border); background: #07101b; } .pr { color: #9ee493; font-family: Consolas, monospace; } .cmd { flex: 1; background: none; border: none; color: #e8f1fa; font: 13.5px Consolas, monospace; outline: none; }
</style>
