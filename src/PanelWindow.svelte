<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from './lib/stores/app.svelte';
  import { tools } from './lib/stores/tools.svelte';
  import TerminalPanel from './lib/tools/TerminalPanel.svelte';
  import OutputPanel from './lib/tools/OutputPanel.svelte';
  import ProblemsPanel from './lib/tools/ProblemsPanel.svelte';
  import ContextMenu from './lib/components/ContextMenu.svelte';
  let { panel, repo }: { panel: string; repo: string } = $props();
  let ready = $state(false);
  // A detached panel is another window onto the same running service: it adopts the sessions and tasks that already exist.
  onMount(async () => { await app.boot(); const m = app.mappings.find((x) => x.id === repo); if (m) app.activeId = m.id; await tools.init(); ready = true; });
</script>
<main class="pw" data-panel-window={panel}>
  {#if ready}
    {#if panel === 'terminal'}<TerminalPanel />{:else if panel === 'output'}<OutputPanel />{:else}<ProblemsPanel />{/if}
  {:else}<p class="muted">Connecting to the running session…</p>{/if}
</main>
<ContextMenu />
<style>
  .pw { position: fixed; inset: 0; display: flex; background: var(--bg-card, #0d1b2b); color: var(--text, #dbe6f2); } .pw > :global(*) { flex: 1; min-width: 0; } .muted { padding: 16px; }
</style>
