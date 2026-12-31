<script lang="ts">
  import { untrack } from 'svelte';
  import { ChevronRight, ChevronDown, File as FileIcon, Folder, FolderOpen, FilePlus, FolderPlus, RefreshCw, Pencil, Trash2 } from '@lucide/svelte';
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import type { FsEntry } from '../types';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import { ctx, type CtxItem } from '../stores/contextmenu.svelte';
  import { layout } from '../stores/layout.svelte';
  import { tools } from '../stores/tools.svelte';
  import { terms } from '../stores/terminals.svelte';
  import { runtime } from '../host/runtime';
  import { absolutePath, isInside, joinPath, uniqueCopyName } from './pathops';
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
  const clip = (t: string) => navigator.clipboard?.writeText(t).then(() => app.toast('success', 'Copied', t)).catch(() => app.toast('error', 'Could not copy', 'The clipboard is not available.'));
  const abs = (rel: string) => absolutePath(app.active?.local_path ?? '', rel);
  function collapseAll() { for (const k of Object.keys(open)) if (k) open[k] = false; open[''] = true; }
  async function names(dir: string): Promise<string[]> { if (!repo) return []; try { return (await api.fs.list(repo, dir)).entries.map((e) => e.name); } catch { return []; } }
  /** Paste the explorer clipboard into `dir`: copy never overwrites (a unique name is chosen); cut moves and keeps open tabs attached. */
  async function paste(dir: string) {
    const c = files.clip; if (!c || !repo) return;
    if (c.repo !== repo) { app.toast('error', 'Cannot paste here', 'The copied item belongs to another repository.'); return; }
    if (c.kind === 'dir' && isInside(c.path, dir)) { app.toast('error', 'Cannot paste here', 'A folder cannot be pasted into itself.'); return; }
    const base = c.path.split('/').pop()!; const existing = await names(dir);
    try {
      if (c.cut) {
        if (existing.some((n) => n.toLowerCase() === base.toLowerCase())) { app.toast('error', 'Not moved', `${base} already exists in ${dir || 'the repository root'}. Nothing was changed.`); return; }
        const to = joinPath(dir, base); await api.fs.rename(repo, c.path, to); await files.renamed(c.path, to); files.clip = null; await load(dir); await load(c.path.includes('/') ? c.path.slice(0, c.path.lastIndexOf('/')) : '');
      } else {
        const to = joinPath(dir, uniqueCopyName(base, existing)); await api.fs.copy(repo, c.path, to); await load(dir); sel = to;
      }
      open[dir] = true; void app.refreshStatus();
    } catch (e) { app.fail(e); }
  }
  async function duplicate(e: FsEntry) {
    if (!repo) return; const dir = parentOf(e.path);
    try { const to = joinPath(dir, uniqueCopyName(e.name, await names(dir))); await api.fs.copy(repo, e.path, to); await load(dir); sel = to; void app.refreshStatus(); } catch (x) { app.fail(x); }
  }
  const rename = (e: FsEntry) => { prompt = { mode: 'rename', base: parentOf(e.path), value: e.name, from: e.path }; promptErr = ''; };
  function openToSide(path: string) {
    if (layout.data.split === 'none') layout.data.split = 'horizontal';
    void files.openIn(path, 1); layout.touch();
  }
  function nodeMenu(ev: MouseEvent, e: FsEntry) {
    sel = e.path; const dir = e.kind === 'dir'; const target = dir ? e.path : parentOf(e.path); const ch = (app.status?.changes ?? []).find((c) => c.path === e.path);
    const common: CtxItem[] = [
      { label: 'Rename…', hint: 'F2', onclick: () => rename(e) },
      { label: 'Cut', onclick: () => { files.clip = { repo: repo!, path: e.path, kind: e.kind === 'dir' ? 'dir' : 'file', cut: true }; } },
      { label: 'Copy', onclick: () => { files.clip = { repo: repo!, path: e.path, kind: e.kind === 'dir' ? 'dir' : 'file', cut: false }; } },
      { label: 'Paste', disabled: !files.clip, onclick: () => paste(target) },
      ...(dir ? [] : [{ label: 'Duplicate', onclick: () => duplicate(e) }]),
      { label: 'Delete…', hint: 'Del', danger: true, onclick: () => (del = e) },
    ];
    const paths: CtxItem[] = [
      { label: 'Copy Path', onclick: () => clip(abs(e.path)) }, { label: 'Copy Relative Path', onclick: () => clip(e.path) },
      { label: 'Reveal in File Explorer', onclick: () => runtime().host.reveal(abs(e.path)).catch(app.fail) },
    ];
    if (dir) ctx.open(ev, [
      { label: 'New File…', onclick: () => { sel = e.path; open[e.path] = true; prompt = { mode: 'file', base: e.path, value: '' }; promptErr = ''; } },
      { label: 'New Folder…', onclick: () => { sel = e.path; open[e.path] = true; prompt = { mode: 'dir', base: e.path, value: '' }; promptErr = ''; } },
      { divider: true }, ...common, { divider: true },
      { label: 'Find in Folder…', onclick: () => { files.searchScope = e.path + '/**'; layout.data.explorer.visible = true; layout.data.explorer.tab = 'search'; layout.touch(); } },
      { label: 'Open Terminal Here', onclick: async () => { layout.data.tools.terminal.mode = layout.data.tools.terminal.mode === 'hidden' ? 'docked' : layout.data.tools.terminal.mode; tools.trayActive = 'terminal'; layout.touch(); await terms.start({ cwd: e.path, label: e.name }); } },
      { divider: true }, ...paths,
    ], 'Folder actions');
    else ctx.open(ev, [
      { label: 'Open', onclick: () => void files.open(e.path) },
      { label: 'Open to the Side', onclick: () => openToSide(e.path) },
      { divider: true }, ...common, { divider: true }, ...paths, { divider: true },
      { label: 'File History…', onclick: () => (files.historyPath = e.path) },
      { label: 'Stage Changes', disabled: !ch || ch.staged !== 'none' && ch.unstaged === 'none', onclick: () => app.run('Staging', () => api.repo.stage(repo!, [e.path]), { success: `Staged ${e.name}.` }) },
      { label: 'Unstage Changes', disabled: !ch || ch.staged === 'none', onclick: () => app.run('Unstaging', () => api.repo.unstage(repo!, [e.path]), { success: `Unstaged ${e.name}.` }) },
      { label: 'Show in Changes', disabled: !ch, onclick: () => { app.pendingSelect = e.path; app.go('changes'); } },
    ], 'File actions');
  }
  function bgMenu(ev: MouseEvent) {
    ctx.open(ev, [
      { label: 'New File…', onclick: () => { sel = ''; prompt = { mode: 'file', base: '', value: '' }; promptErr = ''; } },
      { label: 'New Folder…', onclick: () => { sel = ''; prompt = { mode: 'dir', base: '', value: '' }; promptErr = ''; } },
      { label: 'Paste', disabled: !files.clip, onclick: () => paste('') }, { divider: true },
      { label: 'Refresh', onclick: () => { kids = {}; void load(''); } }, { label: 'Collapse All', onclick: collapseAll },
    ], 'Explorer actions');
  }
</script>
{#snippet node(e: FsEntry, depth: number)}
  {@const st = status(e.path, e.kind === 'dir')}
  <div class="row" class:sel={sel === e.path} style:padding-left="{8 + depth * 14}px" role="treeitem" aria-selected={sel === e.path} aria-expanded={e.kind === 'dir' ? !!open[e.path] : undefined} tabindex="0" draggable="true"
    oncontextmenu={(ev) => nodeMenu(ev, e)} ondragstart={() => (dragged = e.path)} ondragover={(ev) => { if (e.kind === 'dir') ev.preventDefault(); }} ondrop={(ev) => { ev.preventDefault(); ev.stopPropagation(); void drop(e); }}
    onclick={() => { sel = e.path; if (e.kind === 'dir') void toggle(e); else void files.open(e.path); }} onkeydown={(k) => { if (k.key === 'Enter') { sel = e.path; if (e.kind === 'dir') void toggle(e); else void files.open(e.path); } if (k.key === 'F2') { prompt = { mode: 'rename', base: parentOf(e.path), value: e.name, from: e.path }; } if (k.key === 'Delete') del = e; if (k.key === 'ContextMenu' || (k.shiftKey && k.key === 'F10')) { const r = (k.currentTarget as HTMLElement).getBoundingClientRect(); nodeMenu({ clientX: r.left + 40, clientY: r.bottom, preventDefault() {}, stopPropagation() {} } as MouseEvent, e); } }}>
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
  <div class="tree" role="tree" oncontextmenu={bgMenu} ondragover={(e) => e.preventDefault()} ondrop={() => void drop(null)}>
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
