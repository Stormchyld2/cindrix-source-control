<script lang="ts">
  import { onMount } from 'svelte';
  import { RefreshCw, Wrench, CircleCheck, CircleAlert, TriangleAlert } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { dev } from '../stores/devtasks.svelte';
  import { tools } from '../stores/tools.svelte';
  import { api } from '../api';
  import type { EnvProject, EnvTool, EnvDep } from '../types';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import DependencyTree from '../components/DependencyTree.svelte';
  import ToolchainPanel from '../components/ToolchainPanel.svelte';
  import type { ToolchainReport } from '../types';
  let ready = $state<ToolchainReport | null>(null);
  let remediate = $state<null | { p: EnvProject; program: string; args: string[]; why: string }>(null);
  onMount(() => { if (!dev.scanned) void dev.scan(); });
  const issues = (p: EnvProject) => {
    const v: string[] = [];
    if (p.node?.error) v.push(p.node.error);
    if (p.node && !p.node.error) { if (!p.node.lockfile) v.push('No lockfile: installs are not reproducible. Run an install once and commit the lockfile.'); if (!p.node.node_modules && (p.node.deps?.length ?? 0) > 0) v.push('Dependencies are declared but not installed (no node_modules folder).'); }
    // Cargo.lock presence is judged by the dependency tree, which knows about workspaces (members share the root lockfile).
    if (p.python && !p.python.venv && (p.python.deps?.length ?? 0) > 0) v.push('No virtual environment (.venv) was found for the Python dependencies.');
    return v;
  };
  /** Which prerequisite (if any) stops this project's install from running at all. */
  function blockedBy(p: EnvProject): string | null {
    const need = p.node && !p.node.error ? ['node', p.node.package_manager ?? 'npm'] : p.rust ? ['cargo', 'rustc'] : [];
    for (const id of need) { const t = ready?.tools.find((x) => x.id === id); if (t && t.state !== 'ok' && t.state !== 'outdated') return `${t.label} is not ready (${t.detail}). Set it up in "Development tools" above first.`; }
    return null;
  }
  /** Reproducible installs only: the lockfile is followed exactly and never rewritten. Updating versions is a separate decision the owner makes. */
  function installFor(p: EnvProject) {
    const blocked = blockedBy(p); if (blocked) { app.toast('error', 'A prerequisite is missing', blocked); document.querySelector('[aria-label="Toolchain"]')?.scrollIntoView({ behavior: 'smooth' }); return; }
    if (p.node && !p.node.error) {
      const pm = p.node.package_manager ?? 'npm'; const lock = p.node.lockfile;
      const args = pm === 'npm' ? (lock ? ['ci'] : ['install']) : pm === 'pnpm' ? (lock ? ['install', '--frozen-lockfile'] : ['install']) : (lock ? ['install', '--immutable'] : ['install']);
      remediate = { p, program: pm, args, why: lock ? `Installs exactly what ${lock} lists into node_modules and does not change the lockfile (fails instead if package.json and the lockfile disagree). To update versions, do that deliberately with your package manager.` : 'There is no lockfile, so this installs the newest versions allowed by package.json and creates one. Commit it afterwards.' };
    } else if (p.rust) remediate = { p, program: 'cargo', args: ['fetch', '--locked'], why: 'Downloads the crates listed in Cargo.lock into the Cargo cache (outside the repository). Fails instead of changing Cargo.lock. This does not compile anything; compiling is a separate step in Code Testing.' };
  }
  async function doRemediate() { const r = remediate!; remediate = null; await dev.runDef(`install|${r.p.dir}`, `Install dependencies (${r.p.dir || 'root'})`, { program: r.program, args: r.args, cwd: r.p.dir, modifies: true, confirmed: true, timeout_secs: 1800 }); await dev.scan(); const r2 = app.activeId; if (r2) ready = await api.env.toolchain(r2).catch(() => ready); }
</script>
<div class="env">
  <div class="top"><div><h2>Environment</h2><p class="muted">What this repository needs to build and run: manifests, lockfiles, dependencies and the tools on this computer. Nothing is installed or changed unless you confirm a specific command.</p></div>
    <div class="row"><button class="btn" disabled={dev.scanning} onclick={() => dev.scan()}><RefreshCw size={16} /> Rescan files</button></div></div>
  {#if dev.scanError}<div class="banner danger">{dev.scanError}</div>{/if}
  {#if dev.scanned && !dev.projects.length}<div class="card pad"><b>No project manifests were found.</b><div class="muted">Looked for package.json, Cargo.toml, requirements.txt and pyproject.toml (up to three folders deep, skipping node_modules and build output).</div></div>{/if}
  {#each dev.projects as p (p.dir)}
    <section class="card pad">
      <header><h3>{p.dir || 'Repository root'}</h3>{#each p.kinds as k}<span class="chip">{k === 'node' ? 'Node.js' : k === 'rust' ? 'Rust' : 'Python'}</span>{/each}{#if p.tauri}<span class="chip">Tauri app</span>{/if}
        <span class="grow"></span>{#if (p.node && !p.node.error && !p.node.node_modules && (p.node.deps?.length ?? 0)) || p.rust}<button class="btn small" onclick={() => installFor(p)}><Wrench size={14} /> {p.node ? 'Install dependencies…' : 'Fetch crates…'}</button>{/if}</header>
      <div class="facts">
        {#if p.node && !p.node.error}<span>Package manager: <b>{p.node.package_manager}</b> <span class="muted">({p.node.package_manager_source})</span></span><span>Lockfile: <b>{p.node.lockfile ?? 'none'}</b></span><span>node_modules: <b>{p.node.node_modules ? 'present' : 'absent'}</b></span>{/if}
        {#if p.rust}<span>Crate: <b>{p.rust.name ?? 'workspace'}</b></span><span>Cargo.lock in this folder: <b>{p.rust.lockfile ? `${p.rust.locked_packages} packages` : 'none (a workspace member uses the root lockfile)'}</b></span>{/if}
        {#if p.python}<span>Files: <b>{p.python.files?.join(', ')}</b></span><span>Virtual env: <b>{p.python.venv ?? 'none'}</b></span>{/if}
      </div>
      {#each issues(p) as i}<div class="banner warn small"><TriangleAlert size={16} /> {i}</div>{/each}
    </section>
  {/each}
  <ToolchainPanel onready={(r) => (ready = r)} />
  <DependencyTree />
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
