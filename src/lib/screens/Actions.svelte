<script lang="ts">
  import { CirclePlay, Workflow as WfIcon, Play, RefreshCw, Plus, Filter, Download, Ellipsis, ChevronRight, ChevronDown, CircleCheck, CircleX, LoaderCircle, Ban, CircleDashed, GitBranch, User, Calendar, Timer, Package, TriangleAlert, ExternalLink, FileText, WifiOff, Search } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import { ago, fmtDateTime, duration, bytes } from '../format';
  import Menu from '../components/Menu.svelte';
  import Dialog from '../components/Dialog.svelte';
  import type { Workflow, WorkflowRun, Job, Artifact, DispatchInfo, Step } from '../types';

  import type { Component } from 'svelte';
  const topTabs: [string, string, Component<any>][] = [['actions', 'Actions', CirclePlay], ['workflows', 'Workflows', WfIcon], ['runs', 'Runs', Timer], ['artifacts', 'Artifacts', Package], ['settings', 'Settings', Filter]];
  const repo = $derived(app.activeId!);
  let top = $state<'actions' | 'workflows' | 'runs' | 'artifacts' | 'settings'>('actions');
  let wfs = $state<Workflow[]>([]); let runs = $state<WorkflowRun[]>([]); let err = $state<{ kind: string; message: string } | null>(null); let loading = $state(true);
  let runId = $state<number | null>(null); let detail = $state<{ run: WorkflowRun; jobs: Job[]; artifacts: Artifact[] } | null>(null);
  let dtab = $state<'jobs' | 'logs' | 'artifacts' | 'summary'>('jobs'); let jobId = $state<number | null>(null); let open = $state<Record<number, boolean>>({});
  let log = $state<string | null>(null); let logQ = $state(''); let branchF = $state(''); let statusF = $state(''); let wfF = $state<number | null>(null);
  let dispatch = $state<Workflow | null>(null); let dInfo = $state<DispatchInfo | null>(null); let dRef = $state(''); let dIn = $state<Record<string, string>>({}); let dErr = $state(''); let dBusy = $state(false);
  let rbranches = $state<string[]>([]);

  const flag = (e: unknown) => { const x = e as { kind?: string; message?: string }; err = { kind: x.kind ?? 'error', message: x.message ?? 'Failed' }; };
  async function load() {
    loading = true;
    try { [wfs, runs] = await Promise.all([api.actions.workflows(repo), api.actions.runs(repo, { per_page: 50, branch: branchF || undefined, workflow_id: wfF ?? undefined })]); err = null; if (runId === null || !runs.some((r) => r.id === runId)) runId = runs[0]?.id ?? null; }
    catch (e) { flag(e); } finally { loading = false; }
  }
  $effect(() => { app.rev; branchF; wfF; void load(); });
  $effect(() => { app.rev; api.repo.branches(repo).then((b) => (rbranches = [...new Set(b.map((x) => (x.remote ? x.name.split('/').slice(1).join('/') : x.name)))])).catch(() => {}); });
  // Artifact/detail retrieval state is explicit so an empty list is never confused with "not loaded" or "failed".
  let detailState = $state<'idle' | 'loading' | 'error' | 'ready'>('idle'); let detailErr = $state('');
  async function loadDetail() {
    if (runId === null) { detail = null; detailState = 'idle'; return; }
    const id = runId; if (detail?.run.id !== id) { detail = null; detailState = 'loading'; }
    try { const d = await api.actions.run(repo, id); if (id !== runId) return; detail = d; detailState = 'ready'; detailErr = ''; if (jobId === null || !d.jobs.some((j) => j.id === jobId)) jobId = d.jobs[0]?.id ?? null; }
    catch (e) { if (id !== runId) return; flag(e); detailErr = (e as { message?: string }).message ?? 'The run could not be loaded.'; if (!detail) detailState = 'error'; }
  }
  $effect(() => { runId; void loadDetail(); log = null; });
  $effect(() => { const d = dtab, j = jobId; if (d === 'logs' && j !== null) { log = null; api.actions.jobLog(repo, j).then((r) => (log = r.text)).catch((e) => (log = `Could not load logs: ${e.message}`)); } });
  // live monitoring of an active run
  $effect(() => { const live = detail && detail.run.status !== 'completed'; if (!live) return; const t = setInterval(() => { void loadDetail(); api.actions.runs(repo, { per_page: 50 }).then((r) => (runs = r)).catch(() => {}); }, 5000); return () => clearInterval(t); });

  const rs = (r: { status: string | null; conclusion: string | null }) => (r.status !== 'completed' ? (r.status === 'in_progress' ? 'running' : 'queued') : (r.conclusion ?? 'unknown'));
  const label = (s: string) => ({ success: 'Success', failure: 'Failed', cancelled: 'Cancelled', running: 'Running', queued: 'Queued', skipped: 'Skipped', timed_out: 'Timed out', neutral: 'Neutral', action_required: 'Action required' })[s] ?? s;
  const tone = (s: string) => (s === 'success' ? 'ok' : s === 'failure' || s === 'timed_out' ? 'danger' : s === 'running' ? 'info' : 'muted');
  const title = (r: WorkflowRun) => r.name ?? r.display_title ?? `Run ${r.run_number}`;
  const cur = $derived(detail?.run ?? null);
  const curJob = $derived(detail?.jobs.find((j) => j.id === jobId) ?? null);
  const failedJobs = $derived(detail?.jobs.filter((j) => j.conclusion === 'failure') ?? []);
  const filtered = $derived(runs.filter((r) => !statusF || rs(r) === statusF));
  const wfOf = (id: number) => wfs.find((w) => w.id === id);

  async function pickDir(title: string) { return runtime().host.pick({ title, directory: true }); }
  async function dlArtifact(a: Artifact) { const d = await pickDir('Choose where to save the artifact'); if (!d || !cur) return; await app.run(`Downloading ${a.name}`, () => api.actions.downloadArtifact(repo, cur.id, a.id, d), { success: (r) => `Saved to ${r.path}. It was not opened or run.`, refresh: false }); }
  async function dlAll() { const d = await pickDir('Choose where to save the artifacts'); if (!d || !detail) return; for (const a of detail.artifacts.filter((x) => !x.expired)) await app.run(`Downloading ${a.name}`, () => api.actions.downloadArtifact(repo, detail!.run.id, a.id, d), { success: (r) => `Saved ${r.path}`, refresh: false }); }
  async function dlLogs() { const d = await pickDir('Choose where to save the logs'); if (!d || !cur) return; await app.run('Downloading logs', () => api.actions.downloadLogs(repo, cur.id, d), { success: (r) => `Saved ${r.path}`, refresh: false }); }
  const rerun = (failed: boolean) => app.run('Re-running', () => api.actions.rerun(repo, cur!.id, failed), { success: failed ? 'Re-running failed jobs.' : 'Re-running the workflow.' }).then(loadDetail);
  const cancel = () => app.run('Cancelling run', () => api.actions.cancel(repo, cur!.id), { success: 'Cancel requested.' }).then(loadDetail);
  async function openDispatch(w: Workflow) {
    dispatch = w; dInfo = null; dErr = ''; dIn = {}; dRef = app.status?.branch ?? app.status?.default_branch ?? 'main';
    try { dInfo = await api.actions.dispatchInfo(repo, w.path, dRef); for (const i of dInfo.inputs) dIn[i.name] = i.default ?? (i.kind === 'boolean' ? 'false' : ''); } catch (e) { dErr = (e as { message: string }).message; }
  }
  async function refInfo() { if (!dispatch) return; dInfo = null; try { dInfo = await api.actions.dispatchInfo(repo, dispatch.path, dRef); dErr = ''; } catch (e) { dErr = (e as { message: string }).message; } }
  async function doDispatch() {
    dBusy = true;
    const r = await app.run(`Dispatching ${dispatch!.name}`, () => api.actions.dispatch(repo, dispatch!.id, dispatch!.path, dRef, dIn), { success: 'Workflow dispatched. It will appear in the run list shortly.', refresh: false });
    dBusy = false; if (r) { dispatch = null; setTimeout(load, 2500); }
  }
  const missing = $derived(dInfo ? dInfo.inputs.filter((i) => i.required && !dIn[i.name] && i.default === null).length : 0);
  const unpublished = $derived((app.status?.ahead ?? 0) > 0 || (app.status && !app.status.clean));
  const logLines = $derived((log ?? '').split('\n').filter((l) => !logQ || l.toLowerCase().includes(logQ.toLowerCase())));
  const allArtifacts = $derived(detail?.artifacts ?? []);
</script>

<div class="wrap">
  <div class="tabs top">
    {#each topTabs as [id, l, I]}
      <button class="tab" class:active={top === id} onclick={() => (top = id as never)}><I size={16} /> {l}</button>
    {/each}
  </div>

  {#if err}
    <div class="banner {err.kind === 'not_connected' || err.kind === 'no_github_remote' ? 'info' : 'danger'}" role="alert">{#if err.kind === 'offline'}<WifiOff size={20} />{:else}<TriangleAlert size={20} />{/if}<div class="grow selectable"><b>{err.kind === 'offline' ? 'Offline' : err.kind === 'not_connected' ? 'GitHub is not connected' : err.kind === 'no_github_remote' ? 'No GitHub remote' : 'Could not load Actions'}</b><div>{err.message}</div><div class="muted">Local Git features are unaffected. Actions run on GitHub against remote refs, not your uncommitted local changes.</div></div>
      <button class="btn small" onclick={() => (err?.kind === 'not_connected' ? app.go('settings') : load())}>{err?.kind === 'not_connected' ? 'Open Settings' : 'Retry'}</button></div>
  {:else if top === 'settings'}
    <div class="panel pad col"><h3>Actions settings</h3><div class="muted selectable">Cindrix Source Control does not run workflows: GitHub does. This view only lists, dispatches and monitors them. Workflow permissions, secrets and runners are managed on GitHub.</div>
      <div class="kv"><span class="muted">Token scopes</span><span>{app.gh?.account?.scopes.join(', ') || (app.gh?.identity?.fine_grained ? 'Fine-grained token (checked per action)' : '—')}</span><span class="muted">Needs</span><span><span class="kbd">workflow</span> scope (classic) or <span class="kbd">Actions: read/write</span> (fine-grained) to dispatch and rerun.</span></div>
      {#if app.active?.remote_full_name}<div><button class="btn" onclick={() => runtime().host.openUrl(`https://github.com/${app.active!.remote_full_name}/settings/actions`)}>Open Actions settings on GitHub <ExternalLink size={14} /></button></div>{/if}</div>
  {:else if top === 'workflows'}
    <div class="panel tbl"><div class="th row"><span style="width:240px">Workflow</span><span class="grow">File</span><span style="width:110px">State</span><span style="width:120px"></span></div>
      {#each wfs as w}<div class="tr row"><b style="width:240px" class="ellipsis">{w.name}</b><span class="grow mono muted ellipsis">{w.path}</span><span style="width:110px" class="badge {w.state === 'active' ? 'ok' : ''}">{w.state}</span><button class="btn small" style="width:120px" disabled={w.state !== 'active'} onclick={() => openDispatch(w)}><Play size={14} /> Run…</button></div>{:else}<div class="empty">{loading ? 'Loading…' : 'No workflows found in this repository on GitHub.'}</div>{/each}</div>
  {:else if top === 'runs'}
    <div class="row"><select class="field" style="width:auto" bind:value={branchF} aria-label="Branch filter"><option value="">All branches</option>{#each rbranches as b}<option value={b}>{b}</option>{/each}</select>
      <select class="field" style="width:auto" bind:value={statusF} aria-label="Status filter"><option value="">All statuses</option>{#each ['success', 'failure', 'running', 'queued', 'cancelled'] as s}<option value={s}>{label(s)}</option>{/each}</select><button class="btn icon" aria-label="Refresh" onclick={load}><RefreshCw size={16} /></button></div>
    <div class="panel tbl"><div class="th row"><span style="width:260px">Run</span><span style="width:120px">Branch</span><span style="width:90px">Commit</span><span style="width:100px">Status</span><span class="grow">Started</span></div>
      {#each filtered as r}<button class="tr row btnrow" onclick={() => { runId = r.id; top = 'actions'; }}><span style="width:260px" class="ellipsis"><b>{title(r)}</b> <span class="muted">#{r.run_number}</span></span><span style="width:120px" class="ellipsis">{r.head_branch}</span><span style="width:90px" class="kbd">{r.head_sha.slice(0, 7)}</span><span style="width:100px" class={tone(rs(r))}>{label(rs(r))}</span><span class="grow muted">{fmtDateTime(r.created_at)}</span></button>{:else}<div class="empty">No runs.</div>{/each}</div>
  {:else if top === 'artifacts'}
    <div class="panel tbl"><div class="th row"><b>Artifacts of run #{cur?.run_number ?? '—'}</b><span class="grow"></span>{#if allArtifacts.some((a) => !a.expired)}<button class="btn small" onclick={dlAll}><Download size={14} /> Download all</button>{/if}</div>
      {@render artifactRows()}</div>
  {:else}
    <div class="cols">
      <div class="col left">
        <section class="panel"><div class="ph row"><WfIcon size={18} /><b class="grow">Workflows ({wfs.length})</b><button class="btn small icon" aria-label="Refresh" onclick={load}><RefreshCw size={14} class={loading ? 'spin' : ''} /></button></div>
          {#each wfs as w}<div class="wf row" class:on={wfF === w.id}><button class="wfb grow" onclick={() => (wfF = wfF === w.id ? null : w.id)} title="Filter runs"><b class="ellipsis">{w.name}</b><span class="muted mono ellipsis">{w.path.split('/').pop()}</span></button><button class="btn small icon" aria-label="Run {w.name}" title="Dispatch (workflow_dispatch)" disabled={w.state !== 'active'} onclick={() => openDispatch(w)}><Play size={14} /></button></div>{:else}<div class="empty">{loading ? 'Loading…' : 'No workflows on GitHub yet.'}</div>{/each}</section>
        <section class="panel grow" style="display:flex;flex-direction:column;min-height:0"><div class="ph row"><Timer size={18} /><b class="grow">Run History (Recent {Math.min(runs.length, 10)})</b></div>
          <div style="overflow:auto">{#each runs.slice(0, 10) as r}
            <button class="run" class:on={runId === r.id} onclick={() => (runId = r.id)}>
              {#if rs(r) === 'success'}<CircleCheck size={22} class="ok" />{:else if rs(r) === 'failure' || rs(r) === 'timed_out'}<CircleX size={22} class="danger" />{:else if rs(r) === 'running'}<LoaderCircle size={22} class="spin info" />{:else if rs(r) === 'cancelled'}<Ban size={22} class="muted" />{:else}<CircleDashed size={22} class="muted" />{/if}
              <span class="grow"><b class="ellipsis" style="display:block">{title(r)}</b><span class="muted">#{r.run_number} · {ago(r.created_at)}</span></span><span class="badge {tone(rs(r))}">{label(rs(r))}</span></button>{:else}<div class="empty">No runs yet.</div>{/each}</div></section>
      </div>
      <section class="panel right">
        {#if cur && detail}
          <div class="rh row">{#if rs(cur) === 'success'}<CircleCheck size={40} class="ok" />{:else if rs(cur) === 'failure'}<CircleX size={40} class="danger" />{:else if rs(cur) === 'running'}<LoaderCircle size={40} class="spin info" />{:else}<CircleDashed size={40} class="muted" />{/if}
            <div class="grow"><h3 style="font-size:21px">{title(cur)}</h3><div class="muted">#{cur.run_number} • <span class={tone(rs(cur))}>{label(rs(cur))}</span> • Triggered by {cur.event}</div></div>
            {#if cur.status !== 'completed'}<button class="btn" onclick={cancel}>Cancel run</button>{/if}
            <div class="btn-split"><button class="btn" disabled={cur.status !== 'completed'} onclick={() => rerun(false)}><RefreshCw size={15} /> Rerun</button><Menu items={[{ label: 'Rerun all jobs', onclick: () => rerun(false) }, { label: 'Rerun failed jobs only', disabled: !failedJobs.length, onclick: () => rerun(true) }]}>{#snippet trigger()}<span class="btn" style="width:34px;padding:0;border-top-left-radius:0;border-bottom-left-radius:0"><ChevronDown size={16} /></span>{/snippet}</Menu></div>
            <button class="btn" disabled={!allArtifacts.some((a) => !a.expired)} onclick={dlAll}><Download size={15} /> Download All Artifacts</button>
            <Menu items={[{ label: 'Download run logs (ZIP)', onclick: dlLogs }, { label: 'Open on GitHub', onclick: () => runtime().host.openUrl(cur.html_url) }]}>{#snippet trigger()}<span class="btn icon"><Ellipsis size={16} /></span>{/snippet}</Menu></div>
          <div class="info row"><div><span class="muted"><GitBranch size={13} /> Branch</span><div>{cur.head_branch}</div></div><div><span class="muted">Commit</span><div class="kbd">{cur.head_sha.slice(0, 7)}</div></div><div><span class="muted"><User size={13} /> Triggered by</span><div>{cur.actor?.login ?? '—'}</div></div><div><span class="muted"><Calendar size={13} /> Started</span><div>{fmtDateTime(cur.run_started_at ?? cur.created_at)}</div></div><div><span class="muted"><Timer size={13} /> Duration</span><div>{duration(cur.run_started_at ?? cur.created_at, cur.status === 'completed' ? cur.updated_at : null)}</div></div><div><span class="muted">Status</span><div class={tone(rs(cur))}>{label(rs(cur))}</div></div></div>
          <div class="tabs" style="padding:0 10px"><button class="tab" class:active={dtab === 'jobs'} onclick={() => (dtab = 'jobs')}>Jobs ({detail.jobs.length})</button><button class="tab" class:active={dtab === 'logs'} onclick={() => (dtab = 'logs')}>Logs</button><button class="tab" class:active={dtab === 'artifacts'} onclick={() => (dtab = 'artifacts')}>Artifacts ({allArtifacts.length})</button><button class="tab" class:active={dtab === 'summary'} onclick={() => (dtab = 'summary')}>Summary</button></div>
          <div class="pane">
            {#if dtab === 'jobs'}
              <div class="jobs"><div class="jl">{#each detail.jobs as j}<button class="jb" class:on={jobId === j.id} onclick={() => (jobId = j.id)}>{#if rs(j) === 'success'}<CircleCheck size={18} class="ok" />{:else if rs(j) === 'failure'}<CircleX size={18} class="danger" />{:else if rs(j) === 'running'}<LoaderCircle size={18} class="spin info" />{:else}<CircleDashed size={18} class="muted" />{/if}<span class="grow ellipsis">{j.name}</span><span class="muted">{duration(j.started_at, j.completed_at)}</span></button>{/each}</div>
                <div class="steps">{#if curJob}<div class="row sh"><b>{curJob.name}</b><span class="muted grow">{label(rs(curJob))}</span><span class="muted">Runner: {curJob.runner_name ?? '—'}</span></div>{#each curJob.steps as s}<div class="st row">{#if s.conclusion === 'success'}<CircleCheck size={16} class="ok" />{:else if s.conclusion === 'failure'}<CircleX size={16} class="danger" />{:else if s.conclusion === 'skipped'}<Ban size={16} class="faint" />{:else}<CircleDashed size={16} class="muted" />{/if}<span class="grow">{s.name}</span><span class="muted">{duration(s.started_at, s.completed_at)}</span></div>{/each}{/if}</div></div>
            {:else if dtab === 'logs'}
              <div class="row"><select class="field" style="width:auto" bind:value={jobId} aria-label="Job">{#each detail.jobs as j}<option value={j.id}>{j.name}</option>{/each}</select><div class="search grow"><Search size={14} /><input class="sin" type="search" placeholder="Filter log lines…" bind:value={logQ} aria-label="Filter log" /></div><button class="btn small" onclick={dlLogs}><Download size={14} /> Download ZIP</button></div>
              <pre class="log selectable mono">{#if log === null}Loading log…{:else}{logLines.join('\n')}{/if}</pre><div class="faint" style="font-size:12px">Logs are remote content shown as plain text. Secrets are masked by GitHub; nothing here is executed.</div>
            {:else if dtab === 'artifacts'}
              {@render artifactRows()}
            {:else}
              <div class="kv"><span class="muted">Workflow</span><span>{wfOf(cur.workflow_id)?.path ?? title(cur)}</span><span class="muted">Event</span><span>{cur.event}</span><span class="muted">Attempt</span><span>{cur.run_attempt ?? 1}</span><span class="muted">Link</span><button class="lnk" onclick={() => runtime().host.openUrl(cur.html_url)}>Open run on GitHub</button></div>
              <div class="panel2" style="padding:12px"><b>Error Summary</b>{#if failedJobs.length}{#each failedJobs as j}<div class="danger" style="margin-top:6px">✕ {j.name}: {j.steps.filter((s) => s.conclusion === 'failure').map((s) => s.name).join(', ') || 'failed'}</div>{/each}{:else if cur.status === 'completed'}<div class="ok" style="margin-top:6px"><CircleCheck size={14} /> No failed jobs. All jobs completed {cur.conclusion === 'success' ? 'successfully' : `(${cur.conclusion})`}.</div>{:else}<div class="muted" style="margin-top:6px">Run in progress…</div>{/if}</div>
              <div class="faint" style="font-size:12.5px">Test result counts are not part of the GitHub REST run data, so none are shown here.</div>
            {/if}
          </div>
        {:else}<div class="empty" style="flex:1">{loading ? 'Loading Actions…' : 'Select a run to see jobs, logs and artifacts.'}</div>{/if}
      </section>
    </div>
  {/if}
</div>

{#if dispatch}
  <Dialog title="Run workflow: {dispatch.name}" onclose={() => (dispatch = null)} width={560}>
    <div class="banner info selectable">This starts the workflow on GitHub against the <b>remote</b> ref you choose. Uncommitted or unpushed local changes are not included.</div>
    {#if unpublished}<div class="banner warn">Your local {app.status?.branch} has {app.status?.ahead ? `${app.status.ahead} unpushed commit${app.status.ahead > 1 ? 's' : ''}` : 'uncommitted changes'} that GitHub will not see.</div>{/if}
    <div><label class="label" for="dr">Branch or tag (ref)</label><input id="dr" class="field" list="refs" bind:value={dRef} onchange={refInfo} /><datalist id="refs">{#each rbranches as b}<option value={b}></option>{/each}</datalist></div>
    {#if dErr}<div class="banner danger" role="alert">{dErr}</div>{:else if !dInfo}<div class="muted">Reading the workflow definition…</div>
    {:else if !dInfo.supports_dispatch}<div class="banner warn"><b>This workflow cannot be dispatched manually.</b> It does not declare <span class="kbd">workflow_dispatch</span> on this ref.</div>
    {:else}
      {#each dInfo.inputs as i}
        <div><label class="label" for="in-{i.name}">{i.name}{i.required ? ' *' : ''}{#if i.description} — {i.description}{/if}</label>
          {#if i.kind === 'choice'}<select id="in-{i.name}" class="field" bind:value={dIn[i.name]}>{#each i.options as o}<option>{o}</option>{/each}</select>
          {:else if i.kind === 'boolean'}<label class="row"><input id="in-{i.name}" type="checkbox" checked={dIn[i.name] === 'true'} onchange={(e) => (dIn[i.name] = e.currentTarget.checked ? 'true' : 'false')} /> Enabled</label>
          {:else}<input id="in-{i.name}" class="field" bind:value={dIn[i.name]} />{/if}</div>
      {:else}<div class="muted">This workflow declares no inputs.</div>{/each}
    {/if}
    {#snippet footer()}<button class="btn" onclick={() => (dispatch = null)}>Cancel</button><button class="btn primary" disabled={!dInfo?.supports_dispatch || missing > 0 || dBusy} onclick={doDispatch}><Play size={15} /> Run workflow</button>{/snippet}
  </Dialog>
{/if}

{#snippet artifactRows()}
  {#if runId === null}<div class="empty">No run is selected. Choose a run on the Actions tab to see its artifacts.</div>
  {:else if detailState === 'loading'}<div class="empty">Loading artifacts for run #{cur?.run_number ?? runId}…</div>
  {:else if detailState === 'error'}<div class="empty"><b>Artifacts could not be retrieved.</b><span>{detailErr}</span><button class="btn small" onclick={() => void loadDetail()}>Try again</button></div>
  {:else if allArtifacts.length === 0}<div class="empty">{cur?.status === 'completed' ? `Run #${cur?.run_number} finished without producing any artifacts.` : `Run #${cur?.run_number} is still in progress; artifacts appear once its jobs upload them.`}</div>
  {:else}
    {#if detailErr}<div class="banner warn" style="margin:8px"><span>The list may be out of date: {detailErr}</span><button class="btn small" onclick={() => void loadDetail()}>Retry</button></div>{/if}
    {#each allArtifacts as a}<div class="tr row"><Package size={18} class="muted" /><b class="grow">{a.name}</b><span class="muted">{bytes(a.size_in_bytes)}</span><span class="faint">{a.expired ? 'Expired and no longer downloadable' : `Expires ${fmtDateTime(a.expires_at)}`}</span><button class="btn small primary" disabled={a.expired} onclick={() => dlArtifact(a)}>Download</button></div>{/each}
  {/if}
{/snippet}

<style>
  .wrap { padding: 0 20px 14px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; } .top { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 8px; padding: 4px 6px 0; } .pad { padding: 16px; }
  .cols { display: grid; grid-template-columns: minmax(330px, 36%) 1fr; gap: 12px; flex: 1; min-height: 0; } .left { min-height: 0; } .right { display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .ph { padding: 10px 12px; border-bottom: 1px solid var(--border); } .wf { padding: 2px 8px 2px 0; border-bottom: 1px solid var(--border); } .wf.on { background: var(--bg-selected); } .wfb { display: flex; flex-direction: column; background: none; border: none; text-align: left; padding: 8px 12px; min-width: 0; }
  .run { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: none; border-bottom: 1px solid var(--border); padding: 10px 12px; text-align: left; } .run:hover { background: var(--bg-hover); } .run.on { background: var(--bg-selected); }
  .rh { padding: 14px 16px; flex-wrap: wrap; } .info { padding: 10px 16px; border-top: 1px solid var(--border); border-bottom: 1px solid var(--border); justify-content: space-between; flex-wrap: wrap; gap: 16px; } .info .muted { font-size: 12.5px; }
  .pane { padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; overflow: auto; flex: 1; min-height: 0; } .jobs { display: grid; grid-template-columns: 260px 1fr; gap: 12px; }
  .jb { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: 1px solid transparent; border-bottom-color: var(--border); padding: 10px; text-align: left; } .jb.on { background: var(--bg-selected); border-color: var(--border-selected); } .sh { padding: 6px 4px 10px; } .st { padding: 6px 4px; border-top: 1px solid var(--border); }
  .log { background: #060e18; border: 1px solid var(--border); border-radius: 8px; padding: 10px; margin: 0; min-height: 200px; max-height: 50vh; overflow: auto; font-size: 12.5px; white-space: pre-wrap; word-break: break-word; }
  .tbl { overflow: hidden; } .th { padding: 8px 14px; color: var(--text-muted); border-bottom: 1px solid var(--border); } .tr { padding: 9px 14px; border-bottom: 1px solid var(--border); } .btnrow { width: 100%; background: none; border-left: none; border-right: none; border-top: none; text-align: left; } .btnrow:hover { background: var(--bg-hover); }
  .panel2 { border: 1px solid var(--border); border-radius: 8px; background: #0a1522; } .kv { display: grid; grid-template-columns: 130px 1fr; gap: 8px 12px; } .lnk { background: none; border: none; color: var(--primary-hover); padding: 0; text-align: left; text-decoration: underline; }
  .search { display: flex; align-items: center; gap: 8px; background: var(--bg-input); border: 1px solid var(--border-strong); border-radius: 8px; padding: 0 10px; height: 34px; } .sin { background: none; border: none; flex: 1; outline: none; color: var(--text-strong); } :global(.info) { color: #4db3ff; }
</style>
