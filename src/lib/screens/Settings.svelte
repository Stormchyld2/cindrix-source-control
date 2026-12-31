<script lang="ts">
  import Github from '../components/Github.svelte';
  import EditorSettings from '../files/EditorSettings.svelte';
  import { Settings as Cog, Code, Folder, CirclePlay, Monitor, Shield, Info, Check, CircleCheck, Plus, Pencil, Trash2, RefreshCw, ExternalLink, Play, FileSearch, ShieldCheck, TriangleAlert, Link2 } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import { fullTs } from '../format';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import ConnectFolderDialog from '../components/ConnectFolderDialog.svelte';
  import RemoteDialog from '../components/RemoteDialog.svelte';
  import Dialog from '../components/Dialog.svelte';
  import type { MappingSummary, Preferences } from '../types';

  import type { Component } from 'svelte';
  type Tab = 'general' | 'editor' | 'git' | 'github' | 'repos' | 'actions' | 'interface' | 'security' | 'about';
  let tab = $state<Tab>('general');
  const tabs: [Tab, string, Component<any>][] = [['general', 'General', Cog], ['git', 'Git', Code], ['github', 'GitHub', Github], ['repos', 'Repositories', Folder], ['actions', 'Actions', CirclePlay], ['editor', 'Editor', Code], ['interface', 'Interface', Monitor], ['security', 'Security', Shield], ['about', 'About', Info]];
  const p = $derived(app.prefs);
  const save = async (patch: Partial<Preferences>) => { const r = await app.run('Saving', () => api.app.updatePrefs(patch), { refresh: false }); if (r) { app.prefs = r; applyScale(); } };
  const applyScale = () => { document.documentElement.style.zoom = String((app.prefs?.interface_scale ?? 100) / 100); };
  $effect(() => { app.prefs?.interface_scale; applyScale(); });

  let token = $state(''); let tokenType = $state<'fine' | 'classic'>('fine');
  const tokenUrl = $derived(tokenType === 'fine' ? 'https://github.com/settings/personal-access-tokens/new' : 'https://github.com/settings/tokens/new?scopes=repo,workflow&description=Cindrix%20Source%20Control');
  const looksLike = $derived(token.startsWith('github_pat_') ? 'fine' : /^gh[pous]_/.test(token) ? 'classic' : null); let connecting = $state(false); let showConnect = $state(false); let discon = $state(false);
  let gitPath = $state(''); let uName = $state(''); let uEmail = $state(''); let testMsg = $state<{ ok: boolean; text: string } | null>(null);
  let addDlg = $state(false); let edit = $state<MappingSummary | null>(null); let eName = $state(''); let rem = $state<MappingSummary | null>(null); let rm = $state<MappingSummary | null>(null); let mapSel = $state<string | null>(null);
  $effect(() => { if (p) { gitPath = p.git_path ?? ''; uName = p.git_user_name; uEmail = p.git_user_email; } });

  async function connect() { connecting = true; const r = await app.run('Verifying token with GitHub', () => api.github.connect(token), { refresh: false, success: 'Connected to GitHub. The token is stored in secure storage.' }); connecting = false; if (r) { token = ''; showConnect = false; app.gh = r; api.github.repos(true).then((x) => (app.remoteList = x)).catch(() => {}); } }
  async function disconnect() { discon = false; const r = await app.run('Disconnecting', () => api.github.disconnect(), { refresh: false, success: 'Disconnected. Local repositories and files were not changed.' }); if (r) { await app.refreshGithub(); } }
  async function chooseGit() { const f = await runtime().host.pick({ title: 'Select git.exe', directory: false }); if (f) { gitPath = f; await applyGit(); } }
  async function applyGit() { await save({ git_path: gitPath.trim() || null }); await app.loadInfo(); testMsg = null; }
  async function testGit() { await app.loadInfo(); const g = app.info?.git; testMsg = g?.installed ? { ok: true, text: `Git ${g.version} runs correctly (${g.path}).` } : { ok: false, text: g?.error ?? 'Git could not be started.' }; }
  async function testTransport() {
    if (!app.activeId) { testMsg = { ok: false, text: 'Select a repository with a remote first.' }; return; }
    try { const r = await api.app.testTransport(app.activeId); testMsg = { ok: true, text: `Git transport works: reached the remote (${r.heads} branch${r.heads === 1 ? '' : 'es'}) using ${r.auth}.` }; } catch (e) { const x = e as { message: string }; testMsg = { ok: false, text: `Git transport failed: ${x.message}` }; }
  }
  async function saveId() { await save({ git_user_name: uName, git_user_email: uEmail }); }
  async function saveMap() { const m = edit!; edit = null; await app.run('Saving', () => api.mapping.update(m.id, { display_name: eName })); }
  async function doRemove() { const m = rm!; rm = null; await app.run('Removing mapping', () => api.mapping.remove(m.id), { success: `${m.display_name} was forgotten. Local files were not touched.` }); }
  const rl = $derived(app.gh?.identity?.rate_limit);
  const rlPct = $derived(rl?.limit && rl.remaining !== null ? (rl.remaining! / rl.limit) * 100 : 0);
  const rlMin = $derived(rl?.reset ? Math.max(0, Math.round((rl.reset * 1000 - Date.now()) / 60000)) : null);
  const reqsOk = $derived(!!app.info?.git.installed && !!app.info?.credentials_secure);
  const webview = $derived((navigator.userAgent.match(/Edg\/([\d.]+)/)?.[0] ?? navigator.userAgent.split(' ').slice(-1)[0]).replace('Edg/', 'Microsoft Edge WebView2 '));
  const ghOk = $derived(app.gh?.state === 'connected' || app.gh?.state === 'rate_limited');
</script>

{#snippet appCard()}
  <section class="panel card"><h3><Cog size={18} /> Application</h3>
    <div><label class="label" for="ws">Workspace location (default parent folder for clones)</label><div class="row"><input id="ws" class="field mono" value={p?.workspace_location ?? ''} onchange={(e) => save({ workspace_location: e.currentTarget.value })} placeholder="D:\Cindrix\Workspace" /><button class="btn icon" aria-label="Browse" onclick={async () => { const d = await runtime().host.pick({ title: 'Choose the workspace folder', directory: true }); if (d) save({ workspace_location: d }); }}><Folder size={16} /></button></div></div>
    <div><label class="label" for="drv">Default repository view</label><select id="drv" class="field" value={p?.default_repo_view} onchange={(e) => save({ default_repo_view: e.currentTarget.value as never })}><option value="list">List View</option><option value="grid">Grid View</option></select></div>
    <label class="row"><input type="checkbox" checked={p?.restore_last_workspace} onchange={(e) => save({ restore_last_workspace: e.currentTarget.checked })} /> Restore last workspace on startup</label>
    <label class="row"><input type="checkbox" checked={p?.confirm_destructive} disabled /> Confirmations for destructive operations <span class="faint">(always on)</span></label>
    <div class="faint note">Update checks are not part of this build; nothing contacts the internet on startup.</div>
  </section>
  <section class="panel card"><h3><Monitor size={18} /> Preferences</h3>
    <div class="row"><label class="grow" for="th">Theme</label><select id="th" class="field" style="width:200px" disabled><option>Dark (Cindrix)</option></select></div>
    <div class="row"><label class="grow" for="sc">Interface scale</label><select id="sc" class="field" style="width:200px" value={String(p?.interface_scale)} onchange={(e) => save({ interface_scale: Number(e.currentTarget.value) })}>{#each [90, 100, 110, 125, 150] as s}<option value={String(s)}>{s}%{s === 100 ? ' (Default)' : ''}</option>{/each}</select></div>
    <div class="row"><label class="grow" for="dv">Diff viewer</label><select id="dv" class="field" style="width:200px" value={p?.diff_view} onchange={(e) => save({ diff_view: e.currentTarget.value as never })}><option value="side-by-side">Side-by-Side</option><option value="unified">Unified</option></select></div>
    <div class="row"><label class="grow" for="db">Default branch name</label><input id="db" class="field" style="width:200px" value={p?.default_branch_name} onchange={(e) => save({ default_branch_name: e.currentTarget.value.trim() || 'main' })} /></div>
    <div class="row"><label class="grow" for="ps">Pull strategy</label><select id="ps" class="field" style="width:200px" value={p?.pull_strategy} onchange={(e) => save({ pull_strategy: e.currentTarget.value as never })}><option value="merge">Merge</option><option value="rebase">Rebase</option><option value="ff_only">Fast-forward only</option></select></div>
    <label class="row"><input type="checkbox" checked={p?.show_ahead_behind} onchange={(e) => save({ show_ahead_behind: e.currentTarget.checked })} /> Show ahead/behind indicators</label>
    <label class="row"><input type="checkbox" checked={p?.auto_refresh} onchange={(e) => save({ auto_refresh: e.currentTarget.checked })} /> Auto-refresh repository status</label>
    <div class="label" style="margin-top:8px">Optional modules</div>
    {#each [['files', 'Files (editor, explorer, search)'], ['environment', 'Environment'], ['code_testing', 'Code Testing'], ['panels', 'Terminal, Output and Problems panels']] as [id, label]}
      <label class="row"><input type="checkbox" checked={app.moduleOn(id)} onchange={(e) => save({ disabled_modules: e.currentTarget.checked ? (p?.disabled_modules ?? []).filter((m) => m !== id) : [...(p?.disabled_modules ?? []), id] })} /> {label}</label>{/each}
    <div class="faint note">Turning a module off hides it. Your saved tasks, layouts and open files are kept and come back when you turn it on again.</div>
  </section>
{/snippet}

{#snippet gitCard()}
  <section class="panel card"><h3><Code size={18} /> Git Configuration</h3>
    {#if app.info?.git.installed}<div class="row"><CircleCheck size={22} class="ok" /><div class="grow"><b>Git: v{app.info.git.version} (Detected)</b><div class="muted mono ellipsis" style="font-size:12.5px">{app.info.git.path}</div></div></div>
    {:else}<div class="banner danger selectable"><TriangleAlert size={18} /><div><b>Git was not found.</b> {app.info?.git.remediation}</div></div>{/if}
    <div class="row"><input class="field mono" bind:value={gitPath} placeholder="Auto-detect (leave empty), or C:\Program Files\Git\cmd\git.exe" aria-label="Git path" /><button class="btn" onclick={chooseGit}><Folder size={15} /> Change Git Path</button></div>
    {#if gitPath !== (p?.git_path ?? '')}<div class="row"><button class="btn small primary" onclick={applyGit}>Apply path</button></div>{/if}
    <b class="row" style="margin-top:6px">User Identity</b>
    <div class="muted" style="font-size:13px">Used for commits made here only when Git has no identity configured. It does not change your global Git config.</div>
    <div class="row"><label class="muted" style="width:90px" for="un">User Name</label><input id="un" class="field" bind:value={uName} onchange={saveId} /></div>
    <div class="row"><label class="muted" style="width:90px" for="ue">User Email</label><input id="ue" class="field" bind:value={uEmail} onchange={saveId} /></div>
    {#if app.status}<div class="faint" style="font-size:13px">Active repository identity: {app.status.identity.name ?? '—'} &lt;{app.status.identity.email ?? '—'}&gt;</div>{/if}
    <div class="row"><span class="grow {testMsg ? (testMsg.ok ? 'ok' : 'danger') : ''}" role="status">{testMsg?.text ?? (app.info?.git.installed ? 'Git configuration is valid' : '')}</span><button class="btn" onclick={testGit}><Play size={14} /> Test Git</button></div>
  </section>
{/snippet}

{#snippet ghCard()}
  <section class="panel card"><h3><Github size={18} /> GitHub Connection</h3>
    {#if ghOk}<div class="row"><CircleCheck size={22} class="ok" /><b>Connected as {app.gh?.account?.login}</b></div>
    {:else if app.gh?.state === 'offline'}<div class="banner warn">{app.gh.message}{#if app.gh.account} Showing saved account <b>{app.gh.account.login}</b>.{/if} Local work is unaffected.</div>
    {:else if app.gh && ['expired', 'credential_missing', 'permission_limited', 'credential_error'].includes(app.gh.state)}<div class="banner warn"><TriangleAlert size={18} /> {app.gh.message}</div>
    {:else}<div class="muted">Not connected. Local Git works without an account. Connect to list private repositories, create repositories, and use Actions and Releases.</div>{/if}
    {#if app.gh?.account && app.gh.state !== 'disconnected'}
      <div class="kv"><span class="muted">Account</span><span>{app.gh.account.login}{#if app.gh.account.name} <span class="muted">({app.gh.account.name})</span>{/if}</span>
        <span class="muted">Authentication</span><span class="row"><ShieldCheck size={16} class="accent" /> {app.gh.auth_storage ?? app.info?.credential_backend}</span>
        <span class="muted">Scopes</span><span>{app.gh.identity?.fine_grained ? 'Fine-grained token' : (app.gh.account.scopes.join(', ') || '—')}</span>
        <span class="muted">Rate limit</span><span>{#if rl?.limit}{rl.remaining?.toLocaleString()} / {rl.limit.toLocaleString()}{rlMin !== null ? ` (resets in ${rlMin} min)` : ''}<div class="bar"><div style:width="{rlPct}%"></div></div>{:else}—{/if}</span></div>
      {#each app.gh.identity?.notes ?? [] as n}<div class="banner warn" style="font-size:13px"><TriangleAlert size={16} /> {n}</div>{/each}
    {/if}
    {#if showConnect || app.gh?.state === 'disconnected' || app.gh?.state === 'expired' || app.gh?.state === 'credential_missing' || (!app.gh?.account && !app.gh?.credential_present)}
      <div class="col">
        <label class="label" for="tt">Token type</label>
        <select id="tt" class="field" style="width:320px" bind:value={tokenType}><option value="fine">Fine-grained token (recommended)</option><option value="classic">Classic token</option></select>
        {#if tokenType === 'fine'}
          <div class="faint guide" style="font-size:13px">
            <b>Fine-grained tokens</b> are limited to the repositories you choose. On GitHub's page: pick the <b>Resource owner</b> (your account or organization), set <b>Repository access</b> (only the repositories you want to manage, or all), then under <b>Repository permissions</b> set:
            <ul><li><span class="kbd">Contents</span>: Read and write (clone, fetch, push, releases, tags)</li><li><span class="kbd">Metadata</span>: Read (added automatically)</li><li><span class="kbd">Actions</span>: Read and write (view runs, logs, artifacts and start workflows)</li><li><span class="kbd">Workflows</span>: Read and write (only if you push changes to workflow files)</li><li><span class="kbd">Administration</span>: Read and write (only for creating repositories or changing visibility)</li></ul>
            An organization may require an owner to approve the token. Private repositories must be included in the repository access list.
          </div>
        {:else}
          <div class="faint guide" style="font-size:13px"><b>Classic tokens</b> reach every repository your account can. Tick <span class="kbd">repo</span> (private repositories, releases, tags) and <span class="kbd">workflow</span> (Actions workflows). For organizations that use SAML single sign-on, authorize the token for that organization after creating it. The classic page opens with these scopes already selected.</div>
        {/if}
        <label class="label" for="tk">Paste the token here</label>
        <input id="tk" class="field mono" type="password" bind:value={token} placeholder={tokenType === 'fine' ? 'github_pat_…' : 'ghp_…'} autocomplete="off" spellcheck="false" />
        {#if looksLike && looksLike !== tokenType}<div class="warn" style="font-size:13px">This looks like a {looksLike === 'fine' ? 'fine-grained' : 'classic'} token, not a {tokenType === 'fine' ? 'fine-grained' : 'classic'} one. You can still connect; the token type is detected automatically.</div>{/if}
        <div class="faint" style="font-size:13px">The token is verified with GitHub, then stored only in {app.info?.credential_backend}. It is never written to settings, logs or command lines.</div>
        <div class="row"><button class="btn primary" disabled={!token.trim() || connecting} onclick={connect}>Connect</button><button class="btn" onclick={() => runtime().host.openUrl(tokenUrl)}>Create a {tokenType === 'fine' ? 'fine-grained' : 'classic'} token on GitHub <ExternalLink size={13} /></button>{#if showConnect}<button class="btn ghost" onclick={() => { showConnect = false; token = ''; }}>Cancel</button>{/if}</div></div>
    {/if}
    <div class="kv" style="margin-top:10px"><span class="muted">GitHub API</span><span>{#if app.gh?.state === 'connected' || app.gh?.state === 'rate_limited'}Live: connected{#if app.gh.checked_at} (checked {fullTs(app.gh.checked_at)}){/if}{:else}{app.gh?.state?.replace('_', ' ') ?? 'unknown'}{/if}</span>
      <span class="muted">Repository list</span><span>{#if app.remoteList?.source === 'live' && !app.remoteList.stale}Live ({app.remoteList.repos.length} repositories){:else if app.remoteList?.fetched_at}Saved copy from {fullTs(app.remoteList.fetched_at)} (not live){:else}Not loaded{/if}</span>
      <span class="muted">Git transport</span><span>{p?.git_transport === 'git-helper' ? 'Your Git credential helper / SSH' : 'Stored token via secure helper'} — separate from the API; use <b>Test Git</b> on the Git tab to check it</span></div>
    <div class="row">
      <button class="btn" disabled={!app.gh?.account} onclick={() => (showConnect = true)}><RefreshCw size={15} /> Re-authenticate</button>
      <button class="btn" onclick={() => app.refreshGithub(true)}>Refresh</button>
      <button class="btn danger" disabled={!app.gh?.account && !app.gh?.credential_present} onclick={() => (discon = true)}><Trash2 size={15} /> Disconnect</button></div>
    <div class="sep"></div>
    <b>Git transport (separate from the API sign-in)</b>
    <div class="row"><label class="grow" for="gt">Fetch / pull / push authenticate with</label><select id="gt" class="field" style="width:240px" value={p?.git_transport} onchange={(e) => save({ git_transport: e.currentTarget.value as never })}><option value="app-token">My GitHub token (via secure helper)</option><option value="git-helper">Git credential helper / SSH</option></select></div>
    <div class="row"><span class="grow faint" style="font-size:13px">A working API sign-in does not prove Git transport works. Test it against the active repository's remote.</span><button class="btn" onclick={testTransport}>Test Git transport</button></div>
    {#if testMsg && tab !== 'git' && tab !== 'general'}<div class={testMsg.ok ? 'ok' : 'danger'}>{testMsg.text}</div>{/if}
    {#if testMsg && (tab === 'general' || tab === 'git')}<div class={testMsg.ok ? 'ok' : 'danger'} role="status">{testMsg.text}</div>{/if}
  </section>
{/snippet}

{#snippet mapCard()}
  <section class="panel card"><h3><Folder size={18} /> Repository Mappings</h3><div class="muted" style="font-size:13px">Linked GitHub repositories and local directories.</div>
    <div class="tbl"><div class="th row"><span class="grow">Repository</span><span style="width:46%">Local Directory</span><span style="width:70px">Auto-Open</span></div>
      {#each app.mappings as m}<div class="tr row" class:on={mapSel === m.id} role="row" tabindex="0" onclick={() => (mapSel = m.id)} onkeydown={(e) => e.key === 'Enter' && (mapSel = m.id)}><span class="grow ellipsis">{m.display_name}</span><span style="width:46%" class="mono muted ellipsis" title={m.local_path}>{m.local_path}</span><span style="width:70px;text-align:center"><input type="checkbox" checked={m.auto_open} aria-label="Auto-open {m.display_name}" onchange={(e) => api.mapping.update(m.id, { auto_open: e.currentTarget.checked }).then(() => app.refreshMappings())} /></span></div>{:else}<div class="empty" style="padding:18px">No mappings yet.</div>{/each}</div>
    <div class="row" style="flex-wrap:wrap"><button class="btn primary" onclick={() => (addDlg = true)}><Plus size={15} /> Add Mapping</button>
      <button class="btn" disabled={!mapSel} onclick={() => { edit = app.mappings.find((m) => m.id === mapSel) ?? null; eName = edit?.display_name ?? ''; }}><Pencil size={14} /> Edit</button>
      <button class="btn" disabled={!mapSel} onclick={() => (rem = app.mappings.find((m) => m.id === mapSel) ?? null)}><Link2 size={14} /> Remotes…</button>
      <button class="btn danger" disabled={!mapSel} onclick={() => (rm = app.mappings.find((m) => m.id === mapSel) ?? null)}><Trash2 size={14} /> Remove</button></div>
  </section>
{/snippet}

{#snippet sysCard()}
  <section class="panel card"><h3><Info size={18} /> System Information</h3>
    <div class="kv wide"><span>Cindrix Source Control</span><span class="r">v{app.info?.version}-dev</span><span>Tauri</span><span class="r">v2</span><span>Svelte</span><span class="r">v5.x</span><span>TypeScript</span><span class="r">v5.x</span><span>Operating System</span><span class="r">{app.info?.os} ({app.info?.arch})</span><span>WebView</span><span class="r">{webview}</span><span>Credential storage</span><span class="r">{app.info?.credential_backend}</span><span>Settings file</span><span class="r mono ellipsis" title={app.info?.settings_path}>{app.info?.settings_path}</span></div>
    <div class="row {reqsOk ? 'ok' : 'warn'}">{#if reqsOk}<CircleCheck size={18} /> All system requirements are met.{:else}<TriangleAlert size={18} /> {!app.info?.git.installed ? 'Git is missing.' : 'Secure credential storage is unavailable; GitHub sign-in cannot be saved.'}{/if}</div>
  </section>
{/snippet}

<div class="page">
  <div class="head"><Cog size={42} class="hi" /><div><h1>Settings</h1><div class="muted">Configure Git, GitHub, repositories and application preferences</div></div></div>
  <div class="tabs big" role="tablist">{#each tabs as [id, l, I]}<button class="tab" role="tab" aria-selected={tab === id} class:active={tab === id} onclick={() => (tab = id)}><I size={18} /> {l}</button>{/each}</div>
  {#if p}
  <div class="body" class:three={tab === 'general'}>
    {#if tab === 'general'}<div class="colm">{@render appCard()}</div><div class="colm">{@render gitCard()}{@render ghCard()}</div><div class="colm">{@render mapCard()}{@render sysCard()}</div>
    {:else if tab === 'editor'}<div class="one"><EditorSettings /></div>
    {:else if tab === 'git'}<div class="one">{@render gitCard()}</div>
    {:else if tab === 'github'}<div class="one">{@render ghCard()}</div>
    {:else if tab === 'repos'}<div class="one">{@render mapCard()}</div>
    {:else if tab === 'actions'}<div class="one"><section class="panel card"><h3><CirclePlay size={18} /> Actions</h3><div class="selectable">GitHub Actions is an optional online service shown in the Actions tab. This app does not run workflows or include a runner; GitHub does. Workflows run on remote refs, never on uncommitted local changes. Downloaded artifacts are saved as ZIP files to a folder you choose and are never opened or executed automatically.</div><div class="kv"><span class="muted">Requires</span><span>GitHub connection with <span class="kbd">workflow</span> scope</span><span class="muted">Status</span><span>{ghOk ? 'Available' : 'Connect GitHub to use Actions'}</span></div></section></div>
    {:else if tab === 'interface'}<div class="one">{@render appCard()}</div>
    {:else if tab === 'security'}<div class="one"><section class="panel card selectable"><h3><Shield size={18} /> Security</h3>
      <div class="kv"><span class="muted">Credential storage</span><span>{app.info?.credential_backend} {#if app.info?.credentials_secure}<span class="badge ok">secure</span>{:else}<span class="badge warn">not secure</span>{/if}</span><span class="muted">Where tokens live</span><span>Only in the OS credential store. Never in settings.json, repositories, logs or command-line arguments.</span><span class="muted">Git transport</span><span>The token reaches Git through an environment variable and an askpass helper, not through arguments or URLs.</span><span class="muted">Commands</span><span>Git is always started with argument arrays (no shell). The app has no terminal and no arbitrary command execution.</span></div>
      <b>Trust boundaries</b><ul class="tb"><li><b>Hooks:</b> repository hooks run when Git commits, exactly as they do in your terminal. If a hook rejects a commit, the error is shown and nothing is committed. Only open repositories you trust.</li><li><b>Filters / credential helpers:</b> Git may run helpers configured in a repository. External diff drivers, textconv and fsmonitor are disabled for diffs and status.</li><li><b>Remote content:</b> workflow logs, release notes and artifacts are treated as untrusted: shown as text, saved as files, never executed.</li><li><b>Destructive actions</b> (discard, delete branch/tag, repoint remote, restore over edits, publish) always require explicit confirmation. Force-push, hard reset and history rewriting are not offered.</li></ul></section></div>
    {:else}<div class="one"><section class="panel card selectable"><h3><Info size={18} /> About</h3><div class="kv"><span class="muted">Version</span><span>{app.info?.version}-dev</span><span class="muted">Source</span><button class="lnk" onclick={() => runtime().host.openUrl('https://github.com/Stormchyld2/cindrix-source-control')}>github.com/Stormchyld2/cindrix-source-control</button><span class="muted">Stack</span><span>Svelte 5 · TypeScript · Tauri 2 · Rust · native Git · GitHub REST</span><span class="muted">Storage</span><span>JSON files only. No SQL or SQLite.</span></div><div class="faint">Status: development build pending owner acceptance. The logo shown is a placeholder mark.</div></section></div>{/if}
  </div>
  {/if}
</div>

{#if addDlg}<ConnectFolderDialog onclose={() => (addDlg = false)} />{/if}
{#if rem}<RemoteDialog repo={rem.id} onclose={() => (rem = null)} />{/if}
{#if edit}<Dialog title="Edit mapping" onclose={() => (edit = null)} width={460}><div><label class="label" for="en">Display name</label><input id="en" class="field" bind:value={eName} /></div><div class="muted mono" style="font-size:13px">{edit.local_path}</div>{#snippet footer()}<button class="btn" onclick={() => (edit = null)}>Cancel</button><button class="btn primary" disabled={!eName.trim()} onclick={saveMap}>Save</button>{/snippet}</Dialog>{/if}
{#if rm}<ConfirmDialog title="Forget this repository?" confirmLabel="Forget mapping" onconfirm={doRemove} oncancel={() => (rm = null)}><b>{rm.display_name}</b> is removed from this list only. <span class="mono">{rm.local_path}</span> and its files stay untouched.</ConfirmDialog>{/if}
{#if discon}<ConfirmDialog title="Disconnect GitHub?" confirmLabel="Disconnect" onconfirm={disconnect} oncancel={() => (discon = false)}>The saved token is deleted from secure storage. Your local repositories and files are <b>not</b> deleted or changed. You can reconnect any time.</ConfirmDialog>{/if}

<style>
  .page { padding: 18px 20px 20px; display: flex; flex-direction: column; gap: 14px; } .head { display: flex; gap: 14px; align-items: center; } .head :global(.hi) { color: #8ec8f5; } h1 { font-size: 26px; }
  .tabs.big { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 10px; padding: 6px; gap: 4px; } .tabs.big .tab { border: 1px solid transparent; border-radius: 8px; margin: 0; padding: 10px 22px; flex: 1; justify-content: center; } .tabs.big .tab.active { background: var(--primary); border-color: #4db3ff; }
  .body { display: grid; gap: 14px; } .body.three { grid-template-columns: repeat(3, minmax(0, 1fr)); align-items: start; } .colm { display: flex; flex-direction: column; gap: 14px; min-width: 0; } .one { max-width: 860px; display: flex; flex-direction: column; gap: 14px; }
  .card { padding: 16px; display: flex; flex-direction: column; gap: 12px; } .card h3 { font-size: 18px; display: flex; gap: 10px; align-items: center; } .card h3 :global(svg) { color: #8ec8f5; } .note { font-size: 12.5px; }
  .kv { display: grid; grid-template-columns: 120px 1fr; gap: 8px 12px; align-items: center; } .kv.wide { grid-template-columns: 1fr auto; } .kv .r { text-align: right; max-width: 220px; } :global(.accent) { color: #4db3ff; }
  .bar { height: 7px; background: #0a1a2a; border-radius: 4px; margin-top: 4px; overflow: hidden; } .bar div { height: 100%; background: var(--ok); } .sep { border-top: 1px solid var(--border); margin: 4px 0; }
  .tbl { border: 1px solid var(--border); border-radius: 8px; overflow: hidden; } .th { padding: 8px 12px; color: var(--text-muted); border-bottom: 1px solid var(--border); background: #0a1522; } .tr { padding: 8px 12px; border-bottom: 1px solid var(--border); } .tr.on { background: var(--bg-selected); }
  .tb { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; } .lnk { background: none; border: none; color: var(--primary-hover); padding: 0; text-align: left; text-decoration: underline; }
</style>
