<script lang="ts">
  import { onMount } from 'svelte';
  import { Terminal, ScrollText, CircleAlert, PanelBottom, AppWindow, Minimize2, X, ExternalLink } from '@lucide/svelte';
  import { layout, clampFloat, type ToolId } from '../stores/layout.svelte';
  import { tools } from '../stores/tools.svelte';
  import TerminalPanel from './TerminalPanel.svelte';
  import OutputPanel from './OutputPanel.svelte';
  import ProblemsPanel from './ProblemsPanel.svelte';
  const META: Record<ToolId, { label: string; icon: typeof Terminal }> = { terminal: { label: 'Terminal', icon: Terminal }, output: { label: 'Output', icon: ScrollText }, problems: { label: 'Problems', icon: CircleAlert } };
  const IDS: ToolId[] = ['terminal', 'output', 'problems'];
  const T = $derived(layout.data.tools);
  const docked = $derived(IDS.filter((i) => T[i].mode === 'docked'));
  const floating = $derived(IDS.filter((i) => T[i].mode === 'floating'));
  const activeDocked = $derived(docked.includes(tools.trayActive) ? tools.trayActive : docked[0]);
  const set = (id: ToolId, mode: 'hidden' | 'docked' | 'floating') => { T[id].mode = mode; if (mode === 'floating') T[id].float = clampFloat(T[id].float, window.innerWidth, window.innerHeight); if (mode === 'docked') tools.trayActive = id; layout.touch(); };
  import { app } from '../stores/app.svelte'; import { runtime } from '../host/runtime';
  const canPop = typeof window !== 'undefined' && !!runtime().host.openPanel;
  async function popOut(id: ToolId) { if (!app.activeId) return; try { await runtime().host.openPanel!(id, app.activeId); T[id].mode = 'hidden'; layout.touch(); } catch (e) { app.fail(e); } }
  const toggle = (id: ToolId) => set(id, T[id].mode === 'hidden' ? 'docked' : 'hidden');
  const badge = (id: ToolId) => (id === 'problems' ? tools.problems.filter((p) => p.severity === 'error').length : id === 'output' ? tools.runningCount : 0);
  onMount(() => { const f = () => { for (const i of IDS) T[i].float = clampFloat(T[i].float, window.innerWidth, window.innerHeight); }; window.addEventListener('resize', f); void tools.init(); return () => window.removeEventListener('resize', f); });
  function drag(e: PointerEvent, id: ToolId, kind: 'move' | 'size') {
    e.preventDefault(); const f0 = { ...T[id].float }, sx = e.clientX, sy = e.clientY;
    const mv = (m: PointerEvent) => { const dx = m.clientX - sx, dy = m.clientY - sy; T[id].float = clampFloat(kind === 'move' ? { ...f0, x: f0.x + dx, y: f0.y + dy } : { ...f0, w: f0.w + dx, h: f0.h + dy }, window.innerWidth, window.innerHeight); };
    const up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); layout.touch(); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up);
  }
  function resizeTray(e: PointerEvent) {
    const sy = e.clientY, h0 = T[activeDocked!].height; const mv = (m: PointerEvent) => { const h = Math.min(window.innerHeight - 200, Math.max(120, h0 + (sy - m.clientY))); for (const i of docked) T[i].height = h; };
    const up = () => { window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); layout.touch(); }; window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up);
  }
</script>
{#snippet body(id: ToolId)}{#if id === 'terminal'}<TerminalPanel />{:else if id === 'output'}<OutputPanel />{:else}<ProblemsPanel />{/if}{/snippet}
{#snippet controls(id: ToolId)}
  {#if T[id].mode === 'docked'}<button aria-label="Float {META[id].label}" title="Pop out into a floating window" onclick={() => set(id, 'floating')}><AppWindow size={15} /></button>
  {:else}<button aria-label="Dock {META[id].label}" title="Dock in the bottom panel" onclick={() => set(id, 'docked')}><PanelBottom size={15} /></button>{/if}
  {#if canPop}<button aria-label="Open {META[id].label} in its own window" title="Open in a separate native window (can be moved to another monitor)" onclick={() => popOut(id)}><ExternalLink size={15} /></button>{/if}
  <button aria-label="Hide {META[id].label}" title="Hide (processes keep running)" onclick={() => set(id, 'hidden')}><X size={15} /></button>
{/snippet}

<div class="dock">
{#if docked.length && activeDocked}
  <section class="tray" style:height="{T[activeDocked].height}px" aria-label="Tool panel">
    <div class="rs" role="separator" aria-orientation="horizontal" aria-label="Resize panel" tabindex="0" onpointerdown={resizeTray}></div>
    <div class="th" role="tablist">
      {#each docked as id}{@const M = META[id]}<button role="tab" aria-selected={activeDocked === id} class="tt" class:on={activeDocked === id} onclick={() => (tools.trayActive = id)}><M.icon size={15} /> {M.label}{#if badge(id)}<span class="cnt">{badge(id)}</span>{/if}</button>{/each}
      <span class="grow"></span>{@render controls(activeDocked)}
    </div>
    <div class="tb">{@render body(activeDocked)}</div>
  </section>
{/if}
{#each floating as id (id)}
  <section class="fw" style:left="{T[id].float.x}px" style:top="{T[id].float.y}px" style:width="{T[id].float.w}px" style:height="{T[id].float.h}px" aria-label="{META[id].label} window">
    <div class="fh" onpointerdown={(e) => { if (!(e.target as HTMLElement).closest('button')) drag(e, id, 'move'); }} role="toolbar" tabindex="-1" aria-label="{META[id].label} title bar"><svelte:component this={META[id].icon} size={15} /> <b>{META[id].label}</b><span class="grow"></span>{@render controls(id)}</div>
    <div class="tb">{@render body(id)}</div><div class="rz" role="separator" aria-label="Resize window" onpointerdown={(e) => drag(e, id, 'size')}></div>
  </section>
{/each}
<div class="strip" role="toolbar" aria-label="Panels">
  {#each IDS as id}{@const M = META[id]}<button class="sb" class:on={T[id].mode !== 'hidden'} aria-pressed={T[id].mode !== 'hidden'} aria-label="{M.label} panel" title="{T[id].mode === 'hidden' ? 'Show' : 'Hide'} {M.label}" onclick={() => toggle(id)}><M.icon size={15} /> {M.label}{#if badge(id)}<span class="cnt" class:err={id === 'problems'}>{badge(id)}</span>{/if}</button>{/each}
  <span class="grow"></span>
  {#if floating.length || docked.length}<button class="sb" aria-label="Hide all panels" title="Hide all panels (nothing is stopped)" onclick={() => { for (const i of IDS) T[i].mode = 'hidden'; layout.touch(); }}><Minimize2 size={15} /> Hide all</button>{/if}
  {#if tools.runningCount}<span class="muted run">{tools.runningCount} running</span>{/if}
</div>
</div>
<style>
  .dock { flex: none; display: flex; flex-direction: column; position: relative; z-index: 5; }
  .tray { display: flex; flex-direction: column; border-top: 1px solid var(--border-strong, #2a4560); background: var(--bg-card, #0d1b2b); min-height: 0; flex: none; position: relative; } .rs { position: absolute; top: -3px; left: 0; right: 0; height: 6px; cursor: row-resize; z-index: 2; } .rs:hover, .rs:focus { background: #1d7fd066; }
  .th { display: flex; align-items: center; gap: 2px; padding: 0 6px; border-bottom: 1px solid var(--border); min-height: 34px; } .th button, .fh button { background: none; border: none; color: inherit; border-radius: 4px; padding: 4px 8px; display: inline-flex; gap: 6px; align-items: center; } .th button:hover, .fh button:hover { background: var(--bg-hover); }
  .tt.on { box-shadow: inset 0 -2px #1d7fd0; color: #fff; } .tb { flex: 1; display: flex; min-height: 0; }
  .fw { position: fixed; z-index: 40; display: flex; flex-direction: column; background: var(--bg-card, #0d1b2b); border: 1px solid var(--border-strong, #2a4560); border-radius: 8px; box-shadow: 0 10px 40px #000a; overflow: hidden; } .fh { display: flex; align-items: center; gap: 6px; padding: 4px 6px 4px 10px; background: var(--bg-panel, #0b1624); cursor: move; user-select: none; border-bottom: 1px solid var(--border); } .rz { position: absolute; right: 0; bottom: 0; width: 16px; height: 16px; cursor: nwse-resize; }
  .strip { display: flex; align-items: center; gap: 4px; padding: 3px 10px; border-top: 1px solid var(--border); background: var(--bg-panel, #0b1624); flex: none; } .sb { background: none; border: 1px solid transparent; color: var(--text-dim, #9fb1c3); border-radius: 5px; padding: 3px 9px; display: inline-flex; align-items: center; gap: 6px; font-size: 13px; } .sb:hover { background: var(--bg-hover); } .sb.on { color: #fff; border-color: #1d7fd0; }
  .cnt { background: #1d7fd0; color: #fff; border-radius: 9px; padding: 0 6px; font-size: 11px; } .cnt.err { background: #c8434d; } .run { font-size: 12.5px; }
</style>
