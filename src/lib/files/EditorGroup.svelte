<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte';
  import type * as Monaco from 'monaco-editor';
  import { X, Circle, TriangleAlert, FileWarning } from '@lucide/svelte';
  import { files, modelOf, rememberView, viewStateOf, type Doc } from '../stores/files.svelte';
  import { layout } from '../stores/layout.svelte';
  import { app } from '../stores/app.svelte';
  import { fileName } from '../format';
  import ImageViewer from './ImageViewer.svelte';
  import { intelligenceOf } from './monaco';
  import { api } from '../api';
  import { exts } from '../stores/extensions.svelte';
  import { COMMANDS, DEFAULT_EDITOR, chordFor, eventChord, monacoOptions, monacoTheme } from './editorConfig';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import { ctx } from '../stores/contextmenu.svelte';
  import { runtime } from '../host/runtime';
  import { absolutePath } from './pathops';
  let { group, onstatus, onscroll }: { group: 0 | 1; onstatus?: (s: { line: number; col: number; sel: number } | null) => void; onscroll?: (ratio: number) => void } = $props();
  let host: HTMLDivElement; let editor: Monaco.editor.IStandaloneCodeEditor | null = null; let monaco: typeof Monaco | null = null;
  const g = $derived(files.view?.groups[group] ?? { tabs: [], active: null });
  const doc = $derived<Doc | null>(g.active ? files.docs[g.active] ?? null : null);
  let closing = $state<{ key: string } | null>(null);
  let shownKey: string | null = null;
  const gitLetter = (path: string) => { const c = app.status?.changes.find((x) => x.path === path); return !c ? '' : c.conflicted ? '!' : (c.staged !== 'none' ? c.staged : c.unstaged)[0].toUpperCase(); };

  const E = $derived(app.prefs?.editor ?? DEFAULT_EDITOR);
  async function run(id: string) {
    const d = doc; const c = COMMANDS.find((x) => x.id === id); if (!editor || !c) return;
    if (id === 'save') { if (!d) return; if (E.format_on_save) { try { await editor.getAction('editor.action.formatDocument')?.run(); } catch { /* no formatter for this language: save as is */ } } void files.save(d.key); }
    else if (id === 'saveAll') void files.saveAll();
    else if (id === 'toggleWordWrap') { if (app.prefs) void api.app.updatePrefs({ editor: { ...E, word_wrap: E.word_wrap === 'off' ? 'on' : 'off' } }).then((r) => { app.prefs = r; }); }
    else if (c.monacoAction) void editor.getAction(c.monacoAction)?.run();
  }
  onMount(async () => {
    monaco = await files.ensureMonaco();
    await exts.load(E.disabled_extensions); exts.apply(monaco);
    editor = monaco.editor.create(host, {
      automaticLayout: true, folding: true, matchBrackets: 'always', autoIndent: 'full', multiCursorModifier: 'alt', scrollBeyondLastLine: false, mouseWheelZoom: true, model: null, 'semanticHighlighting.enabled': true, quickSuggestions: true,
      ...monacoOptions(E), theme: monacoTheme(E.theme),
    });
    editor.onDidScrollChange(() => { if (!editor) return; const max = editor.getScrollHeight() - editor.getLayoutInfo().height; onscroll?.(max > 0 ? editor.getScrollTop() / max : 0); });
    editor.onDidFocusEditorText(() => { const v = files.ensureView(); if (v) v.activeGroup = group; });
    editor.onDidChangeCursorPosition((e) => { const s = editor!.getSelection(); onstatus?.({ line: e.position.lineNumber, col: e.position.column, sel: s ? editor!.getModel()?.getValueInRange(s).length ?? 0 : 0 }); });
    // Keyboard shortcuts are configurable (Settings > Editor): one dispatcher handles every editor command so rebinding is exact.
    editor.onKeyDown((ke) => {
      const chord = eventChord(ke.browserEvent); if (!chord) return;
      const custom = E.keybindings; const hit = COMMANDS.find((c) => chordFor(c, custom).toLowerCase() === chord.toLowerCase());
      const orphan = !hit && COMMANDS.find((c) => custom[c.id] && c.default.toLowerCase() === chord.toLowerCase() && !COMMANDS.some((o) => chordFor(o, custom).toLowerCase() === chord.toLowerCase()));
      if (hit) { ke.preventDefault(); ke.stopPropagation(); void run(hit.id); } else if (orphan) { ke.preventDefault(); ke.stopPropagation(); /* the old default of a rebound command does nothing */ }
    });
    // Standard IDE entries in the editor's right-click menu, next to Monaco's own (Cut/Copy/Paste, Go to Definition, Format, Command Palette).
    const add = (id: string, label: string, order: number, run: (ed: Monaco.editor.ICodeEditor) => void) => editor!.addAction({ id, label, contextMenuGroupId: '9_cindrix', contextMenuOrder: order, run });
    add('sc.undo', 'Undo', 1, (ed) => { ed.focus(); ed.trigger('menu', 'undo', null); });
    add('sc.redo', 'Redo', 2, (ed) => { ed.focus(); ed.trigger('menu', 'redo', null); });
    add('sc.selectAll', 'Select All', 3, (ed) => { ed.focus(); ed.trigger('menu', 'selectAll', null); });
    add('sc.find', 'Find', 4, (ed) => void ed.getAction('actions.find')?.run());
    add('sc.replace', 'Replace', 5, (ed) => void ed.getAction('editor.action.startFindReplace')?.run());
    add('sc.formatSel', 'Format Selection', 6, (ed) => void ed.getAction('editor.action.formatSelection')?.run());
    add('sc.copyPath', 'Copy File Path', 7, () => { const d = doc; if (d) void navigator.clipboard?.writeText(absolutePath(app.active?.local_path ?? '', d.path)); });
    show();
  });
  onDestroy(() => { stash(); editor?.dispose(); editor = null; });
  function stash() { if (editor && shownKey) rememberView(shownKey, editor.saveViewState()); }
  function show() {
    if (!editor) return;
    const key = doc?.kind === 'text' ? doc.key : null;
    if (key === shownKey && editor.getModel() === (key ? modelOf(key) : null)) return;
    stash(); shownKey = key;
    const m = key ? modelOf(key) : null;
    editor.setModel(m);
    if (m && key) { const vs = viewStateOf(key); if (vs) editor.restoreViewState(vs); editor.focus(); }
  }
  $effect(() => { doc?.key; doc?.kind; untrack(() => show()); });
  $effect(() => { const d = E.disabled_extensions.join(','); void d; if (monaco && editor) void exts.load(E.disabled_extensions).then(() => exts.apply(monaco!)); });
  $effect(() => { const e = E; if (monaco && editor) { editor.updateOptions(monacoOptions(e)); monaco.editor.setTheme(monacoTheme(e.theme)); } });
  export function setRatio(r: number) { if (!editor) return; const max = editor.getScrollHeight() - editor.getLayoutInfo().height; if (max > 0 && Math.abs(editor.getScrollTop() / max - r) > 0.02) editor.setScrollTop(r * max); }
  export function focusEditor() { editor?.focus(); }
  export function trigger(action: string) { editor?.focus(); void editor?.getAction(action)?.run(); }
  export function reveal(line: number, col: number, len = 0) { if (!editor) return; editor.revealLineInCenter(line); editor.setSelection({ startLineNumber: line, startColumn: col, endLineNumber: line, endColumn: col + len }); editor.focus(); }

  /** Close several tabs; if any have unsaved edits, ask once (save all, discard, or cancel). */
  let closingMany = $state<null | string[]>(null);
  function closeMany(keys: string[]) {
    if (!keys.length) return;
    if (keys.some((k) => files.isDirty(k))) closingMany = keys; else for (const k of keys) files.closeTab(k, group);
  }
  async function saveAndCloseMany() { const ks = closingMany!; closingMany = null; for (const k of ks) { if (files.isDirty(k) && !(await files.save(k))) return; files.closeTab(k, group); } }
  function discardCloseMany() { const ks = closingMany!; closingMany = null; for (const k of ks) files.closeTab(k, group); }
  function tabMenu(e: MouseEvent, k: string) {
    const d = files.docs[k]; if (!d) return; const tabs = g.tabs; const i = tabs.indexOf(k); const split = layout.data.split !== 'none';
    const other: 0 | 1 = group === 0 ? 1 : 0;
    ctx.open(e, [
      { label: 'Close', onclick: () => tryClose(k) },
      { label: 'Close Others', disabled: tabs.length < 2, onclick: () => closeMany(tabs.filter((x) => x !== k)) },
      { label: 'Close to the Right', disabled: i >= tabs.length - 1, onclick: () => closeMany(tabs.slice(i + 1)) },
      { label: 'Close All', onclick: () => closeMany([...tabs]) },
      { divider: true },
      { label: 'Save', hint: 'Ctrl+S', disabled: !d.dirty, onclick: () => void files.save(k) },
      { divider: true },
      { label: split ? 'Move to the Other Group' : 'Split Right', onclick: () => { if (!split) layout.data.split = 'horizontal'; void files.openIn(d.path, other); files.closeTab(k, group); layout.touch(); } },
      { label: 'Split Down', disabled: split && layout.data.split === 'vertical', onclick: () => { layout.data.split = 'vertical'; void files.openIn(d.path, other); layout.touch(); } },
      { divider: true },
      { label: 'Copy Path', onclick: () => void navigator.clipboard?.writeText(absolutePath(app.active?.local_path ?? '', d.path)) },
      { label: 'Copy Relative Path', onclick: () => void navigator.clipboard?.writeText(d.path) },
      { label: 'Reveal in File Explorer', onclick: () => runtime().host.reveal(absolutePath(app.active?.local_path ?? '', d.path)).catch(app.fail) },
      { label: 'File History…', onclick: () => (files.historyPath = d.path) },
    ], 'Tab actions');
  }
  function tryClose(key: string) { if (files.isDirty(key)) closing = { key }; else files.closeTab(key, group); }
  async function saveAndClose() { const k = closing!.key; closing = null; if (await files.save(k)) files.closeTab(k, group); }
  function discardAndClose() { const k = closing!.key; closing = null; files.closeTab(k, group); }
</script>
<div class="grp" class:focus={files.view?.activeGroup === group && layout.data.split !== 'none'}>
  <div class="tabs" role="tablist" aria-label="Open files {group === 0 ? '(left or top)' : '(right or bottom)'}">
    {#each g.tabs as k (k)}
      {@const d = files.docs[k]}
      {#if d}
        <div class="tab" class:active={g.active === k} role="tab" aria-selected={g.active === k} title={d.path} tabindex="0" onclick={() => files.activate(k, group)} onkeydown={(e) => { if (e.key === 'Enter') files.activate(k, group); }} oncontextmenu={(e) => { files.activate(k, group); tabMenu(e, k); }} onauxclick={(e) => { if (e.button === 1) tryClose(k); }}>
          <span class="nm">{fileName(d.path)}</span>
          {#if gitLetter(d.path)}<span class="gl g{gitLetter(d.path)}" title="Git status">{gitLetter(d.path)}</span>{/if}
          {#if d.dirty}<span class="dot" title="Unsaved changes" aria-label="Unsaved changes"><Circle size={9} fill="currentColor" /></span>{/if}
          <button class="x" aria-label="Close {d.path}" onclick={(e) => { e.stopPropagation(); tryClose(k); }}><X size={14} /></button>
        </div>
      {/if}
    {/each}
  </div>
  {#if doc?.external}
    <div class="banner warn" role="alert"><TriangleAlert size={18} /><div class="grow">{doc.external === 'deleted' ? `${doc.path} was deleted or moved outside the app.` : `${doc.path} was changed outside the app while you have unsaved edits.`}</div>
      {#if doc.external === 'modified'}<button class="btn small" onclick={() => files.reload(doc.key)}>Load the disk version</button>{/if}
      <button class="btn small" onclick={() => files.keepMine(doc.key)}>{doc.external === 'deleted' ? 'Keep editing' : 'Keep my version'}</button></div>
  {/if}
  {#if doc?.note && doc.kind === 'text'}<div class="note" title={doc.note}><FileWarning size={14} /> {doc.note}</div>{/if}
  <div class="body">
    <div class="ed" bind:this={host} class:hide={!doc || doc.kind !== 'text'}></div>
    {#if !doc}<div class="empty"><b>No file open</b><span>Choose a file in the explorer, or use the Search tab to find text across the repository.</span></div>
    {:else if doc.kind === 'image'}<ImageViewer {doc} />
    {:else if doc.kind === 'binary'}<div class="empty"><b>{fileName(doc.path)}</b><span>This is a binary file ({(doc.size / 1024).toFixed(1)} KB). It cannot be edited as text.</span></div>
    {:else if doc.kind === 'large'}<div class="empty"><b>{fileName(doc.path)}</b><span>{doc.note}</span></div>
    {:else if doc.kind === 'missing'}<div class="empty"><b>Could not open {fileName(doc.path)}</b><span>{doc.error}</span><button class="btn small" onclick={() => { const k = doc.key; files.closeTab(k, group); }}>Close tab</button></div>{/if}
  </div>
</div>
{#if closingMany}
  {@const n = closingMany.filter((k) => files.isDirty(k)).length}
  <ConfirmDialog title="{n} file{n === 1 ? '' : 's'} with unsaved changes" confirmLabel="Save all and close" danger={false} onconfirm={saveAndCloseMany} oncancel={() => (closingMany = null)}>
    Your edits are not saved yet. <button class="lnk" onclick={discardCloseMany}>Close without saving</button> discards them permanently.
  </ConfirmDialog>
{/if}
{#if closing}
  {@const d = files.docs[closing.key]}
  <ConfirmDialog title="Save changes to {d ? fileName(d.path) : 'this file'}?" confirmLabel="Save and close" danger={false} onconfirm={saveAndClose} oncancel={() => (closing = null)}>
    Your edits are not saved yet. <button class="lnk" onclick={discardAndClose}>Close without saving</button> discards them permanently.
  </ConfirmDialog>
{/if}
<style>
  .grp { display: flex; flex-direction: column; min-width: 0; min-height: 0; flex: 1; border: 1px solid transparent; } .grp.focus { border-color: #1d7fd055; }
  .tabs { display: flex; overflow-x: auto; background: var(--bg-panel); border-bottom: 1px solid var(--border); min-height: 36px; scrollbar-width: thin; }
  .tab { display: flex; align-items: center; gap: 6px; padding: 0 8px 0 12px; border-right: 1px solid var(--border); color: var(--text-dim, #9fb1c3); cursor: pointer; white-space: nowrap; font-size: 13.5px; }
  .tab.active { background: #0b1624; color: #fff; box-shadow: inset 0 2px 0 #1d7fd0; } .tab:hover { background: var(--bg-hover); }
  .x { background: none; border: none; color: inherit; display: grid; place-items: center; width: 20px; height: 20px; border-radius: 4px; } .x:hover { background: #ffffff22; }
  .dot { color: var(--warn, #e6b450); display: grid; } .gl { font-size: 11px; font-weight: 700; } .gM { color: #e6b450; } .gA, .gU { color: #4ec98a; } .gD { color: #e0626b; } .gR { color: #4db3ff; } .g\! { color: #e0626b; }
  .banner { margin: 6px; } .note { font-size: 12.5px; padding: 4px 10px; color: var(--warn, #e6b450); display: flex; gap: 6px; align-items: center; }
  .body { position: relative; flex: 1; min-height: 0; display: flex; } .ed { flex: 1; min-width: 0; } .ed.hide { visibility: hidden; position: absolute; inset: 0; }
  .empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; color: var(--text-dim, #9fb1c3); text-align: center; padding: 20px; }
  .lnk { background: none; border: none; color: var(--primary-hover); text-decoration: underline; padding: 0; }
</style>
