<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { LoaderCircle } from '@lucide/svelte';
</script>
{#if app.busy.length}
  <div class="bar" role="status">
    {#each app.busy as b (b.id)}
      <span class="row"><LoaderCircle size={16} class="spin" /> {b.label}…</span>
      {#if b.cancellable}<button class="btn small" onclick={() => app.cancel(b.id)}>Cancel</button>{/if}
    {/each}
  </div>
{/if}
<style>
  .bar { position: fixed; left: 250px; right: 18px; bottom: 10px; z-index: 150; display: flex; gap: 16px; align-items: center; padding: 8px 14px; background: #0a2a4a; border: 1px solid #1d6fb8; border-radius: 10px; }
</style>
