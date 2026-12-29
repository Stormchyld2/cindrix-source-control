<script lang="ts">
  import { X } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  let { title, onclose, children, footer, width = 560 }: { title: string; onclose: () => void; children: Snippet; footer?: Snippet; width?: number } = $props();
  let box: HTMLDivElement;
  $effect(() => { box?.querySelector<HTMLElement>('input, textarea, select, button.primary, button')?.focus(); });
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); onclose(); }
    if (e.key === 'Tab') {
      const f = [...box.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select, textarea, [tabindex="0"]')];
      if (!f.length) return;
      const first = f[0], last = f[f.length - 1];
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    }
  }
</script>
<div class="scrim" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="dlg" role="dialog" aria-modal="true" aria-label={title} style:width="min({width}px, 94vw)" bind:this={box} onkeydown={key} tabindex="-1">
    <div class="dh"><h2>{title}</h2><button class="btn ghost icon small" aria-label="Close" onclick={onclose}><X size={16} /></button></div>
    <div class="db">{@render children()}</div>
    {#if footer}<div class="df">{@render footer()}</div>{/if}
  </div>
</div>
<style>
  .scrim { position: fixed; inset: 0; background: #020a12cc; display: grid; place-items: center; z-index: 100; }
  .dlg { background: var(--bg-panel-2); border: 1px solid var(--border-strong); border-radius: 12px; box-shadow: var(--shadow-pop); max-height: 90vh; display: flex; flex-direction: column; }
  .dh { display: flex; justify-content: space-between; align-items: center; padding: 14px 18px; border-bottom: 1px solid var(--border); }
  .dh h2 { font-size: 17px; }
  .db { padding: 18px; overflow: auto; display: flex; flex-direction: column; gap: 14px; }
  .df { display: flex; justify-content: flex-end; gap: 10px; padding: 14px 18px; border-top: 1px solid var(--border); }
</style>
