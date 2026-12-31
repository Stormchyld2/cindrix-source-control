<script lang="ts">
  import RemoteBrowser from '../files/RemoteBrowser.svelte';
  import { onMount } from 'svelte';
  import { Save, SaveAll, GitCommitHorizontal, Columns2, Rows2, Maximize2, Minimize2, RotateCcw, PanelLeft, PanelRight, FolderTree, Search, Globe, History as HistoryIcon, Eye, Pencil, Columns, TriangleAlert, LayoutDashboard, Undo2, Redo2, FileDiff as DiffIcon } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { files, modelOf } from '../stores/files.svelte';
  import { layout } from '../stores/layout.svelte';
  import { api } from '../api';
  import FileExplorer from '../files/FileExplorer.svelte';
  import SearchPanel from '../files/SearchPanel.svelte';
  import EditorGroup from '../files/EditorGroup.svelte';
  import MarkdownPreview from '../files/MarkdownPreview.svelte';
  import FileHistoryDialog from '../files/FileHistoryDialog.svelte';
  import DiffView from '../components/DiffView.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Menu from '../components/Menu.svelte';
  import { intelligenceOf, isMarkdown } from '../files/monaco';
  import type { FileDiff } from '../types';

  let g0: EditorGroup, g1: EditorGroup; let pos = $state<{ line: number; col: number; sel: number } | null>(null);
  const history = $derived(files.historyPath); let diff = $state<FileDiff | null>(null); let diffMsg = $state(''); let layoutMenu = $state(false); let nameDlg = $state(false); let lname = $state('');
  let mdText = $state(''); let ratio = $state(0); let syncFrom: 'editor' | 'preview' | null = null; let syncTimer: ReturnType<typeof setTimeout>;
  const fromEditor = (r: number) => { if (syncFrom === 'preview') return; syncFrom = 'editor'; ratio = r; clearTimeout(syncTimer); syncTimer = setTimeout(() => (syncFrom = null), 150); };
  const fromPreview = (r: number) => { if (syncFrom === 'editor') return; syncFrom = 'preview'; ratio = r; focusedGroup()?.setRatio(r); clearTimeout(syncTimer); syncTimer = setTimeout(() => (syncFrom = null), 150); };
  const L = $derived(layout.data); const doc = $derived(files.active); const hasRepo = $derived(!!app.activeId);
  const md = $derived(!!doc && doc.kind === 'text' && isMarkdown(doc.path));
  const mode = $derived(md ? L.preview.mode : 'editor');
  onMount(() => { void files.restore(); });
  $effect(() => { app.activeId; void files.restore(); });
  $effect(() => { files.textRev; const d = files.active; if (d && d.kind === 'text') mdText = files.textOf(d.key); });
  const focusedGroup = () => (files.view?.activeGroup === 1 ? g1 : g0);
  const touch = () => layout.touch();
  function setSplit(s: 'horizontal' | 'vertical') { L.split = L.split === s ? 'none' : s; if (L.split === 'none') { const v = files.ensureView()!; v.groups[0].tabs.push(...v.groups[1].tabs.filter((k) => !v.groups[0].tabs.includes(k))); v.groups[1] = { tabs: [], active: null }; v.activeGroup = 0; } else if (doc && files.view && !files.view.groups[1].tabs.length) { const v = files.ensureView()!; v.groups[1].tabs.push(doc.key); v.groups[1].active = doc.key; } touch(); files.persistTabs(); }
  async function openAt(path: string, line: number, col: number, len: number) { await files.open(path); setTimeout(() => focusedGroup()?.reveal(line, col, len), 80); }
  async function commit() {
    const d = doc; if (!d || d.kind !== 'text') return; if (d.dirty && !(await files.save(d.key))) return;
    app.pendingSelect = d.path; await app.refreshStatus(); app.go('changes');
  }
  async function showDiff() { const d = doc; if (!d || !app.activeId) return; diff = null; diffMsg = ''; try { diff = await api.repo.diff(app.activeId, d.path, 'head'); if (!diff.hunks.length) diffMsg = 'No differences from the last commit (saved file).'; } catch (e) { diffMsg = (e as Error).message; } showD = true; }
  let showD = $state(false);
  function startDrag(e: PointerEvent, which: 'explorer' | 'preview') {
    const sx = e.clientX, w0 = which === 'explorer' ? L.explorer.width : L.preview.width; const mv = (m: PointerEvent) => { const dx = m.clientX - sx; if (which === 'explorer') L.explorer.width = Math.min(700, Math.max(160, w0 + dx)); else L.preview.width = Math.min(1200, Math.max(200, w0 - dx)); };
    const up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); touch(); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up);
  }
  function keys(e: KeyboardEvent) {
    if (app.screen !== 'files') return; const c = e.ctrlKey || e.metaKey;
    if (c && e.shiftKey && e.key.toLowerCase() === 'f') { e.preventDefault(); L.explorer.visible = true; L.explorer.tab = 'search'; touch(); }
    else if (c && e.key.toLowerCase() === 'b') { e.preventDefault(); L.explorer.visible = !L.explorer.visible; touch(); }
    else if (c && e.shiftKey && e.key === 'M') { e.preventDefault(); L.maximized = !L.maximized; touch(); }
  }
</script>
<svelte:window onkeydown={keys} />
{#if !hasRepo}
  <div class="card pad"><h2>Files</h2><p class="muted">Select a repository first. The Files page opens files from the active repository only.</p><button class="btn primary" onclick={() => app.go('repositories')}>Go to Repositories</button></div>
{:else}
<div class="files" class:max={L.maximized}>
  <div class="tb" role="toolbar" aria-label="Editor tools">
    <button class="btn small icon" aria-label="Toggle explorer (Ctrl+B)" title="Show or hide the explorer (Ctrl+B)" aria-pressed={L.explorer.visible} onclick={() => { L.explorer.visible = !L.explorer.visible; touch(); }}><PanelLeft size={17} /></button>
    <button class="btn small icon" aria-label="Save (Ctrl+S)" title="Save (Ctrl+S)" disabled={!doc?.dirty} onclick={() => doc && files.save(doc.key)}><Save size={17} /></button>
    <button class="btn small icon" aria-label="Save all (Ctrl+Shift+S)" title="Save all (Ctrl+Shift+S)" disabled={!files.dirtyCount} onclick={() => files.saveAll()}><SaveAll size={17} /></button>
    <button class="btn small icon" aria-label="Undo" title="Undo (Ctrl+Z)" disabled={!doc || doc.kind !== 'text'} onclick={() => focusedGroup()?.trigger('undo')}><Undo2 size={17} /></button>
    <button class="btn small icon" aria-label="Redo" title="Redo (Ctrl+Y)" disabled={!doc || doc.kind !== 'text'} onclick={() => focusedGroup()?.trigger('redo')}><Redo2 size={17} /></button>
    <button class="btn small" disabled={!doc || doc.kind !== 'text'} title="Save this file and review it in Changes. Nothing is staged." onclick={commit}><GitCommitHorizontal size={16} /> Commit…</button>
    <button class="btn small icon" aria-label="Changes since last commit" title="Compare with the last commit" disabled={!doc || doc.kind !== 'text'} onclick={showDiff}><DiffIcon size={17} /></button>
    <button class="btn small icon" aria-label="File history" title="File history and restore" disabled={!doc || doc.kind === 'missing'} onclick={() => (files.historyPath = doc!.path)}><HistoryIcon size={17} /></button>
    <button class="btn small icon" aria-label="Find in file" title="Find (Ctrl+F)" disabled={!doc || doc.kind !== 'text'} onclick={() => focusedGroup()?.trigger('actions.find')}><Search size={17} /></button>
    <button class="btn small" disabled={!doc || doc.kind !== 'text'} title="Find and replace in this file (Ctrl+H)" onclick={() => focusedGroup()?.trigger('editor.action.startFindReplace')}>Replace</button>
    <span class="grow"></span>
    {#if md}
      <div class="seg" role="group" aria-label="Markdown view"><button class:on={L.preview.mode === 'editor'} aria-label="Editor only" title="Editor only" onclick={() => { L.preview.mode = 'editor'; touch(); }}><Pencil size={15} /></button><button class:on={L.preview.mode === 'split'} aria-label="Editor and preview" title="Editor and live preview" onclick={() => { L.preview.mode = 'split'; touch(); }}><Columns size={15} /></button><button class:on={L.preview.mode === 'preview'} aria-label="Preview only" title="Preview only" onclick={() => { L.preview.mode = 'preview'; touch(); }}><Eye size={15} /></button></div>
    {/if}
    <button class="btn small icon" aria-label="Split editor right" title="Split side by side" aria-pressed={L.split === 'horizontal'} onclick={() => setSplit('horizontal')}><Columns2 size={17} /></button>
    <button class="btn small icon" aria-label="Split editor down" title="Split top and bottom" aria-pressed={L.split === 'vertical'} onclick={() => setSplit('vertical')}><Rows2 size={17} /></button>
    <button class="btn small icon" aria-label={L.maximized ? 'Restore editor' : 'Maximize editor (Ctrl+Shift+M)'} title={L.maximized ? 'Restore editor' : 'Maximize editor (Ctrl+Shift+M)'} onclick={() => { L.maximized = !L.maximized; touch(); }}>{#if L.maximized}<Minimize2 size={17} />{:else}<Maximize2 size={17} />{/if}</button>
    <div class="rel"><button class="btn small icon" aria-label="Layouts" title="Layouts" onclick={() => (layoutMenu = !layoutMenu)}><LayoutDashboard size={17} /></button>
      {#if layoutMenu}<div class="menu" role="menu"><button role="menuitem" onclick={() => { layout.reset(); layoutMenu = false; }}><RotateCcw size={14} /> Reset to default</button><button role="menuitem" onclick={() => { nameDlg = true; layoutMenu = false; }}>Save current layout as…</button>
        {#each Object.keys(L.named) as n}<div class="nl"><button role="menuitem" onclick={() => { layout.applyNamed(n); layoutMenu = false; }}>{n}</button><button aria-label="Delete layout {n}" onclick={() => layout.deleteNamed(n)}>×</button></div>{/each}</div>{/if}</div>
  </div>
  {#if layout.warning}<div class="banner warn"><TriangleAlert size={16} /> {layout.warning}</div>{/if}
  {#if files.recovered.length}
    <div class="banner warn" role="alert"><TriangleAlert size={18} /><div class="grow"><b>Unsaved edits from a previous session were recovered.</b> Nothing was applied automatically.
      {#each files.recovered as r}<div class="rr"><code>{r.path}</code><button class="btn small" onclick={() => files.restoreBuffer(r.path)}>Restore edits</button><button class="btn small" onclick={() => files.discardBuffer(r.path)}>Discard</button></div>{/each}</div></div>
  {/if}
  <div class="main">
    {#if L.explorer.visible && !L.maximized}
      <aside class="side" style:width="{L.explorer.width}px">
        <div class="tabsx" role="tablist"><button role="tab" aria-selected={L.explorer.tab === 'files'} class:on={L.explorer.tab === 'files'} onclick={() => { L.explorer.tab = 'files'; touch(); }}><FolderTree size={15} /> Files</button><button role="tab" aria-selected={L.explorer.tab === 'search'} class:on={L.explorer.tab === 'search'} onclick={() => { L.explorer.tab = 'search'; touch(); }}><Search size={15} /> Search</button><button role="tab" aria-selected={L.explorer.tab === 'remote'} class:on={L.explorer.tab === 'remote'} onclick={() => { L.explorer.tab = 'remote'; touch(); }} title="Browse the repository on GitHub (read-only)"><Globe size={15} /> GitHub</button></div>
        {#if L.explorer.tab === 'files'}<FileExplorer />{:else if L.explorer.tab === 'remote'}<RemoteBrowser />{:else}<SearchPanel onopen={openAt} />{/if}
      </aside>
      <div class="gut" role="separator" aria-orientation="vertical" aria-label="Resize explorer" tabindex="0" onpointerdown={(e) => startDrag(e, 'explorer')}></div>
    {/if}
    <div class="center">
      <div class="eds" class:v={L.split === 'vertical'} style:display={mode === 'preview' ? 'none' : 'flex'}>
        <EditorGroup bind:this={g0} group={0} onstatus={(s) => (pos = s)} onscroll={fromEditor} />
        {#if L.split !== 'none'}<EditorGroup bind:this={g1} group={1} onstatus={(s) => (pos = s)} onscroll={fromEditor} />{/if}
      </div>
      {#if md && mode !== 'editor'}
        {#if mode === 'split'}<div class="gut" role="separator" aria-orientation="vertical" aria-label="Resize preview" tabindex="0" onpointerdown={(e) => startDrag(e, 'preview')}></div>{/if}
        <div class="pv" style:width={mode === 'split' ? `${L.preview.width}px` : undefined} style:flex={mode === 'preview' ? 1 : undefined}>
          <MarkdownPreview text={mdText} path={doc!.path} scrollRatio={ratio} onscroll={fromPreview} onlink={(p) => files.open(p)} />
        </div>
      {/if}
    </div>
  </div>
  <div class="sb" role="status">
    {#if doc}<span>{doc.path}</span>{#if doc.kind === 'text'}<span>{pos ? `Ln ${pos.line}, Col ${pos.col}${pos.sel ? ` (${pos.sel} selected)` : ''}` : ''}</span><span>{doc.encoding.toUpperCase()}</span><span>{doc.eol.toUpperCase()}</span>{@const ii = intelligenceOf(doc.path)}<span title={ii.note}>{ii.lang} · {ii.level === 'full' ? 'validation + completion' : ii.level === 'syntax' ? 'syntax checks' : 'highlighting only'}</span>{/if}{:else}<span>No file open</span>{/if}
    <span class="grow"></span>{#if files.dirtyCount}<span class="w">{files.dirtyCount} unsaved</span>{/if}
  </div>
</div>
{#if history}<FileHistoryDialog path={history} onclose={() => (files.historyPath = null)} />{/if}
{#if showD && doc}
  <Dialog title="{doc.path} vs last commit" onclose={() => (showD = false)} width={980}>{#if diff && diff.hunks.length}<DiffView {diff} mode="unified" />{:else}<div class="muted">{diffMsg || 'Loading…'}</div>{/if}<div class="muted small">Compares the saved file on disk. Save first to include recent edits.</div>
    {#snippet footer()}<button class="btn" onclick={() => (showD = false)}>Close</button>{/snippet}</Dialog>
{/if}
{#if nameDlg}
  <Dialog title="Save layout" onclose={() => (nameDlg = false)} width={420}><label class="label" for="ln">Layout name</label><input id="ln" class="field" bind:value={lname} onkeydown={(e) => { if (e.key === 'Enter' && lname.trim()) { layout.saveNamed(lname.trim()); nameDlg = false; lname = ''; } }} />
    {#snippet footer()}<button class="btn" onclick={() => (nameDlg = false)}>Cancel</button><button class="btn primary" disabled={!lname.trim()} onclick={() => { layout.saveNamed(lname.trim()); nameDlg = false; lname = ''; }}>Save</button>{/snippet}</Dialog>
{/if}
{/if}
<style>
  .files { display: flex; flex-direction: column; height: 100%; min-height: 0; border: 1px solid var(--border); border-radius: 8px; overflow: hidden; background: var(--bg-card, #0d1b2b); } .files.max { position: fixed; inset: 56px 0 0 56px; z-index: 20; border-radius: 0; height: auto; }
  .tb { display: flex; gap: 6px; align-items: center; padding: 6px 8px; border-bottom: 1px solid var(--border); flex-wrap: wrap; } .main { display: flex; flex: 1; min-height: 0; } .side { display: flex; flex-direction: column; border-right: 1px solid var(--border); min-width: 160px; } .gut { width: 5px; cursor: col-resize; background: transparent; } .gut:hover, .gut:focus { background: #1d7fd066; }
  .center { flex: 1; display: flex; min-width: 0; } .eds { flex: 1; min-width: 0; } .eds.v { flex-direction: column; } .pv { display: flex; min-width: 200px; border-left: 1px solid var(--border); }
  .tabsx { display: flex; border-bottom: 1px solid var(--border); } .tabsx button { flex: 1; display: flex; gap: 6px; justify-content: center; align-items: center; padding: 8px; background: none; border: none; color: var(--text-dim, #9fb1c3); border-bottom: 2px solid transparent; } .tabsx button.on { color: #fff; border-bottom-color: #1d7fd0; }
  .seg { display: flex; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; } .seg button { background: none; border: none; color: inherit; padding: 5px 9px; } .seg button.on { background: #1d7fd0; color: #fff; }
  .sb { display: flex; gap: 16px; padding: 4px 12px; border-top: 1px solid var(--border); font-size: 12.5px; color: var(--text-dim, #9fb1c3); } .w { color: var(--warn, #e6b450); } .rel { position: relative; }
  .menu { position: absolute; right: 0; top: 34px; background: var(--bg-card, #0d1b2b); border: 1px solid var(--border); border-radius: 6px; z-index: 30; min-width: 220px; padding: 4px; display: flex; flex-direction: column; } .menu button { background: none; border: none; color: inherit; text-align: left; padding: 7px 10px; border-radius: 4px; display: flex; gap: 6px; align-items: center; } .menu button:hover { background: var(--bg-hover); } .nl { display: flex; } .nl button:first-child { flex: 1; }
  .rr { display: flex; gap: 8px; align-items: center; margin-top: 4px; } .banner { margin: 6px 8px; } .pad { padding: 20px; } .small { font-size: 12px; margin-top: 6px; }
</style>
