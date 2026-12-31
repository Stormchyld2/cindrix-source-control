<script lang="ts">
  import Github from './lib/components/Github.svelte';
  import { onMount } from 'svelte';
  import { Layers, FolderGit2, Files as FilesIcon, Cpu, FlaskConical, GitCompare, History as HistoryIcon, GitBranch, Workflow, Package, Settings as Cog, Minus, Square, X, ChevronDown, Folder, TriangleAlert, WifiOff, PanelLeftOpen, PanelLeftClose, Bell } from '@lucide/svelte';
  import NotificationsDialog from './lib/components/NotificationsDialog.svelte';
  import SwitchWorkspaceDialog from './lib/components/SwitchWorkspaceDialog.svelte';
  import logoUrl from './assets/cindrix-logo.png';
  import { app, type Screen } from './lib/stores/app.svelte';
  import { api } from './lib/api';
  import { runtime } from './lib/host/runtime';
  import Toasts from './lib/components/Toasts.svelte';
  import ContextMenu from './lib/components/ContextMenu.svelte';
  import BusyBar from './lib/components/BusyBar.svelte';
  import RepoHeader from './lib/components/RepoHeader.svelte';
  import Repositories from './lib/screens/Repositories.svelte';
  import Changes from './lib/screens/Changes.svelte';
  import Files from './lib/screens/Files.svelte';
  import Environment from './lib/screens/Environment.svelte';
  import CodeTesting from './lib/screens/CodeTesting.svelte';
  import ToolHost from './lib/tools/ToolHost.svelte';
  import { layout } from './lib/stores/layout.svelte';
  import { files as filesStore } from './lib/stores/files.svelte';
  import History from './lib/screens/History.svelte';
  import Branches from './lib/screens/Branches.svelte';
  import Actions from './lib/screens/Actions.svelte';
  import Releases from './lib/screens/Releases.svelte';
  import Settings from './lib/screens/Settings.svelte';

  const MODULE: Partial<Record<Screen, string>> = { files: 'files', environment: 'environment', testing: 'code_testing' };
  const allNav: { id: Screen; label: string; icon: typeof Layers }[] = [
    { id: 'repositories', label: 'Repositories', icon: FolderGit2 }, { id: 'files', label: 'Files', icon: FilesIcon }, { id: 'changes', label: 'Changes', icon: GitCompare }, { id: 'history', label: 'History', icon: HistoryIcon },
    { id: 'branches', label: 'Branches', icon: GitBranch }, { id: 'environment', label: 'Environment', icon: Cpu }, { id: 'testing', label: 'Code Testing', icon: FlaskConical }, { id: 'actions', label: 'Actions', icon: Workflow }, { id: 'releases', label: 'Releases', icon: Package },
  ];
  const nav = $derived(allNav.filter((n) => !MODULE[n.id] || app.moduleOn(MODULE[n.id]!)));
  /** Collapsed (icon-only) is the first-launch default; the user's choice is saved in preferences. */
  const collapsed = $derived(app.prefs?.nav_collapsed ?? true);
  let switching = $state(false); let notes = $state(false);
  const toggleNav = () => void app.setPref({ nav_collapsed: !collapsed });
  /** Terminal, Output and Problems belong to the IDE pages only; their sessions live in the tools store and survive page changes. */
  const ideScreen = $derived(['files', 'environment', 'testing'].includes(app.screen));
  const needsRepo = (s: Screen) => ['files', 'environment', 'testing', 'changes', 'history', 'branches', 'actions', 'releases'].includes(s);
  const win = runtime().host.window;
  let maximized = $state(false);

  onMount(async () => {
    await app.boot();
    await layout.load();
    window.addEventListener('beforeunload', (e) => { if (filesStore.dirtyCount) { e.preventDefault(); e.returnValue = ''; } });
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

<div class="shell" class:noframe={!win} style:--nav-w={collapsed ? '56px' : '236px'}>
  <header class="title" data-tauri-drag-region onmousedown={(e) => { if (e.button === 0 && e.detail === 1 && (e.target as HTMLElement).closest('[data-tauri-drag-region]') === e.currentTarget && !(e.target as HTMLElement).closest('button')) void win?.startDrag(); }} ondblclick={() => win?.toggleMaximize()}>
    <div class="brand"><img src={logoUrl} alt="Cindrix Source Control" height="44" /></div>
    <div class="vr"></div>
    <div class="tag">Git &amp; GitHub Management</div>
    <div class="grow"></div>
    <div class="stat"><span class="dot" class:ok={app.info?.git.installed} class:danger={app.info && !app.info.git.installed}></span> {gitLabel}</div>
    <div class="vr small"></div>
    <button class="stat linkish" onclick={() => app.go('settings')} aria-label="GitHub connection status">
      <Github size={22} /> <span>GitHub: <b class:ok={ghState === 'connected' || ghState === 'rate_limited'} class:warn={ghState === 'offline' || ghState === 'expired' || ghState === 'credential_missing' || ghState === 'permission_limited' || ghState === 'credential_error'} class:muted={ghState === 'disconnected'}>{ghLabel}</b>{#if app.gh?.account && ghState !== 'disconnected'} <span class="muted">({app.gh.account.login})</span>{/if}</span>
    </button>
    <button class="stat linkish bell" aria-label="Notification history{app.unreadErrors ? `, ${app.unreadErrors} new problems` : ''}" title="Notification history" onclick={() => (notes = true)}><Bell size={20} />{#if app.unreadErrors > 0}<span class="badge count">{app.unreadErrors}</span>{/if}</button>
    {#if !app.online}<span class="badge warn"><WifiOff size={12} /> Offline</span>{/if}
    {#if win}
      <div class="wc">
        <button aria-label="Minimize" onclick={() => win.minimize()}><Minus size={16} /></button>
        <button aria-label="Maximize" onclick={() => win.toggleMaximize()}><Square size={14} /></button>
        <button aria-label="Close" class="x" onclick={() => win.close()}><X size={18} /></button>
      </div>
    {/if}
  </header>

  <nav class="side" class:collapsed aria-label="Main">
    {#each nav as n}
      <button class="nav" class:active={app.screen === n.id} aria-current={app.screen === n.id ? 'page' : undefined} aria-label={n.label} title={collapsed ? n.label : undefined} onclick={() => app.go(n.id)}>
        <n.icon size={23} strokeWidth={1.75} />{#if !collapsed}<span class="grow">{n.label}</span>{/if}
        {#if n.id === 'changes' && app.changeCount > 0}<span class="badge count" class:dotted={collapsed} aria-label="{app.changeCount} uncommitted changes">{collapsed ? '' : app.changeCount}</span>{/if}
      </button>
    {/each}
    <div class="grow"></div>
    <div class="sep"></div>
    <button class="nav" class:active={app.screen === 'settings'} aria-label="Settings" title={collapsed ? 'Settings' : undefined} aria-current={app.screen === 'settings' ? 'page' : undefined} onclick={() => app.go('settings')}><Cog size={23} strokeWidth={1.75} />{#if !collapsed}<span>Settings</span>{/if}</button>
    {#if collapsed}
      <button class="nav" aria-label="Switch workspace" title="Switch workspace: {app.active?.display_name ?? 'none selected'}" onclick={() => (switching = true)}><Layers size={23} strokeWidth={1.75} /></button>
    {:else}
      <button class="ws" aria-label="Switch workspace" onclick={() => (switching = true)}>
        <div class="row"><Folder size={18} /><b>Workspace</b></div>
        <div class="wsn ellipsis">{app.active?.display_name ?? 'None selected'}</div>
        <div class="row wss"><span class="dot" class:ok={app.status?.clean} class:warn={app.status && !app.status.clean}></span><span class="grow ellipsis">{wsState}</span><ChevronDown size={16} /></div>
      </button>
    {/if}
    <button class="nav toggle" aria-label={collapsed ? 'Expand navigation' : 'Collapse navigation'} aria-expanded={!collapsed} title={collapsed ? 'Expand navigation' : 'Collapse navigation'} onclick={toggleNav}>
      {#if collapsed}<PanelLeftOpen size={23} strokeWidth={1.75} />{:else}<PanelLeftClose size={23} strokeWidth={1.75} /><span>Collapse</span>{/if}
    </button>
  </nav>

  <main class="main">
    <div class="page">
    {#if app.gitMissing}
      <div class="banner danger" style="margin:16px 20px 0"><TriangleAlert size={20} /><div class="selectable"><b>Git is not installed.</b> {app.info?.git.remediation ?? 'Install Git for Windows, then refresh in Settings.'}</div><button class="btn small" onclick={() => app.go('settings')}>Open Settings</button></div>
    {/if}
    {#if app.settingsWarning}<div class="banner warn" style="margin:12px 20px 0"><TriangleAlert size={18} /><div class="selectable">{app.settingsWarning}</div></div>{/if}
    {#if needsRepo(app.screen)}
      {#if app.active}
        <RepoHeader />
        {#if app.screen === 'files'}<Files />{:else if app.screen === 'environment'}<Environment />{:else if app.screen === 'testing'}<CodeTesting />{:else if app.screen === 'changes'}<Changes />{:else if app.screen === 'history'}<History />{:else if app.screen === 'branches'}<Branches />{:else if app.screen === 'actions'}<Actions />{:else}<Releases />{/if}
      {:else}
        <div class="empty" style="flex:1"><Layers size={44} /><h2>Select a repository</h2><span>Choose or add a repository to see its changes, history, branches, Actions and releases.</span><button class="btn primary" onclick={() => app.go('repositories')}>Go to Repositories</button></div>
      {/if}
    {:else if app.screen === 'repositories'}<Repositories />
    {:else}<Settings />{/if}
    </div>
    {#if app.moduleOn('panels') && ideScreen}<ToolHost />{/if}
  </main>
</div>
{#if notes}<NotificationsDialog onclose={() => (notes = false)} />{/if}
{#if switching}<SwitchWorkspaceDialog onclose={() => (switching = false)} />{/if}
<Toasts /><BusyBar /><ContextMenu />

<style>
  .shell { display: grid; grid-template-columns: var(--nav-w, 236px) 1fr; grid-template-rows: 56px 1fr; height: 100%; background: var(--bg-app); }
  .title { grid-column: 1 / -1; display: flex; align-items: center; gap: 14px; padding: 0 0 0 14px; background: linear-gradient(180deg, #0c1828, #09131f); border-bottom: 1px solid var(--border); }
  .brand { display: flex; align-items: center; } .brand img { display: block; height: 44px; width: auto; } .wm { display: flex; flex-direction: column; line-height: 1; }
  .w1 { font-size: 30px; letter-spacing: 3px; font-weight: 300; color: #e8f1fa; } .w1 sup { font-size: 10px; vertical-align: top; }
  .w2 { font-size: 15px; letter-spacing: 3px; margin-top: 2px; color: #cfe0ef; }
  .vr { width: 2px; height: 30px; background: linear-gradient(#1d6fb8, #0191f9); margin: 0 14px; } .vr.small { height: 24px; width: 1px; background: var(--border-strong); margin: 0 4px; }
  .tag { font-size: 16px; color: #d4dde7; }
  .stat { display: flex; align-items: center; gap: 8px; font-size: 15px; color: var(--text); background: none; border: none; padding: 6px 8px; border-radius: 8px; }
  .linkish:hover { background: var(--bg-hover); } .stat b { font-weight: 500; }
  .wc { display: flex; margin-left: 14px; align-self: stretch; } .wc button { width: 48px; border: none; background: none; color: var(--text); display: grid; place-items: center; } .wc button:hover { background: var(--bg-hover); } .wc .x:hover { background: #c42b1c; }
  .side { background: var(--bg-sidebar); border-right: 1px solid var(--border); padding: 16px 12px 14px; display: flex; flex-direction: column; gap: 4px; min-height: 0; }
  .nav { display: flex; align-items: center; gap: 14px; height: 46px; padding: 0 14px; border-radius: 8px; border: 1px solid transparent; background: none; color: #d4dde7; font-size: 16px; text-align: left; }
  .side.collapsed { padding: 10px 8px; align-items: center; } .side.collapsed .nav, .side.collapsed .ws { width: 40px; height: 40px; padding: 0; justify-content: center; position: relative; }
  .badge.dotted { position: absolute; top: 5px; right: 5px; width: 9px; height: 9px; min-width: 0; padding: 0; border-radius: 50%; }
  .toggle { color: var(--text-dim, #9fb1c3); }
  .nav:hover { background: var(--bg-hover); } .nav.active { background: var(--bg-nav-active); border-color: #1d7fd0; color: #fff; }
  .sep { border-top: 1px solid var(--border); margin: 8px 8px; }
  .ws { width: 100%; background: var(--bg-raised); border: 1px solid var(--border-strong); border-radius: 10px; padding: 12px; display: flex; flex-direction: column; gap: 4px; text-align: left; margin-top: 10px; }
  .side :global(.menu) { width: 100%; } .side :global(.trig) { width: 100%; text-align: left; }
  .wsn { font-size: 15px; } .wss { font-size: 14px; }
  /* The page scrolls inside its own region; the tool dock is a separate row below it, so nothing is covered or clipped. */
  .main { display: flex; flex-direction: column; min-width: 0; min-height: 0; overflow: hidden; }
  .page { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: auto; }
</style>
