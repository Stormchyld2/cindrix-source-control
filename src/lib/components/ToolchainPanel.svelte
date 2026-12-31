<script lang="ts">
  import { onMount } from 'svelte';
  import { CircleCheck, CircleAlert, TriangleAlert, RefreshCw, Download, FolderSearch, ShieldCheck, Route } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { dev } from '../stores/devtasks.svelte';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import type { InstallPlan, ToolStatus, ToolchainReport } from '../types';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';

  let { onready }: { onready?: (r: ToolchainReport) => void } = $props();
  let report = $state<ToolchainReport | null>(null); let busy = $state(false); let err = $state('');
  let plan = $state<InstallPlan | null>(null); let running = $state(false); let outcome = $state<null | { tool: string; ok: boolean; message: string; status?: ToolStatus }>(null);
  let pathPlan = $state<null | { tool: ToolStatus; dir: string; program: string; args: string[]; changes: string[] }>(null);

  async function scan() { const r = app.activeId; if (!r) return; busy = true; err = ''; try { report = await api.env.toolchain(r); onready?.(report); } catch (e) { err = (e as Error).message; } finally { busy = false; } }
  onMount(() => { void scan(); });

  const STATE: Record<string, { text: string; cls: string }> = {
    ok: { text: 'Ready', cls: 'ok' }, missing: { text: 'Missing', cls: 'bad' }, incompatible: { text: 'Incompatible version', cls: 'bad' }, outdated: { text: 'Outdated', cls: 'warn' },
    installed_not_on_path: { text: 'Installed, not on PATH', cls: 'warn' }, installed_unconfigured: { text: 'Installed, no toolchain', cls: 'warn' }, version_unknown: { text: 'Version unknown', cls: 'warn' },
    detection_failed: { text: 'Detection failed', cls: 'bad' }, not_required: { text: 'Not required', cls: 'muted' },
  };
  const canInstall = (t: ToolStatus) => ['missing', 'incompatible', 'outdated', 'installed_unconfigured'].includes(t.state);
  async function review(t: ToolStatus) {
    const r = app.activeId; if (!r) return; outcome = null;
    try { plan = await api.env.installPlan(r, t.id === 'rustc' || t.id === 'cargo' ? (t.state === 'installed_unconfigured' ? t.id : t.id) : t.id); } catch (e) { app.fail(e); }
  }
  /** Run the confirmed plan step by step through the shared process service. Stops at the first failure. */
  async function execute() {
    const p = plan!; const repo = app.activeId!; running = true; plan = null; outcome = null; let ok = true; let message = '';
    for (const s of p.steps) {
      if (s.type === 'open') { await runtime().host.openUrl(s.url).catch(app.fail); message = 'The official page was opened in your browser. Install the tool there, then choose Rescan.'; break; }
      if (s.type === 'download') {
        try { const d = await api.env.downloadInstaller(repo, s.tool); app.toast('success', 'Installer downloaded and verified', `SHA-256 ${d.sha256.slice(0, 16)}… matches the publisher's checksum.`); } catch (e) { ok = false; message = (e as Error).message; app.fail(e); break; }
        continue;
      }
      const good = await dev.runDef(`toolchain|${p.tool}|${s.display}`, `Install ${p.label}`, { program: s.program, args: s.args, env: s.env, modifies: true, confirmed: true, timeout_secs: 3600 });
      if (!good) { ok = false; message = `The step "${s.display}" did not finish successfully. The output is in the Output panel; nothing further was run. Cancelling does not undo changes an installer already made.`; break; }
    }
    if (ok && p.steps.every((s) => s.type !== 'open')) {
      const v = await api.env.verifyTool(repo, p.tool).catch((e) => { app.fail(e); return null; });
      outcome = { tool: p.label, ok: v?.state === 'ok', message: v ? `${v.note ?? ''} ${v.detail}`.trim() : 'Verification could not run.', status: v ?? undefined };
    } else outcome = { tool: p.label, ok: false, message: message || 'Nothing was installed.' };
    running = false; await scan(); await dev.scan();
  }
  async function verify(t: ToolStatus) { const r = app.activeId!; try { const v = await api.env.verifyTool(r, t.id); outcome = { tool: t.label, ok: v.state === 'ok', message: `${v.note ?? ''} ${v.detail}`.trim(), status: v }; await scan(); } catch (e) { app.fail(e); } }
  async function locate(t: ToolStatus) {
    const dir = await runtime().host.pick({ title: `Folder that contains ${t.label}`, directory: true }); if (!dir) return;
    const v = await api.env.verifyTool(app.activeId!, t.id, [dir]).catch((e) => { app.fail(e); return null; });
    if (v) { outcome = { tool: t.label, ok: v.state === 'ok', message: `${v.note ?? ''} ${v.detail}`.trim(), status: v }; await scan(); }
  }
  async function reviewPath(t: ToolStatus) {
    if (!t.location) return; const dir = t.location.replace(/[\\/][^\\/]*$/, ''); const r = await api.env.pathPlan(app.activeId!, dir);
    if (!r.available) { app.toast('error', 'Not available', r.unavailable_reason ?? ''); return; } pathPlan = { tool: t, dir, program: r.program, args: r.args, changes: r.changes };
  }
  async function doPath() { const p = pathPlan!; pathPlan = null; const ok = await dev.runDef(`path|${p.tool.id}`, `Add ${p.tool.label} to PATH`, { program: p.program, args: p.args, modifies: true, confirmed: true, timeout_secs: 60 }); if (ok) await verify(p.tool); }
  const next = $derived(report?.setup_order.map((id) => report!.tools.find((t) => t.id === id)!).find((t) => t && canInstall(t)) ?? null);
</script>

<section class="card pad tc" aria-label="Toolchain">
  <header><ShieldCheck size={18} /><h3>Development tools</h3><span class="grow"></span>
    <button class="btn small" disabled={busy || running} onclick={scan}><RefreshCw size={14} /> Rescan</button></header>
  <div class="muted small">What this repository needs, found on PATH, in standard install folders and in the Windows registry. Detection only runs short version checks. Nothing is installed unless you review a plan and confirm it.</div>
  {#if err}<div class="banner danger">{err}</div>{/if}
  {#if report}
    {#if report.ready}<div class="banner ok" role="status"><CircleCheck size={18} /> Every required tool was found and meets the project requirements. <span class="muted">This is environment readiness, not proof the project compiles.</span></div>
    {:else}<div class="banner warn" role="status"><TriangleAlert size={18} /> {report.blocking.length} prerequisite{report.blocking.length === 1 ? '' : 's'} need attention before the project is ready.</div>{/if}
    {#if next && !running}
      <div class="guide" aria-label="Guided setup"><Route size={16} /> <b>Guided setup</b> works in dependency order and asks before every step. Next: <b>{next.label}</b>.
        <ol>{#each report.setup_order as id, i}{@const t = report.tools.find((x) => x.id === id)}{#if t}<li class:cur={t.id === next.id}>{t.label} <span class="chip {STATE[t.state]?.cls}">{STATE[t.state]?.text}</span></li>{/if}{/each}</ol>
        <button class="btn primary small" onclick={() => review(next)}><Download size={14} /> Review step: {next.label}…</button></div>
    {/if}
    {#if outcome}<div class="banner {outcome.ok ? 'ok' : 'warn'}" role="status">{#if outcome.ok}<CircleCheck size={18} />{:else}<TriangleAlert size={18} />{/if}<div><b>{outcome.tool}:</b> {outcome.message}{#if outcome.status?.restart_needed} <i>A restart of this app or Windows may be needed.</i>{/if}</div></div>{/if}
    <table class="t" aria-label="Tools"><thead><tr><th></th><th>Tool</th><th>Version</th><th>Status</th><th>Required by</th><th>Actions</th></tr></thead><tbody>
      {#each report.tools as t (t.id)}
        <tr><td>{#if t.state === 'ok'}<CircleCheck size={16} class="ok" />{:else if ['missing', 'incompatible', 'detection_failed'].includes(t.state)}<CircleAlert size={16} class="bad" />{:else}<TriangleAlert size={16} class="warnc" />{/if}</td>
          <td><b>{t.label}</b>{#if t.range}<div class="muted small">needs {t.range}</div>{/if}</td>
          <td>{t.version ?? '—'}{#if t.location}<div class="muted small mono" title={t.location}>{t.location}</div>{/if}</td>
          <td><span class="chip {STATE[t.state]?.cls}">{STATE[t.state]?.text ?? t.state}</span><div class="muted small">{t.detail}</div></td>
          <td class="small">{#each t.required_by.slice(0, 2) as r}<div title={r.source}>{r.reason}</div>{/each}</td>
          <td class="acts">
            {#if canInstall(t)}<button class="btn small" disabled={running} onclick={() => review(t)}>{t.state === 'missing' ? 'Install…' : t.state === 'installed_unconfigured' ? 'Install toolchain…' : 'Update…'}</button>{/if}
            {#if t.state === 'installed_not_on_path'}<button class="btn small" disabled={running} onclick={() => reviewPath(t)}>Add to PATH…</button>{/if}
            {#if t.state !== 'not_required' && !['msvc', 'winsdk', 'webview2'].includes(t.id)}<button class="btn small" title="Choose the folder that contains it" onclick={() => locate(t)}><FolderSearch size={13} /> Locate…</button>{/if}
            <button class="btn small" disabled={running} onclick={() => verify(t)}>Verify</button>
          </td></tr>
      {/each}
    </tbody></table>
    <div class="muted small">Windows Package Manager (winget): <b>{report.winget.state === 'ok' ? 'available' : 'not found'}</b>{report.winget.state === 'ok' ? '' : ' — installs fall back to the official download pages.'}</div>
  {:else if busy}<div class="muted">Checking tools…</div>{/if}
</section>

{#if plan}
  <ConfirmDialog title="Review before installing {plan.label}" confirmLabel={plan.steps[0]?.type === 'open' ? 'Open official page' : 'Install'} danger={false} onconfirm={execute} oncancel={() => (plan = null)}>
    {#if !plan.available}<div class="banner warn">{plan.unavailable_reason}</div>
    {:else}
      <table class="pl" aria-label="Installation plan"><tbody>
        <tr><th>Tool</th><td>{plan.label}</td></tr><tr><th>Required</th><td>{plan.required}</td></tr><tr><th>Proposed</th><td>{plan.proposed}</td></tr>
        <tr><th>Official source</th><td>{plan.source?.name}<div class="muted small mono">{plan.source?.url}</div></td></tr><tr><th>Mechanism</th><td>{plan.mechanism}</td></tr>
        <tr><th>Command</th><td class="mono">{plan.command}</td></tr><tr><th>Destination</th><td>{plan.destination}</td></tr>
        <tr><th>Network</th><td>{plan.network ? 'Yes, downloads from the source above' : 'No'}</td></tr>
        <tr><th>Administrator</th><td>{plan.admin ? 'Yes: Windows will show its own permission prompt (UAC). This app does not bypass it.' : 'No'}</td></tr>
        <tr><th>What changes</th><td><ul>{#each plan.changes as c}<li>{c}</li>{/each}</ul></td></tr><tr><th>Restart</th><td>{plan.restart}</td></tr>
      </tbody></table>
      <p class="muted small">Nothing happens until you press the button. Afterwards the tool is verified by running it. Cancelling while an installer runs stops this app's process but does not undo changes the installer already made.</p>
    {/if}
  </ConfirmDialog>
{/if}
{#if pathPlan}
  <ConfirmDialog title="Add {pathPlan.tool.label} to your PATH?" confirmLabel="Add to PATH" danger={false} onconfirm={doPath} oncancel={() => (pathPlan = null)}>
    <p>Folder: <code class="mono">{pathPlan.dir}</code></p><p class="mono small">{pathPlan.program} {pathPlan.args.slice(0, 3).join(' ')} …</p><ul>{#each pathPlan.changes as c}<li>{c}</li>{/each}</ul>
  </ConfirmDialog>
{/if}

<style>
  .tc { display: flex; flex-direction: column; gap: 10px; } header { display: flex; gap: 8px; align-items: center; } h3 { margin: 0; } .small { font-size: 12.5px; } .mono { font-family: var(--font-mono); }
  .t { width: 100%; border-collapse: collapse; font-size: 13.5px; } .t th { text-align: left; color: var(--text-muted); font-weight: 500; padding: 4px 8px; } .t td { padding: 6px 8px; border-top: 1px solid var(--border); vertical-align: top; } .acts { display: flex; gap: 6px; flex-wrap: wrap; }
  .chip { display: inline-block; border-radius: 10px; padding: 0 9px; font-size: 12px; border: 1px solid var(--border-strong); } .chip.ok { color: #4ec98a; border-color: #4ec98a66; } .chip.bad { color: #ff8d92; border-color: #ff8d9288; } .chip.warn { color: #e6b450; border-color: #e6b45088; }
  .guide { border: 1px solid var(--border-strong); border-radius: 8px; padding: 10px 14px; background: #0a1522; display: flex; flex-direction: column; gap: 8px; align-items: flex-start; } .guide ol { margin: 0; padding-left: 20px; } .guide li.cur { font-weight: 700; }
  .pl { width: 100%; border-collapse: collapse; } .pl th { text-align: left; width: 120px; color: var(--text-muted); font-weight: 500; vertical-align: top; padding: 4px 8px 4px 0; } .pl td { padding: 4px 0; } .pl ul { margin: 0; padding-left: 18px; }
  :global(.warnc) { color: #e6b450; } .banner.ok { background: #0e3c24; border-color: #1c6b43; }
</style>
