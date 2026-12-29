<script lang="ts">
  import { onMount } from 'svelte';
  import { RefreshCw, Wrench, CircleCheck, CircleAlert, TriangleAlert } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { dev } from '../stores/devtasks.svelte';
  import { tools } from '../stores/tools.svelte';
  import { api } from '../api';
  import type { EnvProject, EnvTool, EnvDep } from '../types';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  let checking = $state(false); let toolList = $state<EnvTool[] | null>(null); let filter = $state(''); let showDev = $state(true);
  let remediate = $state<null | { p: EnvProject; program: string; args: string[]; why: string }>(null);
  onMount(() => { if (!dev.scanned) void dev.scan(); });
  async function check() { const r = app.activeId; if (!r) return; checking = true; try { toolList = (await api.env.checkTools(r)).tools; } catch (e) { app.fail(e); } finally { checking = false; } }
  const depState = (d: EnvDep, p: EnvProject) => (p.kinds.includes('node') && p.node?.node_modules !== undefined && d.installed == null ? (p.node.node_modules ? 'missing' : 'not installed') : d.installed && d.locked && d.installed !== d.locked ? 'differs from lock' : d.installed ? 'installed' : d.locked ? 'locked' : 'declared');
  const issues = (p: EnvProject) => {
    const v: string[] = [];
    if (p.node?.error) v.push(p.node.error);
    if (p.node && !p.node.error) { if (!p.node.lockfile) v.push('No lockfile: installs are not reproducible. Run an install once and commit the lockfile.'); if (!p.node.node_modules && (p.node.deps?.length ?? 0) > 0) v.push('Dependencies are declared but not installed (no node_modules folder).'); }
    if (p.rust && !p.rust.lockfile) v.push('Cargo.lock is missing.');
    if (p.python && !p.python.venv && (p.python.deps?.length ?? 0) > 0) v.push('No virtual environment (.venv) was found for the Python dependencies.');
    return v;
  };
  function installFor(p: EnvProject) {
    if (p.node && !p.node.error) { const pm = p.node.package_manager ?? 'npm'; const args = pm === 'npm' ? (p.node.lockfile ? ['ci'] : ['install']) : pm === 'pnpm' ? (p.node.lockfile ? ['install', '--frozen-lockfile'] : ['install']) : ['install']; remediate = { p, program: pm, args, why: `Downloads the packages listed in ${p.node.lockfile ?? 'package.json'} from the package registry and writes them into the node_modules folder.` }; }
    else if (p.rust) remediate = { p, program: 'cargo', args: ['fetch'], why: 'Downloads the crates listed in Cargo.lock into the Cargo cache (outside the repository).' };
  }
  async function doRemediate() { const r = remediate!; remediate = null; await dev.runDef(`install|${r.p.dir}`, `Install dependencies (${r.p.dir || 'root'})`, { program: r.program, args: r.args, cwd: r.p.dir, modifies: true, confirmed: true, timeout_secs: 1800 }); await dev.scan(); }
  const rows = (p: EnvProject): EnvDep[] => [...(p.node?.deps ?? []), ...(p.rust?.deps ?? []), ...(p.python?.deps ?? [])].filter((d) => (showDev || !d.dev) && d.name.toLowerCase().includes(filter.toLowerCase()));
</script>
<div class="env">
  <div class="top"><div><h2>Environment</h2><p class="muted">What this repository needs to build and run: manifests, lockfiles, dependencies and the tools on this computer. Nothing is installed or changed unless you confirm a specific command.</p></div>
    <div class="row"><button class="btn" disabled={dev.scanning} onclick={() => dev.scan()}><RefreshCw size={16} /> Rescan files</button><button class="btn primary" disabled={checking} onclick={check} title="Runs short version checks such as node --version">{checking ? 'Checking…' : 'Check tools'}</button></div></div>
  {#if dev.scanError}<div class="banner danger">{dev.scanError}</div>{/if}
  {#if dev.scanned && !dev.projects.length}<div class="card pad"><b>No project manifests were found.</b><div class="muted">Looked for package.json, Cargo.toml, requirements.txt and pyproject.toml (up to three folders deep, skipping node_modules and build output).</div></div>{/if}
  {#each dev.projects as p (p.dir)}
    <section class="card pad">
      <header><h3>{p.dir || 'Repository root'}</h3>{#each p.kinds as k}<span class="chip">{k === 'node' ? 'Node.js' : k === 'rust' ? 'Rust' : 'Python'}</span>{/each}{#if p.tauri}<span class="chip">Tauri app</span>{/if}
        <span class="grow"></span>{#if (p.node && !p.node.error && !p.node.node_modules && (p.node.deps?.length ?? 0)) || p.rust}<button class="btn small" onclick={() => installFor(p)}><Wrench size={14} /> {p.node ? 'Install dependencies…' : 'Fetch crates…'}</button>{/if}</header>
      <div class="facts">
        {#if p.node && !p.node.error}<span>Package manager: <b>{p.node.package_manager}</b> <span class="muted">({p.node.package_manager_source})</span></span><span>Lockfile: <b>{p.node.lockfile ?? 'none'}</b></span><span>node_modules: <b>{p.node.node_modules ? 'present' : 'absent'}</b></span>{/if}
        {#if p.rust}<span>Crate: <b>{p.rust.name ?? 'workspace'}</b></span><span>Cargo.lock: <b>{p.rust.lockfile ? `${p.rust.locked_packages} packages` : 'none'}</b></span>{/if}
        {#if p.python}<span>Files: <b>{p.python.files?.join(', ')}</b></span><span>Virtual env: <b>{p.python.venv ?? 'none'}</b></span>{/if}
      </div>
      {#each issues(p) as i}<div class="banner warn small"><TriangleAlert size={16} /> {i}</div>{/each}
      {#if rows(p).length || filter}
        <div class="row"><input class="field small" placeholder="Filter dependencies" aria-label="Filter dependencies" bind:value={filter} /><label class="muted"><input type="checkbox" bind:checked={showDev} /> Show dev dependencies</label></div>
        <table class="t" aria-label="Dependencies of {p.dir || 'the repository'}"><thead><tr><th>Package</th><th>Declared</th><th>Locked</th><th>Installed</th><th>State</th></tr></thead><tbody>
          {#each rows(p) as d (d.name + d.dev)}<tr><td>{d.name}{#if d.dev}<span class="muted"> (dev)</span>{/if}</td><td>{d.range}</td><td>{d.locked ?? '—'}</td><td>{d.installed ?? '—'}</td><td class={depState(d, p).replace(/ /g, '-')}>{depState(d, p)}</td></tr>{/each}
        </tbody></table><div class="muted small">Direct dependencies only. Declared comes from the manifest, Locked from the lockfile, Installed from the folder on disk.</div>
      {/if}
    </section>
  {/each}
  {#if toolList}
    <section class="card pad"><h3>Tools on this computer</h3>
      <table class="t" aria-label="Tools"><thead><tr><th></th><th>Tool</th><th>Version</th><th>Needed for</th><th>If missing</th></tr></thead><tbody>
        {#each toolList as t (t.id)}<tr><td>{#if t.found}<CircleCheck size={16} class="ok" />{:else}<CircleAlert size={16} class="bad" />{/if}</td><td>{t.label}</td><td>{t.version || 'not found'}</td><td>{t.needed_for}</td><td>{t.how_to_fix}</td></tr>{/each}
      </tbody></table></section>
  {/if}
  {#if tools.runList.some((r) => r.label.startsWith('Install dependencies'))}<div class="muted">Installer output is in the Output panel.</div>{/if}
</div>
{#if remediate}
  <ConfirmDialog title="Run this command?" confirmLabel="Run command" danger={false} onconfirm={doRemediate} oncancel={() => (remediate = null)}>
    <p>This will change files on this computer.</p><p><code class="cmd">{remediate.program} {remediate.args.join(' ')}</code></p><p class="muted">Folder: {remediate.p.dir || 'repository root'}</p><p>{remediate.why}</p><p class="muted">Output appears in the Output panel. You can cancel it there.</p>
  </ConfirmDialog>
{/if}
<style>
  .env { display: flex; flex-direction: column; gap: 14px; padding: 18px 20px; overflow: auto; } .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; } .row { display: flex; gap: 10px; align-items: center; } h2, h3 { margin: 0; } .pad { padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
  header { display: flex; gap: 8px; align-items: center; } .chip { background: #12314f; border: 1px solid #1d7fd055; border-radius: 12px; padding: 1px 10px; font-size: 12.5px; } .facts { display: flex; gap: 22px; flex-wrap: wrap; }
  .t { width: 100%; border-collapse: collapse; font-size: 13.5px; } .t th { text-align: left; color: var(--text-dim, #9fb1c3); font-weight: 500; padding: 4px 8px; } .t td { padding: 4px 8px; border-top: 1px solid var(--border); } .missing, .not-installed { color: #e6b450; } .differs-from-lock { color: #e0626b; } .installed { color: #4ec98a; }
  .cmd { background: #07101b; padding: 4px 8px; border-radius: 4px; font-family: Consolas, monospace; } .small { font-size: 12.5px; } :global(.ok) { color: #4ec98a; } :global(.bad) { color: #e0626b; }
</style>
