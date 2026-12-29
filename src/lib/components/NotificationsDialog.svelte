<script lang="ts">
  import { CircleCheck, CircleAlert, Info, Trash2, Copy } from '@lucide/svelte';
  import Dialog from './Dialog.svelte';
  import { app } from '../stores/app.svelte';
  let { onclose }: { onclose: () => void } = $props();
  const when = (t: number) => new Date(t).toLocaleTimeString();
  const copy = (n: (typeof app.history)[number]) => void navigator.clipboard?.writeText(`${new Date(n.at).toISOString()} [${n.kind}${n.code ? '/' + n.code : ''}] ${n.title}${n.hint ? ' — ' + n.hint : ''}${n.detail ? '\n' + n.detail : ''}`);
  $effect(() => { app.unreadErrors = 0; });
</script>
<Dialog title="Notification history" {onclose} width={680}>
  <p class="muted" style="margin:0;font-size:13px">Everything the app told you in this session, newest first. Errors stay here after they disappear from the screen. Messages never contain tokens or passwords.</p>
  {#if app.history.length === 0}<div class="empty" style="padding:24px">No notifications yet.</div>
  {:else}
    <ul class="list">
      {#each app.history as n (n.id)}
        <li class="n {n.kind}">
          <span class="ic">{#if n.kind === 'success'}<CircleCheck size={16} />{:else if n.kind === 'error' || n.kind === 'warning'}<CircleAlert size={16} />{:else}<Info size={16} />{/if}</span>
          <div class="grow selectable"><b>{n.title}</b>{#if n.count > 1}<span class="badge"> ×{n.count}</span>{/if}
            {#if n.hint}<div class="muted">{n.hint}</div>{/if}{#if n.detail && n.detail !== n.hint}<div class="faint detail">{n.detail}</div>{/if}</div>
          <span class="faint">{when(n.at)}</span>
          <button class="btn ghost icon small" aria-label="Copy details" title="Copy details" onclick={() => copy(n)}><Copy size={14} /></button>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}<button class="btn" disabled={!app.history.length} onclick={() => app.clearHistory()}><Trash2 size={15} /> Clear history</button><button class="btn primary" onclick={onclose}>Close</button>{/snippet}
</Dialog>
<style>
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 52vh; overflow: auto; }
  .n { display: flex; gap: 10px; align-items: flex-start; padding: 8px 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg-raised); }
  .n.error { border-color: #8a2f34; } .n.warning { border-color: #7a6414; } .ic { padding-top: 2px; } .n.error .ic { color: var(--danger); } .n.warning .ic { color: var(--warn); } .n.success .ic { color: var(--ok); }
  .detail { font-size: 12.5px; word-break: break-word; }
</style>
