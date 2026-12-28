<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { CircleCheck, CircleAlert, Info, X } from '@lucide/svelte';
</script>
<div class="wrap" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}" role={t.kind === 'error' ? 'alert' : 'status'}>
      {#if t.kind === 'success'}<CircleCheck size={18} />{:else if t.kind === 'error' || t.kind === 'warning'}<CircleAlert size={18} />{:else}<Info size={18} />{/if}
      <div class="grow selectable"><strong>{t.title}</strong>{#if t.hint}<div class="muted hint">{t.hint}</div>{/if}
        {#if t.screen}<button class="link" onclick={() => { app.go(t.screen as never); app.dismiss(t.id); }}>Open {t.screen}</button>{/if}</div>
      <button class="btn ghost icon small" aria-label="Dismiss" onclick={() => app.dismiss(t.id)}><X size={14} /></button>
    </div>
  {/each}
</div>
<style>
  .wrap { position: fixed; right: 18px; bottom: 54px; z-index: 200; display: flex; flex-direction: column; gap: 8px; width: min(420px, 90vw); }
  .toast { display: flex; gap: 10px; align-items: flex-start; padding: 12px 14px; border-radius: 10px; border: 1px solid var(--border-strong); background: var(--bg-panel-2); box-shadow: var(--shadow-pop); }
  .toast.success { border-color: #1b6b3f; } .toast.success :global(svg) { color: var(--ok); }
  .toast.error { border-color: #8a2f34; background: #2a1215; } .toast.error :global(svg) { color: var(--danger); }
  .toast.warning { border-color: #7a6414; } .toast.warning :global(svg) { color: var(--warn); }
  .toast.info :global(svg) { color: var(--primary-hover); }
  .hint { font-size: 13px; margin-top: 2px; }
  .link { background: none; border: none; color: var(--primary-hover); padding: 4px 0 0; text-decoration: underline; }
</style>
