<script lang="ts">
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import type { FsSearchResult } from '../types';
  let { onopen }: { onopen: (path: string, line: number, col: number, len: number) => void } = $props();
  let q = $state(''), rep = $state(''), regex = $state(false), cs = $state(false), word = $state(false), inc = $state(''); let res = $state<FsSearchResult | null>(null); let busy = $state(false); let err = $state('');
  let picked = $state<Record<string, boolean>>({}); let showRep = $state(false); let confirmRep = $state(false);
  $effect(() => { const sc = files.searchScope; if (sc) { inc = sc; files.searchScope = ''; } });
  async function run() {
    const repo = app.activeId; if (!repo || !q) return; busy = true; err = ''; res = null;
    try { res = await api.fs.search(repo, { query: q, regex, case: cs, whole_word: word, include: inc.split(',').map((s) => s.trim()).filter(Boolean) }); picked = Object.fromEntries(res.files.map((f) => [f.path, true])); } catch (e) { err = (e as Error).message; } finally { busy = false; }
  }
  const sel = $derived(res ? res.files.filter((f) => picked[f.path]) : []);
  async function apply() {
    const repo = app.activeId; if (!repo || !res) return; confirmRep = false;
    const dirty = sel.filter((f) => files.docs[`${repo}\u0000${f.path}`]?.dirty); if (dirty.length) { err = `Save or close these files with unsaved edits first: ${dirty.map((d) => d.path).join(', ')}`; return; }
    try { const r = await api.fs.replace(repo, { query: q, replacement: rep, regex, case: cs, whole_word: word, files: sel.map((f) => f.path) });
      for (const c of r.changed) await files.checkExternal(); app.rev++; void app.refreshStatus();
      app.toast(r.skipped.length ? 'warning' : 'success', `Replaced in ${r.changed.length} file(s)`, r.skipped.length ? `${r.skipped.length} skipped: ${r.skipped.map((s) => `${s.path} (${s.reason})`).join('; ')}` : 'Review the result in Changes before committing.'); await run(); } catch (e) { app.fail(e); }
  }
</script>
<div class="sp">
  <div class="in"><input class="field" placeholder="Search in repository" aria-label="Search text" bind:value={q} onkeydown={(e) => { if (e.key === 'Enter') void run(); }} />
    <div class="opts"><label><input type="checkbox" bind:checked={cs} /> Match case</label><label><input type="checkbox" bind:checked={word} /> Whole word</label><label><input type="checkbox" bind:checked={regex} /> Regex</label></div>
    <input class="field" placeholder="Only files matching (e.g. *.ts, src/**)" aria-label="Include globs" bind:value={inc} />
    <div class="row"><button class="btn small primary" disabled={!q || busy} onclick={run}>{busy ? 'Searching…' : 'Search'}</button><button class="btn small" onclick={() => (showRep = !showRep)}>{showRep ? 'Hide replace' : 'Replace…'}</button></div>
    {#if showRep}<input class="field" placeholder="Replace with" aria-label="Replacement text" bind:value={rep} /><button class="btn small danger" disabled={!sel.length} onclick={() => (confirmRep = true)}>Replace in {sel.length} file(s)</button>{/if}
  </div>
  {#if err}<div class="errl">{err}</div>{/if}
  {#if res}<div class="muted pad">{res.total} match(es) in {res.files.length} file(s){res.truncated ? ' — results truncated; refine the search' : ''}</div>
    <div class="list">{#each res.files as f (f.path)}
      <div class="fh">{#if showRep}<input type="checkbox" aria-label="Include {f.path}" bind:checked={picked[f.path]} />{/if}<b title={f.path}>{f.path}</b><span class="muted">{f.matches.length}</span></div>
      {#each f.matches as m}<button class="m" onclick={() => onopen(f.path, m.line, m.col, m.len)}><span class="ln">{m.line}</span><span class="tx">{m.text.trim()}</span></button>{/each}
    {/each}</div>{/if}
</div>
{#if confirmRep}
  {#await import('../components/ConfirmDialog.svelte') then { default: CD }}
    <CD title="Replace in {sel.length} file(s)?" confirmLabel="Replace" onconfirm={apply} oncancel={() => (confirmRep = false)}>“{q}” will be replaced with “{rep}” in the checked files only. Files are rewritten on disk; use Changes to review or discard the result.</CD>
  {/await}
{/if}
<style>
  .sp { display: flex; flex-direction: column; min-height: 0; flex: 1; } .in { padding: 10px; display: flex; flex-direction: column; gap: 6px; } .opts { display: flex; gap: 10px; flex-wrap: wrap; font-size: 12.5px; } .opts label { display: flex; gap: 4px; align-items: center; }
  .row { display: flex; gap: 6px; } .list { overflow: auto; flex: 1; } .fh { display: flex; gap: 6px; padding: 4px 10px; background: var(--bg-panel); align-items: center; position: sticky; top: 0; } .fh b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; font-size: 13px; }
  .m { display: flex; gap: 8px; width: 100%; background: none; border: none; color: inherit; text-align: left; padding: 3px 14px; font-size: 13px; } .m:hover { background: var(--bg-hover); } .ln { color: var(--text-dim, #9fb1c3); min-width: 34px; text-align: right; } .tx { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: Consolas, monospace; }
  .errl { color: var(--danger, #e0626b); font-size: 12.5px; padding: 4px 10px; } .pad { padding: 4px 10px; }
</style>
