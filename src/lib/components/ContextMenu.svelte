<script lang="ts">
  import { tick } from 'svelte';
  import { ctx } from '../stores/contextmenu.svelte';
  let el = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });
  $effect(() => {
    if (!ctx.visible) return;
    const x = ctx.x, y = ctx.y;
    pos = { x, y };
    void tick().then(() => {
      if (!el) return;
      const r = el.getBoundingClientRect();
      pos = { x: Math.max(4, Math.min(x, window.innerWidth - r.width - 4)), y: Math.max(4, Math.min(y, window.innerHeight - r.height - 4)) };
      el.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
    });
  });
  function key(e: KeyboardEvent) {
    if (!ctx.visible || !el) return;
    if (e.key === 'Escape') { e.preventDefault(); ctx.close(); return; }
    const btns = [...el.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); btns[(i + 1) % btns.length]?.focus(); }
    if (e.key === 'ArrowUp') { e.preventDefault(); btns[(i - 1 + btns.length) % btns.length]?.focus(); }
    if (e.key === 'Home') { e.preventDefault(); btns[0]?.focus(); }
    if (e.key === 'End') { e.preventDefault(); btns.at(-1)?.focus(); }
  }
  function away(e: MouseEvent) { if (ctx.visible && el && !el.contains(e.target as Node)) ctx.close(); }
  async function run(fn?: () => void | Promise<void>) { ctx.close(); await fn?.(); }
</script>
<svelte:window onkeydown={key} onmousedown={away} onblur={() => ctx.close()} onresize={() => ctx.close()} />
{#if ctx.visible}
  <div class="ctx" bind:this={el} role="menu" aria-label={ctx.label} data-testid="context-menu" style="left:{pos.x}px;top:{pos.y}px" oncontextmenu={(e) => e.preventDefault()}>
    {#each ctx.items as it}
      {#if it.divider}<hr />{:else}
        <button role="menuitem" class:danger={it.danger} disabled={it.disabled} onclick={() => run(it.onclick)}>
          <span class="chk">{it.checked ? '✓' : ''}</span><span class="lbl">{it.label}</span>{#if it.hint}<span class="hint">{it.hint}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}
<style>
  .ctx { position: fixed; z-index: 400; min-width: 230px; max-width: 360px; max-height: calc(100vh - 8px); overflow: auto; background: var(--bg-panel-2); border: 1px solid var(--border-strong); border-radius: 8px; box-shadow: var(--shadow-pop); padding: 5px; display: flex; flex-direction: column; }
  button { background: none; border: none; text-align: left; padding: 6px 10px 6px 6px; border-radius: 5px; display: flex; gap: 6px; align-items: center; color: var(--text); font-size: 13.5px; }
  button:hover:not(:disabled), button:focus-visible { background: var(--bg-hover); outline: none; }
  button:disabled { opacity: 0.4; cursor: not-allowed; }
  button.danger { color: #ff8d92; }
  .chk { width: 14px; text-align: center; color: var(--primary-hover); } .lbl { flex: 1; } .hint { color: var(--text-faint, #7d8ba0); font-size: 12px; margin-left: 18px; }
  hr { border: none; border-top: 1px solid var(--border); margin: 4px 2px; }
</style>
