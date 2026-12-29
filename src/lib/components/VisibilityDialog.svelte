<script lang="ts">
  import { Lock, Globe, TriangleAlert } from '@lucide/svelte';
  import Dialog from './Dialog.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  let { owner, name, onclose }: { owner: string; name: string; onclose: () => void } = $props();
  const full = $derived(`${owner}/${name}`);
  let cur = $state<{ private: boolean; permission_push: boolean } | null>(null); let loadErr = $state(''); let typed = $state(''); let done = $state<{ private: boolean; note: string } | null>(null); let busy = $state(false);
  $effect(() => { api.github.visibility(owner, name).then((v) => (cur = v)).catch((e) => (loadErr = (e as { message?: string }).message ?? 'The current visibility could not be read from GitHub.')); });
  const toPrivate = $derived(cur ? !cur.private : false);
  async function apply() {
    busy = true;
    const r = await app.run('Changing visibility', () => api.github.setVisibility(owner, name, toPrivate), { refresh: false });
    busy = false;
    if (r) { done = { private: r.private, note: r.note }; app.remoteList = await api.github.repos(true).catch(() => app.remoteList); }
  }
</script>
<Dialog title="Change repository visibility" {onclose} width={600}>
  {#if done}
    <div class="banner ok"><b>{full} is now {done.private ? 'private' : 'public'}.</b> <span>Verified by reading it back from GitHub.</span></div>
    <p class="selectable" style="margin:0">{done.note}</p>
  {:else if loadErr}<div class="banner danger" role="alert">{loadErr}</div>
  {:else if !cur}<div class="muted">Reading the current visibility from GitHub…</div>
  {:else}
    <div class="cmp"><div class="box"><span class="muted">Current</span><b class="row">{#if cur.private}<Lock size={18} /> Private{:else}<Globe size={18} /> Public{/if}</b></div><span aria-hidden="true">→</span><div class="box prop"><span class="muted">Proposed</span><b class="row">{#if toPrivate}<Lock size={18} /> Private{:else}<Globe size={18} /> Public{/if}</b></div></div>
    {#if !cur.permission_push}<div class="banner warn"><TriangleAlert size={18} /> Your token may not be allowed to administer this repository; GitHub will tell us if it refuses.</div>{/if}
    {#if toPrivate}
      <div class="banner warn selectable"><TriangleAlert size={18} /><div><b>What making it private does</b><ul><li>Only you and people you grant access can see {full}.</li><li>GitHub Pages sites, if any, may stop being public, and public forks are detached from it.</li><li><b>It does not undo past exposure.</b> Anything that was public may already have been cloned, forked, cached or indexed, and stays out there.</li></ul></div></div>
    {:else}
      <div class="banner danger selectable"><TriangleAlert size={18} /><div><b>What making it public does</b><ul><li>Everyone on the internet can see all of {full}'s code and <b>its entire history</b>, including old commits.</li><li>Releases, attachments and issues become visible too.</li><li>Check that no secrets, tokens or private notes were ever committed. Making it private again later will not take them back.</li></ul></div></div>
    {/if}
    <div><label class="label" for="vc">Type <b>{full}</b> to confirm</label><input id="vc" class="field" bind:value={typed} autocomplete="off" spellcheck="false" /></div>
  {/if}
  {#snippet footer()}{#if done || loadErr}<button class="btn primary" onclick={onclose}>Close</button>{:else if cur}<button class="btn" onclick={onclose}>Cancel</button><button class="btn {toPrivate ? 'primary' : 'danger'}" disabled={typed !== full || busy} onclick={apply}>Make {toPrivate ? 'private' : 'public'}</button>{/if}{/snippet}
</Dialog>
<style>
  .cmp { display: flex; align-items: center; gap: 14px; } .box { flex: 1; padding: 10px 14px; border: 1px solid var(--border); border-radius: 10px; background: var(--bg-raised); display: flex; flex-direction: column; gap: 2px; } .box.prop { border-color: #1d7fd0; }
  ul { margin: 6px 0 0; padding-left: 18px; display: flex; flex-direction: column; gap: 3px; }
</style>
