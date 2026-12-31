<script lang="ts">
  import { untrack } from 'svelte';
  import { ChevronRight, ChevronDown, Package, FolderTree, FileText, RefreshCw } from '@lucide/svelte';
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import type { DepGraph, DepNode, DepPackage, DepRoot } from '../types';

  let graph = $state<DepGraph | null>(null); let loading = $state(false); let err = $state('');
  let q = $state(''); let show = $state({ prod: true, dev: true, build: true, issues: false });
  let open = $state<Record<string, boolean>>({}); let kids = $state<Record<string, { rows: DepNode[]; total?: number; truncated?: boolean; error?: string; loading?: boolean }>>({});

  async function load() {
    const r = app.activeId; if (!r) return; loading = true; err = '';
    try { graph = await api.env.deps(r); kids = {}; } catch (e) { err = (e as Error).message; } finally { loading = false; }
  }
  $effect(() => { app.activeId; app.rev; untrack(() => { void load(); }); });

  const kindOk = (k?: string) => (k === 'dev' ? show.dev : k === 'build' ? show.build : show.prod);
  const matches = (d: DepNode) => (!q || d.name.toLowerCase().includes(q.toLowerCase())) && kindOk(d.kind) && (!show.issues || d.compat === 'incompatible' || d.compat === 'missing' || d.presence === 'absent');
  async function openOf(id: string, kind: 'cargo' | 'node', dir: string, lockId: string | null | undefined) {
    open[id] = !open[id];
    if (open[id] && !kids[id] && lockId && app.activeId) {
      kids[id] = { rows: [], loading: true };
      try { const r = await api.env.depsChildren(app.activeId, kind, dir, lockId); kids[id] = { rows: r.children, total: r.total, truncated: r.truncated, error: r.error }; } catch (e) { kids[id] = { rows: [], error: (e as Error).message }; }
    }
  }
  const openFile = async (p: string | null | undefined) => { if (!p) return; app.go('files'); await files.open(p); };
  const label = (d: DepNode) => (d.compat === 'compatible' ? 'compatible' : d.compat === 'incompatible' ? 'incompatible' : d.compat === 'missing' ? 'missing' : 'unverified');
  const pres = (d: DepNode) => (d.presence === 'present' ? 'on disk' : d.presence === 'not_installed' ? 'not installed' : d.presence === 'not_downloaded' ? 'not downloaded' : d.presence === 'absent' ? 'absent from disk' : '');
  const cargoKey = (r: DepRoot, p: DepPackage) => `c|${r.dir}|${p.name}`;
</script>

{#snippet row(d: DepNode, depth: number, id: string, kind: 'cargo' | 'node', dir: string)}
  <div class="r" style:padding-left="{10 + depth * 18}px" role="treeitem" aria-selected="false" aria-expanded={d.lock_id && d.has_children !== false ? !!open[id] : undefined}>
    {#if d.lock_id && d.has_children !== false}<button class="tg" aria-label="{open[id] ? 'Collapse' : 'Expand'} {d.name}" onclick={() => openOf(id, kind, dir, d.lock_id)}>{#if open[id]}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}</button>{:else}<span class="tg"></span>{/if}
    <Package size={14} class="muted" /><b class="nm">{d.name}</b>
    {#if d.kind && d.kind !== 'normal' && d.kind !== 'prod'}<span class="k {d.kind}">{d.kind}</span>{/if}{#if d.target}<span class="k">{d.target}</span>{/if}{#if d.optional}<span class="k">optional</span>{/if}{#if d.inherited}<span class="k">workspace</span>{/if}
    <span class="v" title="Declared in {d.provenance?.declared ?? 'the manifest'}">{d.req ?? ''}</span>
    <span class="v" title="Resolved by {d.provenance?.resolved ?? 'the lockfile'}">{d.resolved ? `→ ${d.resolved}` : ''}</span>
    {#if d.installed}<span class="v" title="Read from node_modules">on disk {d.installed}</span>{/if}
    <span class="grow"></span>
    {#if pres(d)}<span class="p" title="Where this was looked for: {d.provenance?.installed ?? 'disk'}">{pres(d)}</span>{/if}
    {#if d.compat}<span class="c {label(d)}" title={d.detail}>{label(d)}</span>{/if}
  </div>
  {#if open[id]}
    {#if kids[id]?.loading}<div class="n" style:padding-left="{40 + depth * 18}px">Loading…</div>
    {:else if kids[id]?.error}<div class="n bad" style:padding-left="{40 + depth * 18}px">{kids[id].error}</div>
    {:else}{#each (kids[id]?.rows ?? []).filter((c) => !q || c.name.toLowerCase().includes(q.toLowerCase()) || true) as c (c.name + (c.lock_id ?? ''))}{@render row(c, depth + 1, id + '>' + c.name + (c.lock_id ?? ''), kind, dir)}{/each}
      {#if kids[id]?.truncated}<div class="n" style:padding-left="{40 + depth * 18}px">Showing {kids[id].rows.length} of {kids[id].total}. Narrow with the filter in the parent or open the lockfile.</div>{/if}{/if}
  {/if}
{/snippet}

<section class="card pad dt" aria-label="Dependency tree">
  <header><FolderTree size={18} /><h3>Dependency tree</h3><span class="grow"></span>
    <input class="field small" style="max-width:240px" placeholder="Search dependencies" aria-label="Search dependencies" bind:value={q} />
    <label><input type="checkbox" bind:checked={show.prod} /> Production</label><label><input type="checkbox" bind:checked={show.dev} /> Development</label><label><input type="checkbox" bind:checked={show.build} /> Build</label>
    <label><input type="checkbox" bind:checked={show.issues} /> Only problems</label>
    <button class="btn small" disabled={loading} onclick={load}><RefreshCw size={14} /> Reload</button></header>
  <div class="muted small">Each row shows what the manifest <i>declares</i>, what the lockfile <i>resolved</i> (by the package's own lockfile entry, never by name alone) and what is <i>on disk</i>. "Unverified" means there was no evidence either way; only "missing" and "incompatible" are problems. Expand a row for transitive dependencies from the lockfile.</div>
  {#if err}<div class="banner danger">{err}</div>{/if}
  {#if loading && !graph}<div class="muted">Reading manifests and lockfiles…</div>{/if}
  {#if graph}
    {#each [...graph.cargo.errors, ...graph.node.errors] as e}<div class="banner warn small">{e.manifest}: {e.message}</div>{/each}
    <div role="tree" aria-label="Dependencies">
      {#each graph.cargo.workspaces as r (r.dir + r.kind)}
        {@const rk = 'root|' + r.dir + r.kind}
        <div class="root"><button class="tg" aria-label="Toggle {r.dir}" onclick={() => (open[rk] = !(open[rk] ?? true))}>{#if open[rk] ?? true}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}</button>
          <b>{r.kind === 'workspace' ? 'Cargo workspace' : 'Rust package'}</b> <span class="muted">{r.dir === '.' ? 'repository root' : r.dir}</span>
          <button class="lnk" onclick={() => openFile(r.manifest)}><FileText size={12} /> {r.manifest}</button>{#if r.lockfile}<button class="lnk" onclick={() => openFile(r.lockfile)}><FileText size={12} /> {r.lockfile} ({r.locked_packages} packages)</button>{:else}<span class="c unverified">no Cargo.lock</span>{/if}</div>
        {#each r.notes as n}<div class="n" style="padding-left:34px">{n}</div>{/each}
        {#if open[rk] ?? true}{#each r.packages as p (cargoKey(r, p))}
          <div class="pk" style="padding-left:28px"><button class="tg" aria-label="Toggle {p.name}" onclick={() => (open[cargoKey(r, p)] = !(open[cargoKey(r, p)] ?? true))}>{#if open[cargoKey(r, p)] ?? true}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}</button><b>{p.name}</b> <span class="muted">{p.version}</span> <button class="lnk" onclick={() => openFile(p.manifest)}><FileText size={12} /> {p.manifest}</button></div>
          {#if open[cargoKey(r, p)] ?? true}{#each p.deps.filter(matches) as d (d.name + d.kind + (d.target ?? ''))}{@render row(d, 2, cargoKey(r, p) + '|' + d.name + d.kind + (d.target ?? ''), 'cargo', r.dir)}{/each}{/if}
        {/each}{/if}
      {/each}
      {#each graph.cargo.excluded as x}<div class="n">{x.dir}: {x.note}</div>{/each}
      {#each graph.node.projects as p (p.dir)}
        {@const nk = 'node|' + p.dir}
        <div class="root"><button class="tg" aria-label="Toggle {p.dir}" onclick={() => (open[nk] = !(open[nk] ?? true))}>{#if open[nk] ?? true}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}</button>
          <b>Node.js package</b> <span class="muted">{p.name ?? ''} · {p.dir === '.' ? 'repository root' : p.dir}</span>
          <button class="lnk" onclick={() => openFile(p.manifest)}><FileText size={12} /> {p.manifest}</button>{#if p.lockfile}<button class="lnk" onclick={() => openFile(p.lockfile)}><FileText size={12} /> {p.lockfile}</button>{:else}<span class="c unverified">no lockfile</span>{/if}</div>
        {#each p.notes ?? [] as n}<div class="n" style="padding-left:34px">{n}</div>{/each}
        {#if open[nk] ?? true}{#each p.deps.filter(matches) as d (d.name + d.kind)}{@render row(d, 1, nk + '|' + d.name + d.kind, 'node', p.lock_dir ?? '.')}{/each}{/if}
      {/each}
      {#if !graph.cargo.workspaces.length && !graph.node.projects.length}<div class="muted">No Cargo or Node.js manifests were found in this repository.</div>{/if}
    </div>
  {/if}
</section>

<style>
  .dt { display: flex; flex-direction: column; gap: 8px; } header { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; } h3 { margin: 0; } header label { display: flex; gap: 4px; align-items: center; font-size: 13px; }
  .root, .pk { display: flex; align-items: center; gap: 8px; padding: 6px 4px; border-top: 1px solid var(--border); } .pk { padding-left: 28px; }
  .r { display: flex; align-items: center; gap: 8px; min-height: 28px; font-size: 13.5px; border-top: 1px solid var(--border); padding-right: 8px; } .r:hover { background: var(--bg-hover); }
  .tg { width: 20px; height: 20px; display: grid; place-items: center; background: none; border: none; color: inherit; flex: none; padding: 0; }
  .v { color: var(--text-muted); font-family: var(--font-mono); font-size: 12.5px; } .nm { font-weight: 600; }
  .k { background: #12314f; border: 1px solid #1d7fd055; border-radius: 10px; padding: 0 7px; font-size: 11.5px; } .k.dev { background: #2a2a12; border-color: #e6b45055; } .k.build { background: #2a1a30; border-color: #b07ae055; }
  .c { border-radius: 10px; padding: 0 8px; font-size: 12px; border: 1px solid var(--border-strong); } .c.compatible { color: #4ec98a; border-color: #4ec98a66; } .c.incompatible, .c.missing { color: #ff8d92; border-color: #ff8d9288; } .c.unverified { color: var(--text-muted); }
  .p { font-size: 12px; color: var(--text-muted); } .n { font-size: 12.5px; color: var(--text-muted); padding: 3px 10px; } .n.bad { color: #ff8d92; } .small { font-size: 12.5px; }
  .lnk { background: none; border: none; color: var(--primary-hover); display: inline-flex; gap: 4px; align-items: center; padding: 0; font-size: 12.5px; text-decoration: underline; }
</style>
