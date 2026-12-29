<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import type { Remote } from '../types';
  let { repo, onclose }: { repo: string; onclose: () => void } = $props();
  let remotes = $state<Remote[]>([]); let name = $state('origin'); let url = $state(''); let editing = $state<Remote | null>(null); let newUrl = $state(''); let ok = $state(false);
  async function load() { remotes = await api.repo.status(repo).then((s) => s.remotes).catch(() => []); }
  $effect(() => { void load(); });
  async function add() { const r = await app.run('Adding remote', () => api.repo.addRemote(repo, name, url), { success: `Remote ${name} configured. Nothing was published.` }); if (r) { url = ''; await load(); } }
  async function change() { const r = await app.run('Updating remote', () => api.repo.setRemoteUrl(repo, editing!.name, newUrl), { success: `Remote ${editing!.name} now points to the new URL.` }); if (r) { editing = null; ok = false; await load(); } }
</script>
<Dialog title="Remotes" {onclose} width={620}>
  {#each remotes as r}<div class="panel" style="padding:10px 12px"><div class="row"><b>{r.name}</b><span class="grow"></span><button class="btn small" onclick={() => { editing = r; newUrl = r.fetch_url; ok = false; }}>Change URL…</button></div><div class="mono muted" style="font-size:13px;word-break:break-all">{r.fetch_url}</div></div>{:else}<div class="muted">This repository has no remote. It is local-only until you add one.</div>{/each}
  {#if editing}
    <div class="banner warn col"><b>Repoint remote “{editing.name}”?</b><div>From <span class="mono">{editing.fetch_url}</span></div><input class="field mono" bind:value={newUrl} aria-label="New URL" /><label class="row"><input type="checkbox" bind:checked={ok} /> I want future fetch/push for this remote to use the new URL.</label>
      <div class="row"><button class="btn" onclick={() => (editing = null)}>Cancel</button><button class="btn primary" disabled={!ok || !newUrl.trim() || newUrl === editing.fetch_url} onclick={change}>Repoint</button></div></div>
  {:else}
    <div class="row"><div style="width:130px"><label class="label" for="rnm">Name</label><input id="rnm" class="field" bind:value={name} /></div><div class="grow"><label class="label" for="rurl">URL (HTTPS or SSH; no embedded passwords)</label><input id="rurl" class="field mono" bind:value={url} placeholder="https://github.com/owner/name.git" /></div></div>
    {#if /\/\/[^/@]+:[^/@]+@/.test(url)}<div class="banner danger">Credentials in a URL are stored in plaintext in the repository config. Remove them; use GitHub sign-in or SSH instead.</div>{/if}
  {/if}
  {#snippet footer()}<button class="btn" onclick={onclose}>Close</button>{#if !editing}<button class="btn primary" disabled={!name.trim() || !url.trim() || /\/\/[^/@]+:[^/@]+@/.test(url)} onclick={add}>Add remote</button>{/if}{/snippet}
</Dialog>
