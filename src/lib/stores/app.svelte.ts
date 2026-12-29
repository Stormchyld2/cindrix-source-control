import { api } from '../api';
import { friendly, errKind } from '../errors';
import { runtime } from '../host/runtime';
import type { AppInfo, GithubStatus, MappingSummary, Preferences, RemoteRepoList, RepoStatus } from '../types';

export type Screen = 'repositories' | 'files' | 'changes' | 'environment' | 'testing' | 'history' | 'branches' | 'actions' | 'releases' | 'settings';
export interface Toast { id: number; kind: 'success' | 'error' | 'info' | 'warning'; title: string; hint?: string; screen?: string; scope?: string; count?: number }
/** A kept record of every notification, so an error that was dismissed or timed out can still be read (Notification history). */
export interface NoteRec { id: number; at: number; kind: Toast['kind']; title: string; hint?: string; code?: string; detail?: string; count: number }
const TRANSIENT = new Set(['offline', 'network', 'rate_limited', 'timeout', 'cancelled']);
export interface BusyOp { id: string; label: string; cancellable: boolean }

let seq = 1;

class AppState {
  ready = $state(false);
  screen = $state<Screen>('repositories');
  info = $state<AppInfo | null>(null);
  prefs = $state<Preferences | null>(null);
  gh = $state<GithubStatus | null>(null);
  mappings = $state<MappingSummary[]>([]);
  gitMissing = $state(false);
  activeId = $state<string | null>(null);
  status = $state<RepoStatus | null>(null);
  statusError = $state<string | null>(null);
  remoteList = $state<RemoteRepoList | null>(null);
  toasts = $state<Toast[]>([]);
  busy = $state<BusyOp[]>([]);
  online = $state(true);
  settingsWarning = $state<string | null>(null);
  lastRefresh = $state<number>(0);
  /** bumps whenever repository content changes so screens reload. */
  rev = $state(0);
  /** A file the Changes page should select when it opens (set by the Files page Commit action). */
  pendingSelect = $state<string | null>(null);

  active = $derived(this.mappings.find((m) => m.id === this.activeId) ?? null);
  changeCount = $derived(this.status?.changes.length ?? this.active?.changes ?? 0);
  conflictCount = $derived(this.status?.changes.filter((c) => c.conflicted).length ?? 0);

  private timer: ReturnType<typeof setInterval> | null = null;

  async boot() {
    this.online = typeof navigator === 'undefined' ? true : navigator.onLine;
    if (typeof window !== 'undefined') {
      window.addEventListener('online', () => { this.online = true; });
      window.addEventListener('offline', () => { this.online = false; });
      window.addEventListener('focus', () => { void this.autoRefresh(); });
    }
    await Promise.all([this.loadInfo(), this.refreshMappings()]);
    void this.refreshGithub();
    this.ready = true;
    this.timer = setInterval(() => { if (!this.busy.length) void this.autoRefresh(); }, 5000);
  }

  async loadInfo() {
    this.info = await api.app.info();
    this.gitMissing = !this.info.git.installed;
    const st = await api.app.settings();
    this.prefs = st.settings.preferences; this.settingsWarning = st.warning ?? this.info.settings_warning;
  }

  async refreshGithub(feedback = false) {
    try { this.gh = await api.github.status(); } catch (e) { this.gh = { connected: false, state: 'offline', message: friendly(e).title }; }
    if (feedback) this.githubFeedback();
    return this.gh;
  }

  /** Tell the user what a manual GitHub check found. Never silent. */
  githubFeedback() {
    const g = this.gh; if (!g) return;
    const who = g.account?.login ?? 'your account';
    if (g.state === 'connected') this.toast('success', g.recovered ? `Recovered your saved GitHub sign-in as ${who}.` : `GitHub API reachable: connected as ${who}.`, g.recovered ? 'The token in secure storage was still valid, so you did not need to enter it again.' : undefined);
    else if (g.state === 'rate_limited') this.toast('warning', 'GitHub is connected but its rate limit was reached.', 'It resets automatically.');
    else if (g.state === 'disconnected') this.toast('info', 'Not connected to GitHub.', 'Local Git works without an account. Connect in Settings > GitHub.', 'settings');
    else this.toast('warning', g.message ?? 'GitHub could not be checked.', g.state === 'offline' ? 'Your saved token is kept. Local work is unaffected.' : 'Open Settings > GitHub to fix this.', g.state === 'offline' ? undefined : 'settings');
  }

  private mapSeq = 0;
  async refreshMappings() {
    const my = ++this.mapSeq;
    try {
      const r = await api.mapping.list();
      if (my !== this.mapSeq) return; // a newer request is (or was) in flight: never apply an older answer
      this.mappings = r.mappings;
      this.gitMissing = !!r.git_missing;
      if (this.activeId === null && this.prefs?.restore_last_workspace !== false) this.activeId = r.active;
      if (this.activeId && !r.mappings.some((m) => m.id === this.activeId)) this.activeId = null;
      this.clearScope('mappings');
    } catch (e) { this.fail(e, 'mappings'); }
  }

  /** Switch the active repository. The host may veto (unsaved edits) so work is never silently discarded. */
  async setActive(id: string | null): Promise<boolean> {
    if (id === this.activeId) return true;
    const target = this.mappings.find((m) => m.id === id);
    if (id && !(await runtime().host.confirmProjectSwitch(target?.display_name ?? ''))) return false;
    this.activeId = id; this.status = null; this.statusError = null;
    await api.mapping.setActive(id).catch(() => {});
    await this.refreshStatus();
    return true;
  }

  private inFlight: string | null = null;
  private lastAuto = 0;
  /** Scheduled/automatic refresh (timer and window focus). Honors the Auto-refresh setting, never overlaps itself
   *  and is rate-limited, so focus changes cannot trigger refresh loops. Manual refreshes call refreshStatus directly. */
  async autoRefresh() {
    if (!this.prefs?.auto_refresh || document.visibilityState !== 'visible' || this.inFlight !== null) return;
    if (Date.now() - this.lastAuto < 4000) return;
    this.lastAuto = Date.now();
    await this.refreshStatus();
  }

  /** Status refresh with "never show a result older than the last change" semantics.
   *  Root cause of the stale status after local commits: an automatic refresh that was already in flight when a commit
   *  finished made the post-commit refresh return immediately, and then the older (pre-commit) answer overwrote the view.
   *  Now a request that arrives while one is in flight marks the data dirty and waits; the loop re-reads until a read
   *  started after the last request completes, and only that newest result is applied. */
  private flight: Promise<void> | null = null; private dirty = false;
  refreshStatus(): Promise<void> {
    const id = this.activeId;
    if (!id) { this.status = null; return Promise.resolve(); }
    if (this.flight && this.inFlight === id) { this.dirty = true; return this.flight; }
    this.inFlight = id;
    const run = async () => {
      try {
        let again = true;
        while (again) {
          this.dirty = false;
          let s: RepoStatus | null = null; let err: unknown = null;
          try { s = await api.repo.status(id); } catch (e) { err = e; }
          if (id !== this.activeId) return;
          if (this.dirty) continue; // something changed while reading: this answer may be stale, read again
          again = false;
          if (err) { this.statusError = friendly(err).title; this.status = null; } else { this.status = s; this.statusError = null; this.lastRefresh = Date.now(); this.clearScope('status'); }
        }
      } finally { if (this.inFlight === id) this.inFlight = null; this.flight = null; }
    };
    this.flight = run(); return this.flight;
  }

  async changed() {
    this.rev++;
    await Promise.all([this.refreshStatus(), this.refreshMappings()]);
  }

  moduleOn(id: string) { return !(this.prefs?.disabled_modules ?? []).includes(id); }
  go(s: Screen) { this.screen = s; void api.app.updatePrefs({ last_screen: s }).catch(() => {}); }

  /** Recent notifications (newest first, max 100). Diagnostic text only: messages are already redacted by the engine. */
  history = $state<NoteRec[]>([]);
  unreadErrors = $state(0);
  private timers = new Map<number, ReturnType<typeof setTimeout>>();

  /** Show a notification. Repeats of the same message replace the visible one (with a count) instead of stacking.
   *  Success/info/warning and transient errors (offline, network, rate limit) disappear by themselves; other errors stay until
   *  dismissed. Every notification is also kept in the history, which is how a dismissed or expired error is recovered. */
  toast(kind: Toast['kind'], title: string, hint?: string, screen?: string, o: { scope?: string; code?: string; detail?: string } = {}) {
    const dup = this.toasts.find((t) => t.kind === kind && t.title === title);
    if (dup) this.dismiss(dup.id);
    const t: Toast = { id: seq++, kind, title, hint, screen, scope: o.scope, count: (dup?.count ?? 0) + 1 };
    this.toasts = [...this.toasts.slice(-3), t];
    const h = this.history.find((x) => x.kind === kind && x.title === title && Date.now() - x.at < 60_000);
    if (h) { h.count++; h.at = Date.now(); this.history = [h, ...this.history.filter((x) => x !== h)]; }
    else this.history = [{ id: t.id, at: Date.now(), kind, title, hint, code: o.code, detail: o.detail, count: 1 }, ...this.history].slice(0, 100);
    if (kind === 'error' || kind === 'warning') this.unreadErrors++;
    const ms = kind === 'error' ? (o.code && TRANSIENT.has(o.code) ? 10_000 : 0) : kind === 'warning' ? 12_000 : 6_000;
    if (ms) this.timers.set(t.id, setTimeout(() => this.dismiss(t.id), ms));
  }
  dismiss(id: number) { const tm = this.timers.get(id); if (tm) clearTimeout(tm); this.timers.delete(id); this.toasts = this.toasts.filter((t) => t.id !== id); }
  /** Remove notifications that described a condition that has since been resolved (e.g. a status error after a good refresh). */
  clearScope(scope: string) { for (const t of this.toasts.filter((x) => x.scope === scope)) this.dismiss(t.id); }
  clearHistory() { this.history = []; this.unreadErrors = 0; }
  fail(e: unknown, scope?: string) {
    const f = friendly(e); const code = errKind(e); const detail = (e && typeof e === 'object' && 'message' in e ? String((e as { message?: unknown }).message ?? '') : String(e));
    this.toast('error', f.title, f.hint, f.screen, { scope, code, detail }); return f;
  }

  /** Run an operation with visible progress, optional cancellation, and truthful success/failure reporting. */
  async run<T>(label: string, fn: (opId: string) => Promise<T>, o: { cancellable?: boolean; success?: string | ((r: T) => string); refresh?: boolean } = {}): Promise<T | undefined> {
    const id = `op${seq++}`;
    this.busy = [...this.busy, { id, label, cancellable: !!o.cancellable }];
    try {
      const r = await fn(id);
      if (o.success) this.toast('success', typeof o.success === 'function' ? o.success(r) : o.success);
      if (o.refresh !== false) await this.changed();
      return r;
    } catch (e) {
      if (errKind(e) !== 'cancelled') this.fail(e); else this.toast('info', 'Cancelled', 'No changes were made by the cancelled step.');
      await this.changed();
      return undefined;
    } finally { this.busy = this.busy.filter((b) => b.id !== id); }
  }
  /** Save a preference immediately (optimistic, no busy bar); reverts and reports if saving fails. */
  async setPref(p: Partial<Preferences>): Promise<void> {
    const before = this.prefs; if (!before) return;
    this.prefs = { ...before, ...p };
    try { this.prefs = await api.app.updatePrefs(p); } catch (e) { this.prefs = before; this.fail(e); }
  }
  cancel(id: string) { void runtime().bridge.cancel(id); }
}

export const app = new AppState();
