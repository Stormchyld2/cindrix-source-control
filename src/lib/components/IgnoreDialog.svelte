<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import type { IgnorePreview } from '../types';
  let { repo, onclose }: { repo: string; onclose: () => void } = $props();
  let orig = $state(''); let text = $state(''); let prev = $state<IgnorePreview | null>(null); let loaded = $state(false);
  $effect(() => { api.repo.gitignoreRead(repo).then((r) => { orig = r.content; text = r.content; loaded = true; }); });
  let t: ReturnType<typeof setTimeout>;
  $effect(() => { const v = text; if (!loaded) return; clearTimeout(t); t = setTimeout(() => api.repo.gitignorePreview(repo, v).then((p) => (prev = p)).catch(() => (prev = null)), 250); });
  async function save() { const r = await app.run('Saving .gitignore', () => api.repo.gitignoreWrite(repo, text), { success: '.gitignore saved.' }); if (r) onclose(); }
</script>
<Dialog title=".gitignore" {onclose} width={680}>
  <textarea class="field mono" rows="10" bind:value={text} spellcheck="false" aria-label=".gitignore contents"></textarea>
  <div class="panel" style="padding:12px">
    <b>Preview of this change</b>
    {#if prev}
      <div style="margin-top:6px">{#if prev.newly_ignored_untracked.length}<div class="ok">{prev.newly_ignored_untracked.length} untracked file(s) will be hidden:</div><div class="mono muted sc">{prev.newly_ignored_untracked.slice(0, 12).join('\n')}{prev.newly_ignored_untracked.length > 12 ? '\n…' : ''}</div>{:else}<div class="muted">No currently untracked files are affected.</div>{/if}</div>
      {#if prev.tracked_but_matching.length}<div class="banner warn" style="margin-top:8px"><div><b>{prev.tracked_but_matching.length} already-tracked file(s) match these rules.</b> Ignore rules do not remove tracked files or rewrite history; they stay tracked and keep showing changes until you remove them from the index yourself.<div class="mono sc">{prev.tracked_but_matching.slice(0, 8).join('\n')}</div></div></div>{/if}
    {:else}<div class="muted">Checking…</div>{/if}
  </div>
  {#snippet footer()}<button class="btn" onclick={onclose}>Cancel</button><button class="btn primary" disabled={text === orig} onclick={save}>Save .gitignore</button>{/snippet}
</Dialog>
<style>.sc { white-space: pre; font-size: 12.5px; max-height: 120px; overflow: auto; margin-top: 4px; }</style>
