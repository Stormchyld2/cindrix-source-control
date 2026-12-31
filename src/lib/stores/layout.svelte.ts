import { api } from '../api';
import { debounce } from '../format';

/** Persisted workspace layout (directive amendment §5, §8). One JSON file in the app data folder. */
export interface PanelState { visible: boolean; width: number }
export interface LayoutData {
  v: 1;
  explorer: PanelState & { tab: 'files' | 'search' | 'remote' };
  preview: PanelState & { mode: 'editor' | 'split' | 'preview'; docked: boolean };
  split: 'none' | 'horizontal' | 'vertical';
  maximized: boolean;
  /** Per-repository open tabs, so each workspace keeps its own documents. */
  workspaces: Record<string, { tabs: [string[], string[]]; active: [string | null, string | null]; view: Record<string, unknown> }>;
  tools: Record<ToolId, ToolState>;
  named: Record<string, Omit<LayoutData, 'named' | 'workspaces' | 'v'>>;
}
export type ToolId = 'terminal' | 'output' | 'problems';
export interface ToolState { mode: 'hidden' | 'docked' | 'floating'; height: number; float: { x: number; y: number; w: number; h: number } }
export const DEFAULT_LAYOUT = (): LayoutData => ({
  v: 1, explorer: { visible: true, width: 270, tab: 'files' }, preview: { visible: true, width: 460, mode: 'editor', docked: true }, split: 'none', maximized: false, workspaces: {},
  tools: { terminal: { mode: 'hidden', height: 260, float: { x: 120, y: 120, w: 620, h: 360 } }, output: { mode: 'hidden', height: 260, float: { x: 160, y: 160, w: 620, h: 360 } }, problems: { mode: 'hidden', height: 260, float: { x: 200, y: 200, w: 620, h: 360 } } },
  named: {},
});

/** Clamp a saved floating window into the visible area, so a disconnected monitor or smaller display never strands it off screen. */
export function clampFloat(f: ToolState['float'], vw: number, vh: number): ToolState['float'] {
  const w = Math.min(Math.max(f.w || 480, 320), Math.max(320, vw - 20)), h = Math.min(Math.max(f.h || 300, 200), Math.max(200, vh - 20));
  const x = Math.min(Math.max(Number.isFinite(f.x) ? f.x : 40, 0), Math.max(0, vw - Math.min(w, 120))), y = Math.min(Math.max(Number.isFinite(f.y) ? f.y : 40, 0), Math.max(0, vh - 60));
  return { x: Math.min(x, Math.max(0, vw - w)), y: Math.min(y, Math.max(0, vh - h)), w, h };
}
const num = (v: unknown, d: number, lo: number, hi: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);
/** Merge untrusted saved data over the defaults, ignoring anything invalid. */
export function sanitizeLayout(raw: unknown, vw = 1280, vh = 720): LayoutData {
  const d = DEFAULT_LAYOUT(); const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, any>;
  d.explorer = { visible: r.explorer?.visible !== false, width: num(r.explorer?.width, d.explorer.width, 160, 700), tab: r.explorer?.tab === 'search' ? 'search' : r.explorer?.tab === 'remote' ? 'remote' : 'files' };
  d.preview = { visible: r.preview?.visible !== false, width: num(r.preview?.width, d.preview.width, 200, 1200), mode: ['editor', 'split', 'preview'].includes(r.preview?.mode) ? r.preview.mode : 'editor', docked: r.preview?.docked !== false };
  d.split = ['horizontal', 'vertical'].includes(r.split) ? r.split : 'none'; d.maximized = r.maximized === true;
  if (r.workspaces && typeof r.workspaces === 'object') for (const [k, w] of Object.entries<any>(r.workspaces)) {
    if (!w || !Array.isArray(w.tabs)) continue;
    d.workspaces[k] = { tabs: [Array.isArray(w.tabs[0]) ? w.tabs[0].filter((x: unknown) => typeof x === 'string') : [], Array.isArray(w.tabs[1]) ? w.tabs[1].filter((x: unknown) => typeof x === 'string') : []], active: [typeof w.active?.[0] === 'string' ? w.active[0] : null, typeof w.active?.[1] === 'string' ? w.active[1] : null], view: w.view && typeof w.view === 'object' ? w.view : {} };
  }
  for (const id of ['terminal', 'output', 'problems'] as ToolId[]) {
    const t = r.tools?.[id]; if (!t) continue;
    d.tools[id] = { mode: ['hidden', 'docked', 'floating'].includes(t.mode) ? t.mode : 'hidden', height: num(t.height, 260, 120, 900), float: clampFloat({ x: num(t.float?.x, 120, -1e6, 1e6), y: num(t.float?.y, 120, -1e6, 1e6), w: num(t.float?.w, 620, 200, 4000), h: num(t.float?.h, 360, 150, 3000) }, vw, vh) };
  }
  if (r.named && typeof r.named === 'object') for (const [k, v] of Object.entries<any>(r.named)) if (v && typeof v === 'object') d.named[k] = { explorer: sanitizeLayout({ explorer: v.explorer }).explorer, preview: sanitizeLayout({ preview: v.preview }).preview, split: ['horizontal', 'vertical'].includes(v.split) ? v.split : 'none', maximized: false, tools: sanitizeLayout({ tools: v.tools }, vw, vh).tools };
  return d;
}

class LayoutState {
  data = $state<LayoutData>(DEFAULT_LAYOUT());
  loaded = $state(false); warning = $state('');
  private save = debounce(() => void api.fs.layoutSet($state.snapshot(this.data)).catch(() => {}), 500);
  async load() {
    try { const r = await api.fs.layoutGet(); this.data = sanitizeLayout(r.layout, window.innerWidth, window.innerHeight); this.warning = r.warning ?? ''; }
    catch { this.data = DEFAULT_LAYOUT(); }
    this.loaded = true;
  }
  /** Call after any change to `data`; writes are debounced. */
  touch() { if (this.loaded) this.save(); }
  reset() { const w = this.data.workspaces; const n = this.data.named; this.data = { ...DEFAULT_LAYOUT(), workspaces: w, named: n }; this.touch(); }
  saveNamed(name: string) { const { explorer, preview, split, tools } = $state.snapshot(this.data); this.data.named[name] = { explorer, preview, split, maximized: false, tools }; this.touch(); }
  applyNamed(name: string) { const n = this.data.named[name]; if (!n) return; Object.assign(this.data, structuredClone($state.snapshot(n))); this.touch(); }
  deleteNamed(name: string) { delete this.data.named[name]; this.touch(); }
}
export const layout = new LayoutState();
