<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, X, Square, Columns2, Search, TerminalSquare } from '@lucide/svelte';
  import { tools } from '../stores/tools.svelte';
  import { terms } from '../stores/terminals.svelte';
  import { app } from '../stores/app.svelte';
  import { layout } from '../stores/layout.svelte';
  import { ctx } from '../stores/contextmenu.svelte';
  import XTerm from './XTerm.svelte';
  const repo = $derived(app.activeId);
  const list = $derived(terms.forRepo(repo));
  const activeId = $derived(repo ? (list.find((s) => s.id === terms.active[repo])?.id ?? list[0]?.id) : undefined);
  const secondId = $derived(repo && terms.split[repo] && list.some((s) => s.id === terms.split[repo]) && terms.split[repo] !== activeId ? terms.split[repo] : undefined);
  const shown = $derived([activeId, secondId].filter((x): x is string => !!x));
  let refs = $state<Record<string, { api: { copy(): boolean; hasSelection(): boolean; paste(): Promise<void>; selectAll(): void; clear(): void; focus(): void; find(q: string, n?: boolean): boolean } }>>({});
  let focusId = $state<string | undefined>(undefined); let findOpen = $state(false); let q = $state('');
  onMount(() => { void tools.init(); void terms.init(); });
  const meta = (id: string) => list.find((s) => s.id === id);
  async function toggleSplit() {
    if (!repo) return;
    if (secondId) { terms.split[repo] = undefined; return; }
    const keep = activeId; const other = list.find((s) => s.id !== keep && !s.exited); if (other) { terms.split[repo] = other.id; return; }
    const id = await terms.start(); if (id && keep) { terms.active[repo] = keep; terms.split[repo] = id; }
  }
  function menu(e: MouseEvent, id: string) {
    const r = refs[id]?.api; const m = meta(id); const has = !!r?.hasSelection();
    ctx.open(e, [
      { label: 'Copy', hint: 'Ctrl+Shift+C', disabled: !has, onclick: () => r?.copy() },
      { label: 'Paste', hint: 'Ctrl+V', onclick: () => r?.paste() },
      { label: 'Select All', onclick: () => r?.selectAll() },
      { divider: true },
      { label: 'Find…', onclick: () => { findOpen = true; } },
      { label: 'Clear', onclick: () => r?.clear() },
      { divider: true },
      { label: 'New Terminal', onclick: () => void terms.start() },
      { label: secondId ? 'Close Split' : 'Split Terminal', onclick: () => void toggleSplit() },
      { label: 'Stop Session', disabled: !m || m.exited, onclick: () => void terms.kill(id) },
      { label: 'Close Session', onclick: () => void terms.close(id) },
      { divider: true },
      { label: 'Hide Panel', onclick: () => { layout.data.tools.terminal.mode = 'hidden'; layout.touch(); } },
    ], 'Terminal actions');
  }
</script>
<div class="tp">
  <div class="bar">
    <div class="tabs" role="tablist" aria-label="Terminal sessions">
      {#each list as s (s.id)}
        <div class="tab" class:on={s.id === activeId || s.id === secondId} role="tab" aria-selected={s.id === activeId} tabindex="0" onclick={() => { if (repo) terms.active[repo] = s.id; }} onkeydown={(e) => { if (e.key === 'Enter' && repo) terms.active[repo] = s.id; }}>
          <TerminalSquare size={13} /> {s.label}{s.cwd ? ` · ${s.cwd}` : ''}{#if s.exited}<span class="muted"> (ended)</span>{/if}
          <button class="x" aria-label="Close {s.label} session" title="Close this session" onclick={(e) => { e.stopPropagation(); void terms.close(s.id); }}><X size={12} /></button>
        </div>
      {/each}
    </div>
    <span class="grow"></span>
    <select class="field small" aria-label="Shell for new terminals" bind:value={tools.shell} title="Shell used by New terminal">{#each tools.shells as s (s.id)}<option value={s.id}>{s.label}</option>{/each}</select>
    <button class="btn small" aria-label="New terminal" onclick={() => terms.start()}><Plus size={14} /> New</button>
    <button class="btn small" aria-label="Split terminal" aria-pressed={!!secondId} onclick={toggleSplit}><Columns2 size={14} /> Split</button>
    <button class="btn small" aria-label="Find in terminal" onclick={() => (findOpen = !findOpen)}><Search size={14} /></button>
    <button class="btn small" aria-label="Stop session" disabled={!activeId || !!meta(activeId)?.exited} title="Ends the shell and everything it started" onclick={() => activeId && terms.kill(activeId)}><Square size={14} /> Stop</button>
  </div>
  {#if findOpen}<div class="find"><input class="field small" aria-label="Find in terminal output" placeholder="Find in output" bind:value={q} onkeydown={(e) => { if (e.key === 'Enter' && focusId) refs[focusId]?.api.find(q, !e.shiftKey); if (e.key === 'Escape') findOpen = false; }} /><button class="btn small" onclick={() => focusId && refs[focusId]?.api.find(q, false)}>Previous</button><button class="btn small" onclick={() => focusId && refs[focusId]?.api.find(q, true)}>Next</button></div>{/if}
  <div class="area">
    {#if !list.length}
      <div class="empty"><TerminalSquare size={22} /><b>No terminal session</b><span class="muted">A terminal starts only when you ask. It opens in this repository's folder with the shell you choose; it is a real interactive terminal (colors, editors, prompts, Ctrl+C).</span>
        <button class="btn primary" onclick={() => terms.start()}><Plus size={14} /> Start terminal</button></div>
    {:else}
      {#each shown as id (id)}
        <div class="pane" class:foc={id === focusId} onfocusin={() => (focusId = id)}>
          <XTerm bind:this={refs[id]} {id} focused={id === (focusId ?? activeId)} oncontext={(e) => menu(e, id)} />
        </div>
      {/each}
    {/if}
  </div>
</div>
<style>
  .tp { display: flex; flex-direction: column; flex: 1; min-height: 0; min-width: 0; } .bar { display: flex; gap: 6px; align-items: center; padding: 4px 8px; border-bottom: 1px solid var(--border); }
  .tabs { display: flex; gap: 2px; overflow-x: auto; } .tab { display: flex; gap: 6px; align-items: center; padding: 3px 8px; border: 1px solid transparent; border-radius: 5px; font-size: 12.5px; white-space: nowrap; cursor: pointer; } .tab.on { background: var(--bg-hover); border-color: var(--border-strong); }
  .x { background: none; border: none; color: inherit; display: grid; place-items: center; padding: 1px; border-radius: 3px; } .x:hover { background: #ffffff22; }
  .area { flex: 1; display: flex; min-height: 0; background: #07101b; } .pane { flex: 1; min-width: 0; display: flex; } .pane + .pane { border-left: 1px solid var(--border-strong); }
  .empty { margin: auto; display: flex; flex-direction: column; gap: 8px; align-items: center; text-align: center; max-width: 520px; padding: 20px; } .find { display: flex; gap: 6px; padding: 4px 8px; border-bottom: 1px solid var(--border); }
</style>
