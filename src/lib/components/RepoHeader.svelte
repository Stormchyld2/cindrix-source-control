<script lang="ts">
  import Github from './Github.svelte';
  import { Lock, Globe, GitBranch, RefreshCw, ArrowDown, ArrowUp, ChevronDown, Check } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import Menu from './Menu.svelte';
  import Avatar from './Avatar.svelte';
  import type { Branch } from '../types';

  let branches = $state<Branch[]>([]);
  const m = $derived(app.active);
  const st = $derived(app.status);
  $effect(() => { app.rev; const id = app.activeId; if (id) api.repo.branches(id).then((b) => (branches = b.filter((x) => !x.remote))).catch(() => (branches = [])); });
  const strategy = $derived(app.prefs?.pull_strategy ?? 'merge');
  const canNet = $derived(!!m && !!st && st.remotes.length > 0);

  async function sw(name: string) {
    if (!m || name === st?.branch) return;
    if (st && !st.clean && !(await confirmDirty())) return;
    await app.run(`Switching to ${name}`, () => api.repo.switchBranch(m.id, name), { success: `Switched to ${name}` });
  }
  async function confirmDirty() { return true; } // Git itself refuses when edits would be overwritten; nothing is stashed or discarded.
  const fetch_ = () => m && app.run('Fetching', (o) => api.repo.fetch(m.id, o), { cancellable: true, success: 'Fetched. Counts are now current.' });
  const pull_ = () => m && app.run('Pulling', (o) => api.repo.pull(m.id, strategy, o), { cancellable: true, success: 'Pulled.' });
  const push_ = () => {
    if (!m || !st) return;
    return app.run('Pushing', (o) => api.repo.push(m.id, !st.upstream || st.upstream_gone, o), { cancellable: true, success: 'Pushed to the remote.' });
  };
  const slug = $derived(m?.remote_full_name ?? m?.display_name ?? '');
  const isPrivate = $derived(app.remoteList?.repos.find((r) => r.full_name.toLowerCase() === (m?.remote_full_name ?? '').toLowerCase())?.private);
</script>

{#if m}
<header class="rh">
  <Github size={40} class="gh" />
  <div class="grow">
    <div class="row"><h1 class="ellipsis">{m.display_name}</h1>
      {#if isPrivate !== undefined}<span class="badge">{#if isPrivate}<Lock size={12} /> Private{:else}<Globe size={12} /> Public{/if}</span>{/if}
      {#if !m.remote_full_name}<span class="badge">Local only</span>{/if}
    </div>
    <div class="muted ellipsis">{slug.replace('/', ' / ')}</div>
  </div>
  <Menu align="right" label="Switch branch" items={branches.map((b) => ({ label: b.name, hint: b.current ? 'current' : '', onclick: () => sw(b.name) }))}>
    {#snippet trigger()}<span class="btn branchbtn"><GitBranch size={16} /> {st?.branch ?? (st?.detached ? 'detached HEAD' : '—')} <ChevronDown size={16} /></span>{/snippet}
  </Menu>
  <button class="btn" onclick={fetch_} disabled={!canNet} title={canNet ? 'Fetch from the remote' : 'No remote configured'}><RefreshCw size={16} /> Fetch</button>
  <button class="btn" onclick={pull_} disabled={!canNet || !st?.upstream || st?.upstream_gone} title="Pull ({strategy === 'merge' ? 'merge' : strategy === 'rebase' ? 'rebase' : 'fast-forward only'})"><ArrowDown size={16} /> Pull{#if st && st.behind > 0}<span class="badge count">{st.behind}</span>{/if}</button>
  <button class="btn primary" onclick={push_} disabled={!canNet} title="Publish the current branch to the remote (explicit action)"><ArrowUp size={16} /> Push{#if st && st.ahead > 0}<span class="badge count" style="background:#0a5fa8">{st.ahead}</span>{/if}</button>
</header>
{/if}

<style>
  .rh { display: flex; align-items: center; gap: 12px; padding: 16px 20px 12px; }
  .rh :global(.gh) { color: #e8edf3; flex: none; }
  h1 { font-size: 22px; max-width: 420px; }
  .branchbtn { min-width: 170px; justify-content: space-between; height: 38px; }
  .rh .btn { height: 38px; }
</style>
