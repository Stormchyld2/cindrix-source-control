<script lang="ts">
  import { untrack } from 'svelte';
  import { ChevronRight, ChevronDown, File as FileIcon, Folder, FolderOpen, FilePlus, FolderPlus, RefreshCw, Pencil, Trash2 } from '@lucide/svelte';
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import type { FsEntry } from '../types';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  const repo = $derived(app.activeId);
  let kids = $state<Record<string, FsEntry[]>>({}); let open = $state<Record<string, boolean>>({ '': true });
  let sel = $state<string>(''); let err = $state('');
  let prompt = $state<null | { mode: 'file' | 'dir' | 'rename'; base: string; value: string; from?: string }>(null); let promptErr = $state('');
  let del = $state<FsEntry | null>(null);
  async function load(dir: string) { if (!repo) return; try { const r = await api.fs.list(repo, dir); kids[dir] = r.entries; err = ''; } catch (e) { err = (e as Error).message; } }
  $effect(() => { repo; app.rev; untrack(() => { kids = {}; void (async () => { await load(''); for (const d of Object.keys(open)) if (open[d] && d) await load(d); })(); }); });
  async function toggle(e: FsEntry) { open[e.path] = !open[e.path]; if (open[e.path] && !kids[e.path]) await load(e.path); }
  const status = (p: string, dir: boolean) => { const ch = app.status?.changes ?? []; const c = dir ? ch.find((x) => x.path.startsWith(p + '/')) : ch.find((x) => x.path === p); if (!c) return ''; if (dir) return '•'; if (c.conflicted) return '!'; const k = c.staged !== 'none' ? c.staged : c.unstaged; return k === 'untracked' ? 'U' : k[0].toUpperCase(); };
  const parentOf = (p: string) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
  function startNew(mode: 'file' | 'dir') { const s = sel ? (kids[sel] || open[sel] ? sel : parentOf(sel)) : ''; prompt = { mode, base: s, value: '' }; promptErr = ''; }
  async function submit() {
    if (!prompt || !repo) return; const name = prompt.value.trim(); if (!name) { promptErr = 'Enter a name.'; return; }
    try {
      if (prompt.mode === 'rename') { const to = (prompt.base ? prompt.base + '/' : '') + name; await api.fs.rename(repo, prompt.from!, to); await files.renamed(prompt.from!, to); await load(prompt.base); sel = to; }
      else { const p = (prompt.base ? prompt.base + '/' : '') + name; await api.fs.create(repo, p, prompt.mode); open[prompt.base] = true; await load(prompt.base); sel = p; if (prompt.mode === 'file') await files.open(p); }
      prompt = null; void app.refreshStatus();
    } catch (e) { promptErr = (e as Error).message; }
  }
  async function doDelete() {
    if (!del || !repo) return; const d = del; del = null;
    try { const r = await api.fs.remove(repo, d.path); files.closeAllUnder(d.path); await load(parentOf(d.path)); app.toast('success', `${d.name} moved to the app's recovery folder`, r.note); void app.refreshStatus(); } catch (e) { app.fail(e); }
  }
  let dragged: string | null = null;
  async function drop(target: FsEntry | null) {
    if (!dragged || !repo) return; const from = dragged; dragged = null; const dir = target ? (target.kind === 'dir' ? target.path : parentOf(target.path)) : '';
    if (parentOf(from) === dir || dir === from || dir.startsWith(from + '/')) return;
    const to = (dir ? dir + '/' : '') + from.split('/').pop(); try { await api.fs.rename(repo, from, to); await files.renamed(from, to); await load(parentOf(from)); await load(dir); void app.refreshStatus(); } catch (e) { app.fail(e); }
  }
</script>
{#snippet node(e: FsEntry, depth: number)}
  {@const st = status(e.path, e.kind === 'dir')}
  <div class="row" class:sel={sel === e.path} style:padding-left="{8 + depth * 14}px" role="treeitem" aria-selected={sel === e.path} aria-expanded={e.kind === 'dir' ? !!open[e.path] : undefined} tabindex="0" draggable="true"
    ondragstart={() => (dragged = e.path)} ondragover={(ev) => { if (e.kind === 'dir') ev.preventDefault(); }} ondrop={(ev) => { ev.preventDefault(); ev.stopPropagation(); void drop(e); }}
    onclick={() => { sel = e.path; if (e.kind === 'dir') void toggle(e); else void files.open(e.path); }} onkeydown={(k) => { if (k.key === 'Enter') { sel = e.path; if (e.kind === 'dir') void toggle(e); else void files.open(e.path); } if (k.key === 'F2') { prompt = { mode: 'rename', base: parentOf(e.path), value: e.name, from: e.path }; } if (k.key === 'Delete') del = e; }}>
    {#if e.kind === 'dir'}{#if open[e.path]}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}{#if open[e.path]}<FolderOpen size={16} />{:else}<Folder size={16} />{/if}{:else}<span class="sp"></span><FileIcon size={16} />{/if}
    <span class="nm" title={e.path}>{e.name}</span>{#if st}<span class="gl" title="Git status">{st}</span>{/if}
    <span class="acts"><button aria-label="Rename {e.name}" title="Rename (F2)" onclick={(ev) => { ev.stopPropagation(); prompt = { mode: 'rename', base: parentOf(e.path), value: e.name, from: e.path }; promptErr = ''; }}><Pencil size={13} /></button><button aria-label="Delete {e.name}" title="Delete" onclick={(ev) => { ev.stopPropagation(); del = e; }}><Trash2 size={13} /></button></span>
  </div>
  {#if e.kind === 'dir' && open[e.path]}{#each kids[e.path] ?? [] as c (c.path)}{@render node(c, depth + 1)}{/each}{/if}
{/snippet}
<div class="ex">
  <div class="hd"><b>Explorer</b><span class="grow"></span>
    <button aria-label="New file" title="New file" onclick={() => startNew('file')}><FilePlus size={16} /></button>
    <button aria-label="New folder" title="New folder" onclick={() => startNew('dir')}><FolderPlus size={16} /></button>
    <button aria-label="Refresh explorer" title="Refresh" onclick={() => { kids = {}; void load(''); }}><RefreshCw size={16} /></button></div>
  {#if err}<div class="errl">{err}</div>{/if}
  <div class="tree" role="tree" ondragover={(e) => e.preventDefault()} ondrop={() => void drop(null)}>
    {#each kids[''] ?? [] as e (e.path)}{@render node(e, 0)}{/each}
    {#if kids[''] && !kids[''].length}<div class="muted pad">This folder is empty.</div>{/if}
  </div>
</div>
{#if prompt}
  <Dialog title={prompt.mode === 'rename' ? 'Rename' : prompt.mode === 'dir' ? 'New folder' : 'New file'} onclose={() => (prompt = null)} width={440}>
    <div><label class="label" for="pn">{prompt.mode === 'rename' ? 'New name' : `Name (inside ${prompt.base || 'the repository root'})`}</label><input id="pn" class="field" bind:value={prompt.value} onkeydown={(e) => { if (e.key === 'Enter') void submit(); }} autocomplete="off" />{#if promptErr}<div class="errl">{promptErr}</div>{/if}</div>
    {#snippet footer()}<button class="btn" onclick={() => (prompt = null)}>Cancel</button><button class="btn primary" onclick={submit}>{prompt?.mode === 'rename' ? 'Rename' : 'Create'}</button>{/snippet}
  </Dialog>
{/if}
{#if del}
  <ConfirmDialog title="Delete {del.name}?" confirmLabel="Delete" onconfirm={doDelete} oncancel={() => (del = null)}>
    {del.kind === 'dir' ? 'This folder and everything in it' : 'This file'} will be moved to the app's recovery folder, so it can be restored from there. Unsaved edits in open tabs for it are closed.
  </ConfirmDialog>
{/if}
<style>
  .ex { display: flex; flex-direction: column; min-height: 0; flex: 1; } .hd { display: flex; align-items: center; gap: 4px; padding: 8px 10px; border-bottom: 1px solid var(--border); }
  .hd button, .acts button { background: none; border: none; color: inherit; width: 26px; height: 26px; display: grid; place-items: center; border-radius: 4px; } .hd button:hover, .acts button:hover { background: var(--bg-hover); }
  .tree { overflow: auto; flex: 1; padding: 4px 0; } .row { display: flex; align-items: center; gap: 5px; height: 28px; padding-right: 6px; cursor: pointer; font-size: 13.5px; white-space: nowrap; } .row:hover, .row.sel { background: var(--bg-hover); } .row.sel { box-shadow: inset 2px 0 #1d7fd0; }
  .sp { width: 14px; } .nm { overflow: hidden; text-overflow: ellipsis; flex: 1; } .gl { font-size: 11px; font-weight: 700; color: #e6b450; } .acts { display: none; } .row:hover .acts, .row:focus .acts { display: flex; }
  .errl { color: var(--danger, #e0626b); font-size: 12.5px; padding: 4px 10px; } .pad { padding: 10px; }
</style>
