<script lang="ts">
  import { CircleAlert, TriangleAlert, Info } from '@lucide/svelte';
  import { tools } from '../stores/tools.svelte';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import { layout } from '../stores/layout.svelte';
  import { ctx } from '../stores/contextmenu.svelte';
  let filter = $state<'all' | 'error' | 'warning'>('all');
  const list = $derived(tools.problems.filter((p) => filter === 'all' || p.severity === filter));
  async function open(p: { path: string; line: number; col: number }) { app.go('files'); await files.open(p.path); void layout; }
  type P = (typeof tools.problems)[number];
  function menu(e: MouseEvent, p: P) {
    ctx.open(e, [
      { label: 'Go to Problem', onclick: () => open(p) },
      { label: 'Copy Message', onclick: () => void navigator.clipboard?.writeText(p.message) },
      { label: 'Copy Location', onclick: () => void navigator.clipboard?.writeText(`${p.path}:${p.line}:${p.col}`) },
      { label: 'Copy Problem (message and location)', onclick: () => void navigator.clipboard?.writeText(`${p.path}:${p.line}:${p.col} ${p.severity}: ${p.message}`) },
      { divider: true },
      { label: 'Quick Fix', disabled: true, hint: 'needs a language server' },
      { label: 'Show Only Errors', onclick: () => (filter = 'error') }, { label: 'Show All', onclick: () => (filter = 'all') },
    ], 'Problem actions');
  }
</script>
<div class="pp">
  <div class="bar"><div class="seg" role="group" aria-label="Filter problems"><button class:on={filter === 'all'} onclick={() => (filter = 'all')}>All ({tools.problems.length})</button><button class:on={filter === 'error'} onclick={() => (filter = 'error')}>Errors ({tools.problems.filter((p) => p.severity === 'error').length})</button><button class:on={filter === 'warning'} onclick={() => (filter = 'warning')}>Warnings ({tools.problems.filter((p) => p.severity === 'warning').length})</button></div></div>
  <div class="list" role="list">
    {#each list as p}<button class="pr" role="listitem" oncontextmenu={(e) => menu(e, p)} onclick={() => open(p)} title="Open {p.path}">{#if p.severity === 'error'}<CircleAlert size={15} class="e" />{:else if p.severity === 'warning'}<TriangleAlert size={15} class="w" />{:else}<Info size={15} />{/if}<span class="msg">{p.message}</span><span class="loc">{p.path}:{p.line}:{p.col}{p.code ? ` · ${p.code}` : ''} · {p.source}</span></button>{/each}
    {#if !list.length}<div class="muted pad">{tools.runList.some((r) => r.kind === 'task') ? 'No problems were found in the output of the tasks you ran.' : 'No tasks have been run yet. Problems are read from task output (type checks, builds, tests); no language server is running, so an empty list does not mean the code is error-free.'}</div>{/if}
  </div>
</div>
<style>
  .pp { display: flex; flex-direction: column; flex: 1; min-height: 0; } .bar { padding: 6px 8px; border-bottom: 1px solid var(--border); } .list { overflow: auto; flex: 1; } .pad { padding: 14px; }
  .seg { display: inline-flex; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; } .seg button { background: none; border: none; color: inherit; padding: 4px 10px; } .seg button.on { background: #1d7fd0; color: #fff; }
  .pr { display: flex; gap: 8px; align-items: center; width: 100%; text-align: left; background: none; border: none; border-bottom: 1px solid var(--border); color: inherit; padding: 6px 12px; } .pr:hover { background: var(--bg-hover); } .msg { flex: 1; } .loc { color: var(--text-dim, #9fb1c3); font-size: 12.5px; }
  :global(.e) { color: #e0626b; } :global(.w) { color: #e6b450; }
</style>
