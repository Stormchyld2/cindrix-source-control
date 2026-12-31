<script lang="ts">
  import Dialog from './Dialog.svelte';
  import PathField from './PathField.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import type { RemoteRepo } from '../types';
  import { workspacesFor } from '../identity';
  let { repo = null, onclose }: { repo?: RemoteRepo | null; onclose: () => void } = $props();
  let mode = $state<'github' | 'url'>(repo || (app.remoteList?.repos.length ?? 0) > 0 ? 'github' : 'url');
  let full = $state(repo?.full_name ?? ''); let url = $state(''); let parent = $state(app.prefs?.workspace_location ?? ''); let dest = $state(''); let touched = $state(false);
  let filter = $state('');
  const repos = $derived((app.remoteList?.repos ?? []).filter((r) => r.full_name.toLowerCase().includes(filter.toLowerCase())));
  const name = $derived(mode === 'github' ? full.split('/')[1] ?? '' : (url.split('/').pop() ?? '').replace(/\.git$/, ''));
  $effect(() => { if (!touched) dest = parent && name ? `${parent.replace(/[\\/]+$/, '')}${parent.includes('\\') || /^[A-Za-z]:/.test(parent) ? '\\' : '/'}${name}` : ''; });
  let check = $state<{ valid: boolean; exists: boolean; empty: boolean } | null>(null);
  const ready = $derived((mode === 'github' ? !!full : url.trim().length > 4) && !!dest && !!check && check.valid && (!check.exists || check.empty));
  async function go() {
    const r = await app.run(`Cloning ${name}`, (o) => api.mapping.clone(mode === 'github' ? { full_name: full, dest } : { url: url.trim(), dest }, o), { cancellable: true, success: `Cloned ${name}. Nothing was published.` });
    if (r) { onclose(); await app.setActive(r.mapping.id); }
  }
</script>
<Dialog title="Clone Repository" {onclose} width={620}>
  <div class="seg" role="group"><button class:active={mode === 'github'} onclick={() => (mode = 'github')}>From my GitHub</button><button class:active={mode === 'url'} onclick={() => (mode = 'url')}>From URL</button></div>
  {#if mode === 'github'}
    {#if (app.remoteList?.repos.length ?? 0) === 0}
      <div class="banner info">{app.gh?.connected ? 'No repositories loaded yet. Refresh the list on the Repositories screen.' : 'Connect GitHub in Settings to browse your repositories (including private ones), or clone from a URL.'}</div>
    {:else}
      <input class="field" type="search" placeholder="Filter repositories…" bind:value={filter} aria-label="Filter repositories" />
      <div class="pick" role="listbox" aria-label="Repositories">
        {#each repos as r}<button role="option" aria-selected={full === r.full_name} class:on={full === r.full_name} onclick={() => (full = r.full_name)}><b>{r.full_name}</b><span class="badge">{r.private ? 'Private' : 'Public'}</span>{#if workspacesFor(r, app.mappings).length}<span class="badge info">On this computer ×{workspacesFor(r, app.mappings).length}</span>{/if}</button>{:else}<div class="muted" style="padding:12px">No repositories match.</div>{/each}
      </div>
    {/if}
  {:else}
    <div><label class="label" for="cu">Repository URL</label><input id="cu" class="field mono" bind:value={url} placeholder="https://github.com/owner/name.git" spellcheck="false" /></div>
  {/if}
  <PathField bind:value={parent} label="Clone into (parent folder)" pickTitle="Choose the parent folder" />
  <PathField bind:value={dest} label="Destination (editable, must be empty or new)" requireEmpty oncheck={(r) => { check = r; touched = true; }} />
  {#snippet footer()}<button class="btn" onclick={onclose}>Cancel</button><button class="btn primary" disabled={!ready} onclick={go}>Clone</button>{/snippet}
</Dialog>
<style>.pick { max-height: 190px; overflow: auto; border: 1px solid var(--border-strong); border-radius: 8px; display: flex; flex-direction: column; } .pick button { display: flex; justify-content: space-between; background: none; border: none; padding: 8px 12px; text-align: left; border-bottom: 1px solid var(--border); } .pick button:hover { background: var(--bg-hover); } .pick button.on { background: var(--bg-selected); }</style>
