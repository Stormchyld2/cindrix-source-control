<script lang="ts">
  import Github from './lib/components/Github.svelte';
  import { onMount } from 'svelte';
  import { Layers, SquarePen, Clock, GitBranch, CirclePlay, Tag, Settings as Cog, Minus, Square, X, ChevronDown, Folder, Check, TriangleAlert, WifiOff } from '@lucide/svelte';
  import { app, type Screen } from './lib/stores/app.svelte';
  import { api } from './lib/api';
  import { runtime } from './lib/host/runtime';
  import Logo from './lib/components/Logo.svelte';
  import Menu from './lib/components/Menu.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import BusyBar from './lib/components/BusyBar.svelte';
  import RepoHeader from './lib/components/RepoHeader.svelte';
  import Repositories from './lib/screens/Repositories.svelte';
  import Changes from './lib/screens/Changes.svelte';
  import History from './lib/screens/History.svelte';
  import Branches from './lib/screens/Branches.svelte';
  import Actions from './lib/screens/Actions.svelte';
  import Releases from './lib/screens/Releases.svelte';
  import Settings from './lib/screens/Settings.svelte';

  const nav: { id: Screen; label: string; icon: typeof Layers }[] = [
    { id: 'repositories', label: 'Repositories', icon: Layers }, { id: 'changes', label: 'Changes', icon: SquarePen }, { id: 'history', label: 'History', icon: Clock },
    { id: 'branches', label: 'Branches', icon: GitBranch }, { id: 'actions', label: 'Actions', icon: CirclePlay }, { id: 'releases', label: 'Releases', icon: Tag },
  ];
  const needsRepo = (s: Screen) => ['changes', 'history', 'branches', 'actions', 'releases'].includes(s);
  const win = runtime().host.window;
  let maximized = $state(false);

  onMount(async () => {
    await app.boot();
    const s = app.prefs?.last_screen as Screen | undefined;
    if (s && app.prefs?.restore_last_workspace && app.activeId && nav.some((n) => n.id === s)) app.screen = s;
    if (app.activeId) await app.refreshStatus();
    api.github.repos(false).then((r) => (app.remoteList = r)).catch(() => {});
  });

  const gitLabel = $derived(app.info?.git.installed ? `Git: v${app.info.git.version}` : 'Git: not found');
  const ghState = $derived(app.gh?.state ?? 'disconnected');
  const ghLabel = $derived(ghState === 'connected' || ghState === 'rate_limited' ? 'Connected' : ghState === 'offline' ? 'Offline' : ghState === 'expired' ? 'Sign-in expired' : ghState === 'credential_missing' ? 'Reconnect needed' : ghState === 'permission_limited' ? 'Limited permissions' : ghState === 'credential_error' ? 'Credential storage error' : 'Not connected');
  const wsState = $derived(app.status ? (app.status.clean ? `Clean (${app.status.branch ?? 'detached'})` : `${app.status.changes.length} uncommitted changes`) : app.active ? 'Loading…' : 'No repository selected');
</script>

<div class="shell" class:noframe={!win}>
  <header class="title" data-tauri-drag-region onmousedown={(e) => { if (e.button === 0 && e.detail === 1 && (e.target as HTMLElement).closest('[data-tauri-drag-region]') === e.currentTarget && !(e.target as HTMLElement).closest('button')) void win?.startDrag(); }} ondblclick={() => win?.toggleMaximize()}>
    <div class="brand"><Logo size={46} /><div class="wm"><span class="w1">CINDRIX<sup>®</sup></span><span class="w2">SOURCE CONTROL</span></div></div>
    <div class="vr"></div>
    <div class="tag">Git &amp; GitHub Management</div>
    <div class="grow"></div>
    <div class="stat"><span class="dot" class:ok={app.info?.git.installed} class:danger={app.info && !app.info.git.installed}></span> {gitLabel}</div>
    <div class="vr small"></div>
    <button class="stat linkish" onclick={() => app.go('settings')} aria-label="GitHub connection status">
      <Github size={22} /> <span>GitHub: <b class:ok={ghState === 'connected' || ghState === 'rate_limited'} class:warn={ghState === 'offline' || ghState === 'expired' || ghState === 'credential_missing' || ghState === 'permission_limited' || ghState === 'credential_error'} class:muted={ghState === 'disconnected'}>{ghLabel}</b>{#if app.gh?.account && ghState !== 'disconnected'} <span class="muted">({app.gh.account.login})</span>{/if}</span>
    </button>
    {#if !app.online}<span class="badge warn"><WifiOff size={12} /> Offline</span>{/if}
    {#if win}
      <div class="wc">
        <button aria-label="Minimize" onclick={() => win.minimize()}><Minus size={16} /></button>
        <button aria-label="Maximize" onclick={() => win.toggleMaximize()}><Square size={14} /></button>
        <button aria-label="Close" class="x" onclick={() => win.close()}><X size={18} /></button>
      </div>
    {/if}
  </header>

  <nav class="side" aria-label="Main">
    {#each nav as n}
      <button class="nav" class:active={app.screen === n.id} aria-current={app.screen === n.id ? 'page' : undefined} onclick={() => app.go(n.id)}>
        <n.icon size={22} /> <span class="grow">{n.label}</span>
        {#if n.id === 'changes' && app.changeCount > 0}<span class="badge count">{app.changeCount}</span>{/if}
      </button>
    {/each}
    <div class="grow"></div>
    <div class="sep"></div>
    <button class="nav" class:active={app.screen === 'settings'} onclick={() => app.go('settings')}><Cog size={22} /> <span>Settings</span></button>
    <Menu align="left" label="Switch workspace" items={[...app.mappings.map((m) => ({ label: m.display_name, hint: m.id === app.activeId ? 'active' : '', onclick: () => void app.setActive(m.id) })), { label: '', divider: true, onclick: () => {} }, { label: 'Manage repositories…', onclick: () => app.go('repositories') }]}>
      {#snippet trigger()}
        <div class="ws">
          <div class="row"><Folder size={18} /><b>Workspace</b></div>
          <div class="wsn ellipsis">{app.active?.display_name ?? 'None selected'}</div>
          <div class="row wss"><span class="dot" class:ok={app.status?.clean} class:warn={app.status && !app.status.clean}></span><span class="grow ellipsis">{wsState}</span><ChevronDown size={16} /></div>
        </div>
      {/snippet}
    </Menu>
  </nav>

  <main class="main">
    {#if app.gitMissing}
      <div class="banner danger" style="margin:16px 20px 0"><TriangleAlert size={20} /><div class="selectable"><b>Git is not installed.</b> {app.info?.git.remediation ?? 'Install Git for Windows, then refresh in Settings.'}</div><button class="btn small" onclick={() => app.go('settings')}>Open Settings</button></div>
    {/if}
    {#if app.settingsWarning}<div class="banner warn" style="margin:12px 20px 0"><TriangleAlert size={18} /><div class="selectable">{app.settingsWarning}</div></div>{/if}
    {#if needsRepo(app.screen)}
      {#if app.active}
        <RepoHeader />
        {#if app.screen === 'changes'}<Changes />{:else if app.screen === 'history'}<History />{:else if app.screen === 'branches'}<Branches />{:else if app.screen === 'actions'}<Actions />{:else}<Releases />{/if}
      {:else}
        <div class="empty" style="flex:1"><Layers size={44} /><h2>Select a repository</h2><span>Choose or add a repository to see its changes, history, branches, Actions and releases.</span><button class="btn primary" onclick={() => app.go('repositories')}>Go to Repositories</button></div>
      {/if}
    {:else if app.screen === 'repositories'}<Repositories />
    {:else}<Settings />{/if}
  </main>
</div>
<Toasts /><BusyBar />

<style>
  .shell { display: grid; grid-template-columns: 236px 1fr; grid-template-rows: 78px 1fr; height: 100%; background: var(--bg-app); }
  .title { grid-column: 1 / -1; display: flex; align-items: center; gap: 14px; padding: 0 0 0 14px; background: linear-gradient(180deg, #0c1828, #09131f); border-bottom: 1px solid var(--border); }
  .brand { display: flex; align-items: center; gap: 10px; } .wm { display: flex; flex-direction: column; line-height: 1; }
  .w1 { font-size: 30px; letter-spacing: 3px; font-weight: 300; color: #e8f1fa; } .w1 sup { font-size: 10px; vertical-align: top; }
  .w2 { font-size: 15px; letter-spacing: 3px; margin-top: 2px; color: #cfe0ef; }
  .vr { width: 2px; height: 42px; background: linear-gradient(#1d6fb8, #0191f9); margin: 0 14px; } .vr.small { height: 24px; width: 1px; background: var(--border-strong); margin: 0 4px; }
  .tag { font-size: 16px; color: #d4dde7; }
  .stat { display: flex; align-items: center; gap: 8px; font-size: 15px; color: var(--text); background: none; border: none; padding: 6px 8px; border-radius: 8px; }
  .linkish:hover { background: var(--bg-hover); } .stat b { font-weight: 500; }
  .wc { display: flex; margin-left: 14px; align-self: stretch; } .wc button { width: 48px; border: none; background: none; color: var(--text); display: grid; place-items: center; } .wc button:hover { background: var(--bg-hover); } .wc .x:hover { background: #c42b1c; }
  .side { background: var(--bg-sidebar); border-right: 1px solid var(--border); padding: 16px 12px 14px; display: flex; flex-direction: column; gap: 4px; min-height: 0; }
  .nav { display: flex; align-items: center; gap: 14px; height: 46px; padding: 0 14px; border-radius: 8px; border: 1px solid transparent; background: none; color: #d4dde7; font-size: 16px; text-align: left; }
  .nav:hover { background: var(--bg-hover); } .nav.active { background: var(--bg-nav-active); border-color: #1d7fd0; color: #fff; }
  .sep { border-top: 1px solid var(--border); margin: 8px 8px; }
  .ws { width: 100%; background: var(--bg-raised); border: 1px solid var(--border-strong); border-radius: 10px; padding: 12px; display: flex; flex-direction: column; gap: 4px; text-align: left; margin-top: 10px; }
  .side :global(.menu) { width: 100%; } .side :global(.trig) { width: 100%; text-align: left; }
  .wsn { font-size: 15px; } .wss { font-size: 14px; }
  .main { display: flex; flex-direction: column; min-width: 0; min-height: 0; overflow: auto; }
</style>
