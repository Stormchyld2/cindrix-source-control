<script lang="ts">
  import { ChevronRight, Folder, FileText, ExternalLink, ArrowUp, Globe, Copy } from '@lucide/svelte';
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { remoteFor, identityOf } from '../identity';
  import { runtime } from '../host/runtime';
  import Dialog from '../components/Dialog.svelte';
  import type { RemoteContents, RemoteEntry } from '../types';

  // Read-only view of the repository on GitHub. Nothing is downloaded to disk or cloned; editing stays in the local workspace.
  const m = $derived(app.active);
  const remote = $derived(m ? remoteFor(m, app.remoteList?.repos ?? []) : null);
  const slug = $derived((remote?.full_name ?? m?.remote_full_name ?? (m ? identityOf(m) : null)) || null);
  const [owner, name] = $derived((slug ?? '/').split('/') as [string, string]);
  let branches = $state<string[]>([]); let ref = $state(''); let path = $state(''); let entries = $state<RemoteEntry[]>([]);
  let busy = $state(false); let err = $state<string | null>(null); let file = $state<Extract<RemoteContents, { kind: 'file' | 'other' }> | null>(null);
  let loadedFor = '';

  async function boot() {
    if (!slug || loadedFor === slug) return; loadedFor = slug; err = null; path = ''; entries = []; busy = true;
    try {
      branches = await api.github.branches(owner, name);
      ref = branches.includes(remote?.default_branch ?? '') ? remote!.default_branch : (branches[0] ?? '');
      await open('');
    } catch (e) { err = (e as { message?: string })?.message ?? 'GitHub could not be reached.'; busy = false; }
  }
  async function open(p: string) {
    busy = true; err = null;
    try {
      const r = await api.github.contents(owner, name, ref, p);
      if (r.kind === 'dir') { entries = r.entries; path = p; }
      else file = r;
    } catch (e) { err = (e as { message?: string })?.message ?? 'GitHub could not be reached.'; } finally { busy = false; }
  }
  const up = () => open(path.split('/').slice(0, -1).join('/'));
  const crumbs = $derived(path ? path.split('/') : []);
  const url = (p: string) => `https://github.com/${slug}/blob/${encodeURIComponent(ref)}/${p}`;
  $effect(() => { if (slug) void boot(); });
</script>

<div class="rb" data-remote-browser>
  {#if !m}<p class="muted pad">Open a workspace first.</p>
  {:else if !slug}<p class="muted pad">This workspace has no GitHub remote, so there is nothing to browse. Add a remote in Repositories, or use the Files tab for the local folder.</p>
  {:else if !app.gh?.connected}<p class="muted pad">Connect GitHub in Settings to browse <strong>{slug}</strong> online. Your local files are unaffected.</p>
  {:else}
    <div class="banner" role="note"><Globe size={14} /> <span><strong>{slug}</strong> on GitHub · read-only · not on this computer</span></div>
    <div class="row"><label for="rbref" class="muted">Branch</label>
      <select id="rbref" bind:value={ref} onchange={() => open('')} aria-label="Remote branch">{#each branches as b}<option>{b}</option>{/each}</select></div>
    <div class="crumbs" aria-label="Remote path"><button class="lnk" onclick={() => open('')}>{name}</button>{#each crumbs as c, i}<ChevronRight size={12} /><button class="lnk" onclick={() => open(crumbs.slice(0, i + 1).join('/'))}>{c}</button>{/each}</div>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    <ul class="list" aria-busy={busy}>
      {#if path}<li><button class="it" onclick={up}><ArrowUp size={14} /> ..</button></li>{/if}
      {#each entries as e (e.path)}
        <li><button class="it" onclick={() => open(e.path)} title={e.path}>{#if e.type === 'dir'}<Folder size={14} />{:else}<FileText size={14} />{/if}<span class="nm">{e.name}</span></button></li>
      {/each}
      {#if !entries.length && !busy && !err}<li class="muted pad">This folder is empty.</li>{/if}
    </ul>
  {/if}
</div>

{#if file}
  <Dialog title={file.name} onclose={() => (file = null)} width={820}>
    {#if file.kind === 'file'}
      <p class="muted small">Read-only copy of <code>{file.path}</code> from <strong>{slug}</strong> @ <strong>{ref}</strong> ({file.size} bytes). It is not saved on this computer.</p>
      {#if file.text !== undefined}<pre class="view" aria-label="Remote file contents">{file.text}</pre>
      {:else}<p>{file.binary ? 'This is a binary file, so it is not displayed.' : (file.note ?? 'This file is too large to show here.')}</p>{/if}
      <div class="acts">
        <button onclick={() => runtime().host.openUrl(file!.kind === 'file' ? file!.html_url : '')}><ExternalLink size={14} /> Open on GitHub</button>
        {#if file.text !== undefined}<button onclick={() => navigator.clipboard?.writeText((file as { text: string }).text)}><Copy size={14} /> Copy contents</button>{/if}
      </div>
    {:else}<p>{file.note}</p><button onclick={() => runtime().host.openUrl((file as { html_url: string }).html_url)}><ExternalLink size={14} /> Open on GitHub</button>{/if}
  </Dialog>
{/if}

<style>
  .rb { display: flex; flex-direction: column; min-height: 0; flex: 1; overflow: hidden; } .pad { padding: 12px; } .banner { display: flex; gap: 6px; align-items: center; padding: 6px 10px; background: #12304a; border-bottom: 1px solid var(--border); font-size: 12.5px; }
  .row { display: flex; gap: 8px; align-items: center; padding: 6px 10px; } .row select { flex: 1; min-width: 0; } .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; padding: 2px 10px 6px; font-size: 12.5px; }
  .lnk { background: none; border: none; color: #6db3f2; cursor: pointer; padding: 0 2px; } .list { list-style: none; margin: 0; padding: 0; overflow: auto; flex: 1; } .it { display: flex; gap: 6px; align-items: center; width: 100%; text-align: left; background: none; border: none; color: inherit; padding: 4px 12px; cursor: pointer; } .it:hover { background: #ffffff10; } .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .err { color: #ff8a8a; padding: 4px 10px; } .view { max-height: 60vh; overflow: auto; background: #060b12; padding: 10px; border-radius: 6px; font: 12.5px/1.5 ui-monospace, Consolas, monospace; white-space: pre; } .acts { display: flex; gap: 8px; margin-top: 10px; } .small { font-size: 12.5px; }
</style>
