<script lang="ts">
  import Github from '../components/Github.svelte';
  import { Layers, Plus, Download, Folder, Search, List, LayoutGrid, Lock, Globe, GitBranch, Check, ArrowUp, ArrowDown, RefreshCw, Ellipsis, ExternalLink, FolderOpen, ChevronDown, WifiOff, Clock, Link2, CircleAlert, FolderPlus } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import { ago, fmtDateTime, fullTs } from '../format';
  import Menu from '../components/Menu.svelte';
  import Avatar from '../components/Avatar.svelte';
  import CloneDialog from '../components/CloneDialog.svelte';
  import CreateRepoDialog from '../components/CreateRepoDialog.svelte';
  import VisibilityDialog from '../components/VisibilityDialog.svelte';
  import ConnectFolderDialog from '../components/ConnectFolderDialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import type { MappingSummary, RemoteRepo } from '../types';
  import { remoteFor } from '../identity';

  interface RowItem { key: string; name: string; owner: string; full: string; local: MappingSummary | null; remote: RemoteRepo | null; activity: string | null }
  let q = $state(''); let scope = $state<'all' | 'local' | 'remote'>('all'); let vis = $state<'all' | 'private' | 'public' | 'template'>('all');
  let sort = $state<'activity' | 'name'>('activity'); let view = $state<'list' | 'grid'>(app.prefs?.default_repo_view ?? 'list');
  let selected = $state<string | null>(null);
  let dlg = $state<null | 'clone' | 'create' | 'connect'>(null); let cloneRepo = $state<RemoteRepo | null>(null);
  let removing = $state<MappingSummary | null>(null); let visTarget = $state<{ owner: string; name: string } | null>(null);
  let refreshing = $state(false);

  const items = $derived.by<RowItem[]>(() => {
    const out: RowItem[] = []; const used = new Set<string>();
    for (const m of app.mappings) {
      const r = remoteFor(m, app.remoteList?.repos ?? []);
      const full = r?.full_name ?? m.remote_full_name ?? m.display_name;
      if (r) used.add(r.full_name.toLowerCase());
      out.push({ key: m.id, name: m.display_name, owner: m.remote_full_name?.split('/')[0] ?? '', full, local: m, remote: r, activity: m.last_commit?.date ?? r?.pushed_at ?? null });
    }
    for (const r of app.remoteList?.repos ?? []) if (!used.has(r.full_name.toLowerCase())) out.push({ key: 'r' + r.id, name: r.name, owner: r.owner, full: r.full_name, local: null, remote: r, activity: r.pushed_at });
    return out;
  });
  const shown = $derived(items.filter((i) =>
    (scope === 'all' || (scope === 'local' ? !!i.local : !i.local)) &&
    (vis === 'all' || (vis === 'template' ? i.remote?.is_template : vis === 'private' ? i.remote?.private : i.remote && !i.remote.private)) &&
    (!q || i.full.toLowerCase().includes(q.toLowerCase()) || (i.local?.local_path ?? '').toLowerCase().includes(q.toLowerCase()))
  ).sort((a, b) => sort === 'name' ? a.name.localeCompare(b.name) : (b.activity ?? '').localeCompare(a.activity ?? '')));
  const sel = $derived(items.find((i) => i.key === selected) ?? shown[0] ?? null);
  const mappedCount = $derived(app.mappings.length);
  const totalCount = $derived(new Set([...app.mappings.map((m) => (remoteFor(m, app.remoteList?.repos ?? [])?.full_name ?? m.remote_full_name ?? m.display_name).toLowerCase()), ...(app.remoteList?.repos.map((r) => r.full_name.toLowerCase()) ?? [])]).size);
  const behind = $derived(app.mappings.filter((m) => (m.behind ?? 0) > 0).length);
  const unknown = $derived(app.mappings.filter((m) => !m.exists || !m.is_repo).length);
  const ahead = $derived(app.mappings.filter((m) => (m.ahead ?? 0) > 0).length);

  async function refresh() {
    refreshing = true;
    await app.refreshMappings();
    const g = await app.refreshGithub(false);
    try {
      const r = await api.github.repos(true); app.remoteList = r;
      if (r.source === 'live' && !r.stale) app.toast('success', `Refreshed from GitHub: ${r.repos.length} repositories (live).`, g.recovered ? 'Your saved GitHub sign-in was recovered automatically.' : undefined);
      else if (r.error) app.toast('warning', `Could not refresh from GitHub${g.message ? `: ${g.message}` : ''}`, r.fetched_at ? `Showing the saved list from ${fullTs(r.fetched_at)}. Local repositories were refreshed.` : 'No saved list is available. Local repositories were refreshed.', 'settings');
      else app.toast('info', 'Local repositories refreshed.');
    } catch (e) { app.fail(e); }
    refreshing = false;
  }
  async function open(m: MappingSummary, screen: 'changes' | 'repositories' = 'changes') { if (await app.setActive(m.id)) app.go(screen); }
  async function remove() { const m = removing!; removing = null; await app.run('Removing mapping', () => api.mapping.remove(m.id), { success: `${m.display_name} was forgotten. Local files were not touched.` }); }
  function syncText(m: MappingSummary) {
    if (!m.is_repo) return { t: m.exists ? 'Not a Git repo' : 'Folder missing', c: 'danger' };
    if (m.merge_in_progress) return { t: `Conflicts${m.conflicts ? ` (${m.conflicts})` : ''}`, c: 'danger' };
    if (!m.upstream) return { t: 'No upstream', c: 'muted' };
    if (m.upstream_gone) return { t: 'Not published', c: 'warn' };
    if (m.ahead && m.behind) return { t: `Ahead ${m.ahead}, behind ${m.behind}`, c: 'warn' };
    if (m.ahead) return { t: `Ahead by ${m.ahead}`, c: 'info' };
    if (m.behind) return { t: `Behind by ${m.behind}`, c: 'warn' };
    return { t: 'Up to date', c: 'ok' };
  }
  const gh = (url: string) => runtime().host.openUrl(url);
  /** The GitHub page for exactly this row (its own remote identity), never whatever is currently selected or active. */
  const urlFor = (i: RowItem): string | null => i.remote?.html_url ?? (i.local?.github ? `https://github.com/${i.local.github.owner}/${i.local.github.name}` : null);
  const stale = $derived(app.remoteList?.stale ?? false);
</script>

<div class="page">
  <div class="head">
    <Layers size={40} class="hi" />
    <div class="grow"><h1>Repositories</h1><div class="muted">Manage your local and remote repositories</div></div>
    <div class="btn-split">
      <button class="btn primary wide" onclick={() => (dlg = 'create')}><Plus size={18} /> Create Repository</button>
      <Menu items={[{ label: 'Create repository… (local, GitHub, both or from a template)', onclick: () => (dlg = 'create') }, { label: 'Initialize a local repository…', onclick: () => (dlg = 'connect') }]} label="Create options">
        {#snippet trigger()}<span class="btn primary wide" style="width:34px;padding:0;border-top-left-radius:0;border-bottom-left-radius:0;border-left-color:#ffffff40"><ChevronDown size={16} /></span>{/snippet}
      </Menu>
    </div>
    <button class="btn wide" onclick={() => { cloneRepo = null; dlg = 'clone'; }}><Download size={18} /> Clone Repository</button>
    <button class="btn wide" onclick={() => (dlg = 'connect')}><Folder size={18} /> Connect Local Folder</button>
  </div>

  <section class="panel stats" aria-label="Summary">
    <div class="st"><Layers size={34} class="si" /><div><b>Git</b><div class="row">{#if app.info?.git.installed}<span class="dot ok"></span> v{app.info.git.version} (Installed){:else}<span class="dot danger"></span> Not installed{/if}</div></div></div>
    <div class="st"><Github size={34} /><div><b>GitHub</b><div class="row">{#if app.gh?.state === 'connected' || app.gh?.state === 'rate_limited'}<span class="dot ok"></span> Connected ({app.gh.account?.login}){:else if app.gh?.state === 'offline'}<span class="dot warn"></span> Offline{:else if app.gh?.state === 'expired'}<span class="dot warn"></span> Sign-in expired{:else}<span class="dot"></span> Not connected{/if}</div></div></div>
    <div class="st"><Layers size={34} class="si" /><div><b>Repositories</b><div class="row">{mappedCount} Local Mapped <span class="badge">{totalCount} Total</span></div></div></div>
    <div class="st"><RefreshCw size={34} class="si" /><div><b>Sync Status</b><div class="row">{#if mappedCount === 0}<span class="dot"></span> No repositories configured{:else if unknown > 0 && behind + ahead === 0}<span class="dot warn"></span> {unknown} of {mappedCount} not checked (missing folder or not a Git repository){:else if behind + ahead === 0}<span class="dot ok"></span> {mappedCount === 1 ? 'The repository matches' : 'All repositories match'} the last fetch{:else}<span class="dot warn"></span> {ahead} ahead, {behind} behind{/if}</div></div></div>
  </section>

  <div class="filters">
    <div class="search"><Search size={18} /><input class="sin" type="search" placeholder="Search repositories…" bind:value={q} aria-label="Search repositories" /></div>
    <select class="field" bind:value={scope} aria-label="Scope"><option value="all">All Repositories</option><option value="local">Local mapped</option><option value="remote">Remote only</option></select>
    <select class="field" bind:value={vis} aria-label="Visibility"><option value="all">All Visibility</option><option value="private">Private</option><option value="public">Public</option><option value="template">Templates</option></select>
    <select class="field" bind:value={sort} aria-label="Sort"><option value="activity">Sort: Last Activity</option><option value="name">Sort: Name</option></select>
    <div class="seg" role="group" aria-label="View"><button class:active={view === 'list'} aria-label="List view" onclick={() => (view = 'list')}><List size={18} /></button><button class:active={view === 'grid'} aria-label="Grid view" onclick={() => (view = 'grid')}><LayoutGrid size={18} /></button></div>
    <button class="btn icon" aria-label="Refresh" title="Refresh from GitHub" onclick={refresh} disabled={refreshing}><RefreshCw size={16} class={refreshing ? 'spin' : ''} /></button>
  </div>

  {#if app.remoteList?.error && !app.remoteList.fetched_at}
    <div class="banner warn"><Clock size={18} /><div class="selectable">The GitHub repository list is not available: {app.gh?.message ?? app.remoteList.error.message ?? app.remoteList.error.kind.replace('_', ' ')}. Local repositories and Git transport are not affected.</div><button class="btn small" onclick={() => app.go('settings')}>Open Settings</button></div>
  {/if}
  {#if stale && app.remoteList?.fetched_at}
    <div class="banner warn"><Clock size={18} /><div class="selectable">Showing cached GitHub repository list from <b>{fullTs(app.remoteList.fetched_at)}</b>. It is not live ({app.remoteList.source === 'cached' && !app.remoteList.error ? 'not refreshed yet' : 'GitHub API check failed'}){#if app.remoteList.error}: {app.remoteList.error.kind === 'offline' ? 'GitHub could not be reached' : app.remoteList.error.kind === 'not_connected' ? 'GitHub is not connected' : app.remoteList.error.kind.replace('_', ' ')}{/if}.</div><button class="btn small" onclick={refresh}>Retry</button></div>
  {/if}

  <div class="list" class:grid={view === 'grid'} role="list">
    {#each shown as i (i.key)}
      {@const m = i.local} {@const s = m ? syncText(m) : null}
      <div class="repo" class:sel={sel?.key === i.key} role="listitem" tabindex="0" onclick={() => (selected = i.key)} onkeydown={(e) => { if (e.key === 'Enter') m ? open(m) : null; }} ondblclick={() => m && open(m)}>
        <Avatar name={i.name} />
        <div class="nm"><b class="ellipsis">{i.name}</b><div class="muted ellipsis">{i.full.replace('/', ' / ')}</div>
          <div class="row">{#if i.remote}<span class="badge">{#if i.remote.private}<Lock size={11} /> Private{:else}<Globe size={11} /> Public{/if}</span>{/if}{#if i.remote?.is_template}<span class="badge info">Template</span>{/if}{#if !i.remote && m}<span class="badge">{m.remote_full_name ? 'Remote not listed' : 'Local only'}</span>{/if}</div></div>
        {#if m}
          <div class="cell"><span class="faint c"><Folder size={14} /> Local Path</span><span class="ellipsis" title={m.local_path}>{m.local_path}</span></div>
          <div class="cell"><span class="faint c"><Link2 size={14} /> Remote</span><span class="ellipsis">{m.remote_url?.replace('https://', '') ?? '—'}</span></div>
          <div class="cell sm"><span class="faint c"><GitBranch size={14} /> Branch</span><b class="ellipsis">{m.detached ? 'detached' : (m.branch ?? '—')}</b></div>
          <div class="cell"><span class="faint c"><RefreshCw size={14} /> Sync</span><span class="{s!.c} row" title="Counts reflect the last fetch">{#if s!.c === 'ok'}<Check size={14} />{:else if s!.c === 'info'}<ArrowUp size={14} />{:else if s!.c === 'warn'}<ArrowDown size={14} />{:else if s!.c === 'danger'}<CircleAlert size={14} />{/if} {s!.t}</span></div>
        {:else}
          <div class="cell wide"><span class="faint c"><Folder size={14} /> Local Path</span><span class="muted">Not on this computer</span></div>
        {/if}
        <div class="cell"><span class="faint c"><Clock size={14} /> Last Activity</span><span>{fmtDateTime(i.activity)}</span></div>
        <div class="acts">
          {#if m}
            <button class="btn icon" aria-label="Open folder in file manager" title="Open folder" onclick={(e) => { e.stopPropagation(); runtime().host.reveal(m.local_path).catch(app.fail); }}><FolderOpen size={18} /></button>
          {:else}
            <button class="btn small" onclick={(e) => { e.stopPropagation(); cloneRepo = i.remote; dlg = 'clone'; }}><Download size={15} /> Clone</button>
          {/if}
          {#if urlFor(i)}<button class="btn icon" aria-label="Open on GitHub" title="Open on GitHub" onclick={(e) => { e.stopPropagation(); gh(urlFor(i)!); }}><Github size={18} /></button>{/if}
          <Menu items={m ? [
            { label: 'Open in Changes', onclick: () => open(m) }, { label: 'Make active workspace', onclick: () => app.setActive(m.id) },
            { label: 'Fetch', onclick: async () => { if (await app.setActive(m.id)) app.run('Fetching', (o) => api.repo.fetch(m.id, o), { cancellable: true, success: (x) => x.note }); } },
            { label: 'Change visibility…', disabled: !(m.github || m.remote_full_name), onclick: () => { const [o, n] = (m.remote_full_name ?? `${m.github?.owner}/${m.github?.name}`).split('/'); visTarget = { owner: o, name: n }; } },
            { label: 'Auto-open on startup', hint: m.auto_open ? 'on' : 'off', onclick: () => app.run('Saving', () => api.mapping.update(m.id, { auto_open: !m.auto_open })) },
            { label: '', divider: true, onclick: () => {} }, { label: 'Forget this mapping…', danger: true, onclick: () => (removing = m) }] : [
            { label: 'Clone to this computer…', onclick: () => { cloneRepo = i.remote; dlg = 'clone'; } }, { label: 'Change visibility…', onclick: () => (visTarget = { owner: i.remote!.owner, name: i.remote!.name }) }, { label: 'Open on GitHub', onclick: () => gh(i.remote!.html_url) }]}>
            {#snippet trigger()}<span class="btn icon"><Ellipsis size={18} /></span>{/snippet}
          </Menu>
        </div>
      </div>
    {:else}
      <div class="empty">
        <Layers size={44} />
        {#if items.length === 0}
          <h2>No repositories yet</h2><span>Connect an existing folder, clone from GitHub, or create a new repository. Local work needs no account or internet.</span>
          <div class="row"><button class="btn primary" onclick={() => (dlg = 'connect')}><Folder size={16} /> Connect Local Folder</button><button class="btn" onclick={() => { cloneRepo = null; dlg = 'clone'; }}><Download size={16} /> Clone Repository</button></div>
        {:else}<h2>No matches</h2><span>Nothing matches the current search and filters.</span>{/if}
      </div>
    {/each}
  </div>

  <footer class="sel-bar">
    <RefreshCw size={20} class="faint" />
    {#if sel}
      <span>Selected: <b>{sel.name}</b></span><span class="vr"></span>
      <span>Branch: {sel.local?.branch ?? '—'}</span><span class="vr"></span>
      <span class="row">State: {#if sel.local}{#if sel.local.clean}<Check size={15} class="ok" /> Clean (no local changes){:else if sel.local.clean === false}<span class="dot warn"></span> {sel.local.changes} uncommitted change{sel.local.changes === 1 ? '' : 's'}{:else}Unknown{/if}{:else}Not cloned{/if}</span>
    {:else}<span class="muted">No repository selected</span>{/if}
    <div class="grow"></div>
    <button class="btn" disabled={!sel || !urlFor(sel)} onclick={() => sel && urlFor(sel) && gh(urlFor(sel)!)}><Github size={16} /> Open on GitHub <ExternalLink size={14} /></button>
    <button class="btn" disabled={!sel?.local} onclick={() => sel?.local && runtime().host.reveal(sel.local.local_path).catch(app.fail)}><FolderOpen size={16} /> Open in Explorer</button>
  </footer>
</div>

{#if dlg === 'clone'}<CloneDialog repo={cloneRepo} onclose={() => (dlg = null)} />{/if}
{#if visTarget}<VisibilityDialog owner={visTarget.owner} name={visTarget.name} onclose={() => (visTarget = null)} />{/if}
{#if dlg === 'create'}<CreateRepoDialog onclose={() => (dlg = null)} />{/if}
{#if dlg === 'connect'}<ConnectFolderDialog onclose={() => (dlg = null)} />{/if}
{#if removing}
  <ConfirmDialog title="Forget this repository?" confirmLabel="Forget mapping" onconfirm={remove} oncancel={() => (removing = null)}>
    <b>{removing.display_name}</b> will be removed from this list. Its folder <span class="mono">{removing.local_path}</span> and all files stay exactly as they are, and nothing changes on GitHub.
  </ConfirmDialog>
{/if}

<style>
  .page { padding: 18px 20px 14px; display: flex; flex-direction: column; gap: 14px; min-height: 100%; }
  .head { display: flex; align-items: center; gap: 12px; } .head :global(.hi) { color: #8ec8f5; } h1 { font-size: 26px; }
  .stats { display: grid; grid-template-columns: repeat(4, 1fr); padding: 12px 6px; } .st { display: flex; gap: 14px; align-items: center; padding: 4px 22px; border-right: 1px solid var(--border); } .st:last-child { border: none; }
  .st :global(.si) { color: #4aa3e8; } .st b { font-size: 16px; }
  .filters { display: flex; gap: 12px; align-items: center; } .filters .field { width: auto; min-width: 190px; height: 40px; } .filters :global(.btn) { height: 40px; }
  .search { flex: 1; display: flex; align-items: center; gap: 10px; background: var(--bg-input); border: 1px solid var(--border-strong); border-radius: 8px; padding: 0 12px; height: 40px; color: var(--text-muted); }
  .sin { background: none; border: none; flex: 1; color: var(--text-strong); outline: none; height: 100%; }
  .list { display: flex; flex-direction: column; gap: 8px; flex: 1; }
  .list.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(380px, 1fr)); align-content: start; }
  .repo { display: grid; grid-template-columns: 52px minmax(180px, 1.3fr) repeat(5, minmax(0, 1fr)) auto; gap: 14px; align-items: center; background: var(--bg-panel); border: 1px solid var(--border); border-radius: 10px; padding: 10px 14px; text-align: left; min-height: 82px; }
  .grid .repo { grid-template-columns: 52px 1fr auto; } .grid .cell { display: none; }
  .repo:hover { background: #0f2033; } .repo.sel { background: var(--bg-selected); border-color: var(--border-selected); box-shadow: 0 0 0 1px #1d6fb8 inset; }
  .nm { min-width: 0; display: flex; flex-direction: column; gap: 3px; } .nm b { font-size: 16px; }
  .cell { display: flex; flex-direction: column; gap: 3px; min-width: 0; font-size: 14px; border-left: 1px solid var(--border); padding-left: 14px; } .cell.wide { grid-column: span 4; } .c { display: flex; gap: 6px; align-items: center; font-size: 12.5px; }
  .acts { display: flex; gap: 8px; align-items: center; }
  .sel-bar { display: flex; align-items: center; gap: 14px; background: var(--bg-panel); border: 1px solid var(--border); border-radius: 10px; padding: 10px 14px; position: sticky; bottom: 0; }
  .vr { width: 1px; height: 22px; background: var(--border-strong); }
  @media (max-width: 1300px) { .repo { grid-template-columns: 52px minmax(160px, 1.4fr) repeat(3, minmax(0, 1fr)) auto; } .repo .cell:nth-of-type(2), .repo .cell:nth-of-type(5) { display: none; } }
</style>
