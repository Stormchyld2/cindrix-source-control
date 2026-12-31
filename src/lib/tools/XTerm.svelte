<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import { SearchAddon } from '@xterm/addon-search';
  import '@xterm/xterm/css/xterm.css';
  import { terms } from '../stores/terminals.svelte';
  let { id, focused = false, oncontext }: { id: string; focused?: boolean; oncontext?: (e: MouseEvent) => void } = $props();
  let host: HTMLDivElement; let term: Terminal; let fit: FitAddon; let search: SearchAddon; let off: (() => void) | undefined; let ro: ResizeObserver; let t: ReturnType<typeof setTimeout>;
  onMount(() => {
    term = new Terminal({ fontFamily: "'Cascadia Mono', 'Cascadia Code', Consolas, 'DejaVu Sans Mono', monospace", fontSize: 13, cursorBlink: true, scrollback: 5000, allowProposedApi: true, theme: { background: '#07101b', foreground: '#e8f1fa', cursor: '#4db3ff', selectionBackground: '#1d4f86' } });
    fit = new FitAddon(); search = new SearchAddon(); term.loadAddon(fit); term.loadAddon(search); term.open(host);
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== 'keydown') return true; const c = e.ctrlKey || e.metaKey;
      if (c && !e.shiftKey && e.key.toLowerCase() === 'c' && term.hasSelection()) { void navigator.clipboard?.writeText(term.getSelection()); term.clearSelection(); return false; }
      if (c && e.shiftKey && e.key.toLowerCase() === 'c') { void navigator.clipboard?.writeText(term.getSelection()); return false; }
      if (c && e.key.toLowerCase() === 'v') return false; // the browser paste event is handled by xterm itself
      return true;
    });
    term.onData((d) => void terms.write(id, d));
    term.onResize(({ cols, rows }) => terms.resize(id, cols, rows));
    off = terms.attach(id, (b) => term.write(b));
    const doFit = () => { try { fit.fit(); } catch { /* host not laid out yet */ } };
    ro = new ResizeObserver(() => { clearTimeout(t); t = setTimeout(doFit, 40); }); ro.observe(host); doFit();
    if (focused) term.focus();
  });
  onDestroy(() => { off?.(); ro?.disconnect(); term?.dispose(); });
  $effect(() => { if (focused && term) term.focus(); });
  export const api = {
    copy: () => { const s = term?.getSelection(); if (s) void navigator.clipboard?.writeText(s); return !!s; },
    hasSelection: () => !!term?.hasSelection(),
    paste: async () => { try { term.paste(await navigator.clipboard.readText()); } catch { /* clipboard unavailable */ } },
    selectAll: () => term?.selectAll(), clear: () => term?.clear(), focus: () => term?.focus(),
    find: (q: string, next = true) => (next ? search.findNext(q, { incremental: false }) : search.findPrevious(q)),
    text: () => { const b = term.buffer.active; let out = ''; for (let i = 0; i < b.length; i++) out += (b.getLine(i)?.translateToString(true) ?? '') + '\n'; return out; },
  };
</script>
<div class="xt" bind:this={host} data-terminal={id} role="application" aria-label="Interactive terminal" oncontextmenu={(e) => oncontext?.(e)}></div>
<style>
  .xt { flex: 1; min-width: 0; min-height: 0; background: #07101b; padding: 4px 6px; overflow: hidden; } .xt :global(.xterm) { height: 100%; } .xt :global(.xterm-viewport) { background: #07101b !important; }
</style>
