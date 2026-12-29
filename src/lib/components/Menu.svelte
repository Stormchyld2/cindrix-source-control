<script lang="ts">
  import type { Snippet } from 'svelte';
  export interface Item { label: string; onclick: () => void; danger?: boolean; disabled?: boolean; divider?: boolean; hint?: string }
  let { items, trigger, align = 'right', label = 'More actions' }: { items: Item[]; trigger: Snippet; align?: 'left' | 'right'; label?: string } = $props();
  let open = $state(false);
  let root: HTMLDivElement;
  function outside(e: MouseEvent) { if (open && root && !root.contains(e.target as Node)) open = false; }
</script>
<svelte:window onmousedown={outside} onkeydown={(e) => { if (e.key === 'Escape') open = false; }} />
<div class="menu" bind:this={root}>
  <button class="trig" aria-haspopup="menu" aria-expanded={open} aria-label={label} onclick={(e) => { e.stopPropagation(); open = !open; }}>{@render trigger()}</button>
  {#if open}
    <div class="pop" class:left={align === 'left'} role="menu">
      {#each items as it}
        {#if it.divider}<hr />{:else}
          <button role="menuitem" class:danger={it.danger} disabled={it.disabled} onclick={() => { open = false; it.onclick(); }}>{it.label}{#if it.hint}<span class="faint">{it.hint}</span>{/if}</button>
        {/if}
      {/each}
    </div>
  {/if}
</div>
<style>
  .menu { position: relative; display: inline-flex; }
  .trig { background: none; border: none; padding: 0; display: inline-flex; color: inherit; }
  .pop { position: absolute; top: calc(100% + 6px); right: 0; z-index: 60; min-width: 220px; background: var(--bg-panel-2); border: 1px solid var(--border-strong); border-radius: 10px; box-shadow: var(--shadow-pop); padding: 6px; display: flex; flex-direction: column; }
  .pop.left { right: auto; left: 0; }
  .pop button { background: none; border: none; text-align: left; padding: 8px 12px; border-radius: 6px; display: flex; justify-content: space-between; gap: 16px; color: var(--text); }
  .pop button:hover:not(:disabled) { background: var(--bg-hover); }
  .pop button:disabled { opacity: 0.45; cursor: not-allowed; }
  .pop button.danger { color: #ff8d92; }
  hr { border: none; border-top: 1px solid var(--border); margin: 4px 0; width: 100%; }
</style>
