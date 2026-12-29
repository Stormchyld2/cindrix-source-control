<script lang="ts">
  import type { Snippet } from 'svelte';
  import Dialog from './Dialog.svelte';
  let { title, confirmLabel = 'Confirm', danger = true, typed, onconfirm, oncancel, children }: { title: string; confirmLabel?: string; danger?: boolean; typed?: string; onconfirm: () => void; oncancel: () => void; children: Snippet } = $props();
  let t = $state('');
</script>
<Dialog {title} onclose={oncancel} width={500}>
  <div class="selectable">{@render children()}</div>
  {#if typed}<div><label class="label" for="cf">Type <b>{typed}</b> to confirm</label><input id="cf" class="field" bind:value={t} autocomplete="off" /></div>{/if}
  {#snippet footer()}
    <button class="btn" onclick={oncancel}>Cancel</button>
    <button class="btn {danger ? 'danger' : 'primary'}" disabled={!!typed && t !== typed} onclick={onconfirm}>{confirmLabel}</button>
  {/snippet}
</Dialog>
