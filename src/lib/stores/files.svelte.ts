import type * as Monaco from 'monaco-editor';
import { api } from '../api';
import { app } from './app.svelte';
import { layout } from './layout.svelte';
import { loadMonaco, languageOf, isImage } from '../files/monaco';
import { debounce } from '../format';

export interface Doc {
  key: string; repo: string; path: string; kind: 'text' | 'image' | 'binary' | 'large' | 'missing';
  encoding: string; eol: 'lf' | 'crlf' | 'mixed'; mtime: number; size: number; dirty: boolean;
  external: null | 'modified' | 'deleted'; error: string; note: string; latin1: boolean;
}
export interface Group { tabs: string[]; active: string | null }
interface RepoView { groups: [Group, Group]; activeGroup: 0 | 1; restored: boolean }

const keyOf = (repo: string, path: string) => `${repo}\u0000${path}`;
/** Everything Monaco-specific (models, view states) lives in plain maps so it is never wrapped by reactivity and survives panel/tab/layout changes. */
const models = new Map<string, Monaco.editor.ITextModel>();
const savedAlt = new Map<string, number>();
const viewStates = new Map<string, Monaco.editor.ICodeEditorViewState | null>();
export const modelOf = (key: string) => models.get(key) ?? null;
export const viewStateOf = (key: string) => viewStates.get(key) ?? null;
export const rememberView = (key: string, vs: Monaco.editor.ICodeEditorViewState | null) => { viewStates.set(key, vs); };

const EMPTY_VIEW: RepoView = { groups: [{ tabs: [], active: null }, { tabs: [], active: null }], activeGroup: 0, restored: true };
class FilesState {
  docs = $state<Record<string, Doc>>({});
  views = $state<Record<string, RepoView>>({});
  recovered = $state<{ path: string; text: string; base_mtime_ms: number | null }[]>([]);
  /** bumps when a model's text changes (for preview/problems consumers) */
  textRev = $state(0);
  /** Explorer clipboard for Cut/Copy/Paste (file operations only; the OS clipboard is not used for files). */
  clip = $state<null | { repo: string; path: string; kind: 'file' | 'dir'; cut: boolean }>(null);
  /** Requests from menus to page-level UI. */
  historyPath = $state<string | null>(null);
  searchScope = $state('');
  private monaco: typeof Monaco | null = null;
  private poll: ReturnType<typeof setInterval> | null = null;

  get repo() { return app.activeId; }
  /** Read-only accessor (safe inside templates and $derived). Use ensureView() before mutating. */
  get view(): RepoView | null { const r = this.repo; if (!r) return null; return this.views[r] ?? EMPTY_VIEW; }
  ensureView(): RepoView | null {
    const r = this.repo; if (!r) return null;
    if (!this.views[r]) this.views[r] = { groups: [{ tabs: [], active: null }, { tabs: [], active: null }], activeGroup: 0, restored: false };
    return this.views[r];
  }
  get active(): Doc | null { const v = this.view; const k = v?.groups[v.activeGroup].active; return k ? this.docs[k] ?? null : null; }
  docsOfRepo = $derived(Object.values(this.docs).filter((d) => d.repo === this.repo));
  dirtyDocs = $derived(Object.values(this.docs).filter((d) => d.dirty));
  dirtyCount = $derived(this.dirtyDocs.length);

  async ensureMonaco() { this.monaco ??= await loadMonaco(); return this.monaco; }

  /** Restore this repository's tabs (once per session) and offer recovery of unsaved buffers from a previous run. */
  async restore() {
    const repo = this.repo, v = this.ensureView(); if (!repo || !v || v.restored) return;
    v.restored = true;
    const saved = layout.data.workspaces[repo];
    if (saved) {
      for (const gi of [0, 1] as const) for (const p of saved.tabs[gi]) { await this.openIn(p, gi, false); }
      for (const gi of [0, 1] as const) { const a = saved.active[gi]; if (a && v.groups[gi].tabs.includes(keyOf(repo, a))) v.groups[gi].active = keyOf(repo, a); }
      if (layout.data.split === 'none') { v.groups[0].tabs.push(...v.groups[1].tabs.filter((k) => !v.groups[0].tabs.includes(k))); v.groups[1].tabs = []; v.groups[1].active = null; }
    }
    try { this.recovered = (await api.fs.recoveryList(repo)).buffers.filter((b) => b.repo === repo).map((b) => ({ path: b.path, text: b.text, base_mtime_ms: b.base_mtime_ms })); } catch { this.recovered = []; }
    this.startPolling();
  }
  persistTabs = debounce(() => {
    for (const [repo, v] of Object.entries(this.views)) {
      const strip = (g: Group) => g.tabs.map((k) => this.docs[k]?.path).filter((p): p is string => !!p);
      const act = (g: Group) => (g.active ? this.docs[g.active]?.path ?? null : null);
      layout.data.workspaces[repo] = { tabs: [strip(v.groups[0]), strip(v.groups[1])], active: [act(v.groups[0]), act(v.groups[1])], view: layout.data.workspaces[repo]?.view ?? {} };
    }
    layout.touch();
  }, 400);

  async openIn(path: string, group: 0 | 1, activate = true): Promise<Doc | null> {
    const repo = this.repo, v = this.ensureView(); if (!repo || !v) return null;
    const key = keyOf(repo, path);
    let doc = this.docs[key];
    if (!doc) doc = await this.load(repo, path, key);
    const g = v.groups[group];
    if (!g.tabs.includes(key)) g.tabs.push(key);
    if (activate) { g.active = key; v.activeGroup = group; }
    this.persistTabs();
    return doc;
  }
  open(path: string) { return this.openIn(path, this.view?.activeGroup ?? 0); }

  private async load(repo: string, path: string, key: string): Promise<Doc> {
    const base: Doc = { key, repo, path, kind: 'text', encoding: 'utf-8', eol: 'lf', mtime: 0, size: 0, dirty: false, external: null, error: '', note: '', latin1: false };
    if (isImage(path)) { this.docs[key] = { ...base, kind: 'image' }; return this.docs[key]; }
    try {
      const r = await api.fs.read(repo, path);
      if (r.too_large) { this.docs[key] = { ...base, kind: 'large', size: r.size, mtime: r.mtime_ms, note: r.note }; return this.docs[key]; }
      if (r.binary) { this.docs[key] = { ...base, kind: 'binary', size: r.size, mtime: r.mtime_ms }; return this.docs[key]; }
      const monaco = await this.ensureMonaco();
      const uri = monaco.Uri.parse(`cindrix://${encodeURIComponent(repo)}/${path.split('/').map(encodeURIComponent).join('/')}`);
      const model = monaco.editor.getModel(uri) ?? monaco.editor.createModel(r.text, languageOf(path), uri);
      models.set(key, model); savedAlt.set(key, model.getAlternativeVersionId());
      const doc: Doc = { ...base, encoding: r.encoding, eol: r.eol, mtime: r.mtime_ms, size: r.size, latin1: r.latin1_fallback, note: r.eol === 'mixed' ? 'This file mixes Windows and Unix line endings; saving normalizes them to the dominant style.' : r.latin1_fallback ? 'This file is not UTF-8; it was opened as Windows-1252/Latin-1 text and will be saved the same way.' : '' };
      this.docs[key] = doc;
      model.onDidChangeContent(() => { this.syncDirty(key); this.textRev++; this.autosaveRecovery(key); });
      const rec = this.recovered.find((b) => b.path === path); if (rec) { /* offered via banner, never applied silently */ }
      return this.docs[key];
    } catch (e) {
      this.docs[key] = { ...base, kind: 'missing', error: (e as { message?: string }).message ?? 'The file could not be opened.' }; return this.docs[key];
    }
  }
  private syncDirty(key: string) { const m = models.get(key), d = this.docs[key]; if (m && d) d.dirty = m.getAlternativeVersionId() !== savedAlt.get(key); }
  private recTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private autosaveRecovery(key: string) {
    clearTimeout(this.recTimers.get(key));
    this.recTimers.set(key, setTimeout(() => {
      const d = this.docs[key], m = models.get(key); if (!d || !m) return;
      if (d.dirty) void api.fs.recoverySave(d.repo, d.path, m.getValue(), d.mtime).catch(() => {}); else void api.fs.recoveryClear(d.repo, d.path).catch(() => {});
    }, 1500));
  }
  activate(key: string, group: 0 | 1) { const v = this.ensureView(); if (!v) return; v.groups[group].active = key; v.activeGroup = group; this.persistTabs(); }
  textOf(key: string) { return models.get(key)?.getValue() ?? ''; }

  async save(key: string, overwrite = false): Promise<boolean> {
    const d = this.docs[key], m = models.get(key); if (!d || !m) return false;
    try {
      const r = await api.fs.write(d.repo, d.path, m.getValue(), { encoding: d.encoding, expected_mtime_ms: d.mtime, expected_size: d.size, overwrite });
      d.mtime = r.mtime_ms; d.size = r.size; d.external = null; savedAlt.set(key, m.getAlternativeVersionId()); this.syncDirty(key);
      void api.fs.recoveryClear(d.repo, d.path).catch(() => {}); app.rev++; void app.refreshStatus();
      return true;
    } catch (e) {
      const k = (e as { kind?: string }).kind;
      if (k === 'modified_externally') d.external = 'modified'; else if (k === 'deleted_externally') d.external = 'deleted';
      app.fail(e); return false;
    }
  }
  async saveAll(): Promise<boolean> { let ok = true; for (const d of this.dirtyDocs) ok = (await this.save(d.key)) && ok; return ok; }

  async reload(key: string) {
    const d = this.docs[key], m = models.get(key); if (!d || !m) return;
    try {
      const r = await api.fs.read(d.repo, d.path); if (r.binary || r.too_large) return;
      m.setValue(r.text); savedAlt.set(key, m.getAlternativeVersionId()); d.mtime = r.mtime_ms; d.size = r.size; d.encoding = r.encoding; d.eol = r.eol; d.external = null; this.syncDirty(key);
      void api.fs.recoveryClear(d.repo, d.path).catch(() => {});
    } catch (e) { app.fail(e); }
  }
  keepMine(key: string) { const d = this.docs[key]; if (d) { d.external = null; d.mtime = 0; } /* next save will ask to overwrite */ }

  isDirty(key: string) { return !!this.docs[key]?.dirty; }
  /** Remove a tab from a group. The document (model, undo history) is disposed only when no group shows it. */
  closeTab(key: string, group: 0 | 1) {
    const v = this.view; if (!v) return; const g = v.groups[group];
    const i = g.tabs.indexOf(key); if (i < 0) return;
    g.tabs.splice(i, 1); if (g.active === key) g.active = g.tabs[Math.min(i, g.tabs.length - 1)] ?? null;
    if (!v.groups[0].tabs.includes(key) && !v.groups[1].tabs.includes(key)) this.dispose(key, true);
    if (layout.data.split !== 'none' && !v.groups[1].tabs.length) { layout.data.split = 'none'; v.activeGroup = 0; layout.touch(); }
    this.persistTabs();
  }
  private dispose(key: string, discard: boolean) {
    const m = models.get(key); const d = this.docs[key];
    if (discard && d?.dirty) void api.fs.recoveryClear(d.repo, d.path).catch(() => {});
    m?.dispose(); models.delete(key); savedAlt.delete(key); viewStates.delete(key); delete this.docs[key];
  }
  /** After a rename/move in the explorer, keep open documents attached to their new path. */
  async renamed(from: string, to: string) {
    for (const d of Object.values(this.docs)) {
      if (d.repo !== this.repo || !(d.path === from || d.path.startsWith(from + '/'))) continue;
      const np = to + d.path.slice(from.length); const nk = keyOf(d.repo, np);
      const text = models.get(d.key)?.getValue(); const wasDirty = d.dirty;
      for (const v of Object.values(this.views)) for (const g of v.groups) { g.tabs = g.tabs.map((k) => (k === d.key ? nk : k)); if (g.active === d.key) g.active = nk; }
      this.dispose(d.key, false); const nd = await this.load(d.repo, np, nk);
      if (wasDirty && text !== undefined) { models.get(nk)?.setValue(text); this.syncDirty(nk); void nd; }
    }
    this.persistTabs();
  }
  closeAllUnder(path: string) { for (const d of Object.values(this.docs)) if (d.repo === this.repo && (d.path === path || d.path.startsWith(path + '/'))) for (const gi of [0, 1] as const) this.closeTab(d.key, gi); }

  async restoreBuffer(path: string) {
    const rec = this.recovered.find((b) => b.path === path); if (!rec) return;
    const doc = await this.open(path); if (doc && models.get(doc.key)) { models.get(doc.key)!.setValue(rec.text); this.syncDirty(doc.key); }
    this.recovered = this.recovered.filter((b) => b.path !== path);
  }
  async discardBuffer(path: string) { if (this.repo) await api.fs.recoveryClear(this.repo, path).catch(() => {}); this.recovered = this.recovered.filter((b) => b.path !== path); }

  // ---- external modification detection
  startPolling() { if (this.poll) return; this.poll = setInterval(() => { if (document.visibilityState === 'visible' && app.screen === 'files') void this.checkExternal(); }, 3000); window.addEventListener('focus', () => { if (app.screen === 'files') void this.checkExternal(); }); }
  async checkExternal() {
    const repo = this.repo; if (!repo) return;
    const open = this.docsOfRepo.filter((d) => d.kind === 'text' || d.kind === 'image' || d.kind === 'binary'); if (!open.length) return;
    let res; try { res = await api.fs.stat(repo, open.map((d) => d.path)); } catch { return; }
    for (const f of res.files) {
      const d = this.docs[keyOf(repo, f.path)]; if (!d) continue;
      if (!f.exists) { if (d.kind === 'text' && d.external !== 'deleted') d.external = 'deleted'; continue; }
      if (f.mtime_ms === d.mtime && f.size === d.size) { if (d.external === 'deleted') d.external = null; continue; }
      if (d.kind !== 'text') { d.mtime = f.mtime_ms ?? 0; d.size = f.size ?? 0; app.rev++; continue; }
      if (!d.dirty) { await this.reload(d.key); app.toast('info', `${d.path} changed outside the app and was reloaded.`, 'You had no unsaved edits in it.'); }
      else d.external = 'modified';
    }
  }
}
export const files = new FilesState();
