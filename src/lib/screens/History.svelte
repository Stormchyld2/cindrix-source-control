<script lang="ts">
  import { Clock, Search, Calendar, Filter, ChevronLeft, ChevronRight, Copy, User, GitBranch, Code, Undo2, Ellipsis, FileText, Files, RotateCcw } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { fmtDateTime } from '../format';
  import DiffView from '../components/DiffView.svelte';
  import Menu from '../components/Menu.svelte';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import type { CommitSummary, CommitDetail, FileDiff, Branch } from '../types';

  const repo = $derived(app.activeId!);
  let commits = $state<CommitSummary[]>([]); let total = $state(0); let rev = $state(''); let branches = $state<Branch[]>([]);
  let search = $state(''); let since = $state(''); let author = $state(''); let loading = $state(false); let more = $state(false);
  let sel = $state<string | null>(null); let detail = $state<CommitDetail | null>(null); let file = $state<string | null>(null);
  let tab = $state<'diff' | 'file' | 'history'>('diff'); let diff = $state<FileDiff | null>(null); let content = $state<{ binary: boolean; text: string | null } | null>(null); let fhist = $state<CommitSummary[]>([]);
  let branchDlg = $state(false); let bname = $state(''); let reverting = $state(false); let restoring = $state(false); let rprev = $state<FileDiff | null>(null); let rdirty = $state(false); let rconfirm = $state(false);
  let tagDlg = $state(false); let tname = $state(''); let tmsg = $state('');
  const PAGE = 100;

  async function load(reset = true) {
    loading = true;
    try {
      const r = await api.repo.log(repo, { rev: rev || undefined, skip: reset ? 0 : commits.length, limit: PAGE, search: search || undefined, since: since || undefined, author: author || undefined });
      commits = reset ? r.commits : [...commits, ...r.commits]; total = r.total; more = r.commits.length === PAGE;
      if (reset && !commits.some((c) => c.sha === sel)) sel = commits[0]?.sha ?? null;
    } catch (e) { app.fail(e); } finally { loading = false; }
  }
  let t: ReturnType<typeof setTimeout>;
  $effect(() => { search; since; author; rev; app.rev; clearTimeout(t); t = setTimeout(() => void load(true), 200); });
  $effect(() => { app.rev; api.repo.branches(repo).then((b) => (branches = b)).catch(() => {}); });
  $effect(() => { const s = sel; app.rev; detail = null; file = null; if (s) api.repo.commitDetail(repo, s).then((d) => { detail = d; file = d.files[0]?.path ?? null; }).catch(app.fail); });
  $effect(() => {
    const f = file, s = sel, tb = tab; diff = null; content = null;
    if (!f || !s) return;
    if (tb === 'diff') api.repo.commitFileDiff(repo, s, f).then((d) => (diff = d)).catch(() => (diff = null));
    else if (tb === 'file') api.repo.fileContent(repo, f, s).then((c) => (content = c)).catch(() => (content = { binary: false, text: '(file does not exist in this commit)' }));
    else api.repo.fileHistory(repo, f).then((h) => (fhist = h.commits)).catch(() => (fhist = []));
  });
  const idx = $derived(commits.findIndex((c) => c.sha === sel));
  const authors = $derived([...new Set(commits.map((c) => c.author))]);
  const sum = $derived(detail ? detail.files.reduce((a, f) => ({ a: a.a + (f.additions ?? 0), d: a.d + (f.deletions ?? 0) }), { a: 0, d: 0 }) : { a: 0, d: 0 });
  const copy = (s: string) => navigator.clipboard?.writeText(s).then(() => app.toast('success', 'Copied')).catch(() => app.toast('info', s));
  const branchOf = (c: CommitSummary) => c.refs.find((r) => r.startsWith('HEAD -> '))?.replace('HEAD -> ', '') ?? c.refs.find((r) => !r.startsWith('tag:') && !r.includes('/'))?.replace('HEAD -> ', '') ?? '';

  async function createBranch() { const r = await app.run('Creating branch', () => api.repo.createBranch(repo, bname, sel!, false), { success: `Branch ${bname} created at ${sel!.slice(0, 7)}.` }); if (r) branchDlg = false; }
  async function revert() { reverting = false; await app.run('Reverting', () => api.repo.revert(repo, sel!), { success: 'Created a local revert commit. Nothing was pushed.' }); }
  async function createTag() { const r = await app.run('Creating tag', () => api.repo.createTag(repo, tname, tmsg, sel!), { success: `Local tag ${tname} created. Publish it from Releases.` }); if (r) tagDlg = false; }
  async function openRestore() {
    if (!file || !sel) return; rprev = null; rconfirm = false;
    rdirty = !!app.status?.changes.find((c) => c.path === file && c.unstaged !== 'none');
    restoring = true;
    rprev = await api.repo.restorePreview(repo, sel, file).catch((e) => { app.fail(e); return null; });
  }
  async function doRestore() { const f = file!; restoring = false; await app.run('Restoring file', () => api.repo.restore(repo, sel!, f, true), { success: `${f} restored to ${sel!.slice(0, 7)} in your working tree. Other files were not touched; review and commit when ready.` }); }
</script>

<div class="page">
  <div class="top">
    <Clock size={36} class="hi" /><div class="grow"><h2 style="font-size:22px">History</h2><div class="muted">Repository commit history and changes</div></div>
    <label class="sel"><Calendar size={16} /><select class="plain" bind:value={since} aria-label="Time range"><option value="">All Time</option><option value="7 days ago">Last 7 days</option><option value="30 days ago">Last 30 days</option><option value="90 days ago">Last 90 days</option><option value="1 year ago">Last year</option></select></label>
    <label class="sel"><Filter size={16} /><select class="plain" bind:value={author} aria-label="Author filter"><option value="">All Commits</option>{#each authors as a}<option value={a}>By {a}</option>{/each}</select></label>
    <div class="search"><Search size={16} /><input type="search" class="sin" placeholder="Search commit messages…" bind:value={search} aria-label="Search commits" /></div>
  </div>
  <div class="cols">
    <section class="panel left">
      <div class="lh"><select class="field" style="width:auto" bind:value={rev} aria-label="Branch"><option value="">{app.status?.branch ?? 'HEAD'} (current)</option>{#each branches.filter((b) => !b.current) as b}<option value={b.name}>{b.name}</option>{/each}</select><span class="muted">{total} commit{total === 1 ? '' : 's'}</span></div>
      <div class="clist" role="listbox" aria-label="Commits">
        {#each commits as c, i (c.sha)}
          <button class="c" class:on={c.sha === sel} role="option" aria-selected={c.sha === sel} onclick={() => (sel = c.sha)}>
            <span class="rail"><span class="node" class:filled={c.sha === sel}></span></span>
            <span class="kbd">{c.short}</span>
            <span class="grow"><b class="ellipsis" style="display:block">{c.subject}</b><span class="muted meta"><User size={13} /> {c.author} <Calendar size={13} /> {fmtDateTime(c.date_iso)}{#each c.refs.filter((r) => r !== 'HEAD') as r}<span class="badge info">{r.replace('HEAD -> ', '')}</span>{/each}</span></span>
          </button>
        {:else}<div class="empty">{loading ? 'Loading…' : search || since || author ? 'No commits match.' : 'No commits yet. Stage files and commit to start history.'}</div>{/each}
        {#if more}<div style="padding:10px;text-align:center"><button class="btn small" onclick={() => load(false)} disabled={loading}>Load more</button></div>{/if}
      </div>
    </section>
    <section class="panel right">
      {#if detail}
        <div class="dh row"><span class="kbd big">{detail.summary.short}</span><button class="btn small icon" aria-label="Copy full SHA" onclick={() => copy(detail!.summary.sha)}><Copy size={14} /></button><span class="grow"></span><span class="muted">Commit {idx + 1} of {total}</span>
          <button class="btn small icon" aria-label="Newer commit" disabled={idx <= 0} onclick={() => (sel = commits[idx - 1].sha)}><ChevronLeft size={16} /></button><button class="btn small icon" aria-label="Older commit" disabled={idx < 0 || idx >= commits.length - 1} onclick={() => (sel = commits[idx + 1].sha)}><ChevronRight size={16} /></button></div>
        <div class="info selectable"><h3>{detail.summary.subject}</h3><div class="muted row"><User size={14} /> {detail.summary.author} <Calendar size={14} /> {fmtDateTime(detail.summary.date_iso)} <GitBranch size={14} /> {branchOf(detail.summary) || (rev || app.status?.branch || '')}</div>
          {#if detail.body}<div class="body mono">{detail.body}</div>{/if}</div>
        <div class="acts row"><button class="btn small primary" onclick={() => (tab = 'diff')}><Code size={15} /> View Diff</button><button class="btn small" onclick={() => { bname = ''; branchDlg = true; }}><GitBranch size={15} /> Create Branch from Commit</button><button class="btn small" onclick={() => (reverting = true)}><Undo2 size={15} /> Revert Commit</button>
          <Menu items={[{ label: 'Copy full SHA', onclick: () => copy(detail!.summary.sha) }, { label: 'Create local tag here…', onclick: () => { tname = ''; tmsg = ''; tagDlg = true; } }]}>{#snippet trigger()}<span class="btn small icon"><Ellipsis size={16} /></span>{/snippet}</Menu></div>
        <div class="files panel2"><div class="fh row"><b>Changed Files ({detail.files.length})</b><span class="grow"></span><span class="badge ok">+{sum.a}</span><span class="badge danger">−{sum.d}</span></div>
          <div class="fl">{#each detail.files as f}<button class="fr" class:on={file === f.path} onclick={() => (file = f.path)}><FileText size={16} class="muted" /><span class="grow ellipsis mono">{f.path}</span><span class="file-badge {f.status[0] === 'A' ? 'A' : f.status[0] === 'D' ? 'D' : 'M'}" style="width:22px;height:20px;font-size:11px">{f.status[0]}</span><span class="ok">{f.additions === null ? 'bin' : `+${f.additions}`}</span><span class="danger">{f.deletions === null ? '' : `−${f.deletions}`}</span></button>{/each}{#if detail.files.length === 0}<div class="muted" style="padding:10px">No file changes (merge or empty commit).</div>{/if}</div></div>
        <div class="tabs" style="padding:0 8px"><button class="tab" class:active={tab === 'diff'} onclick={() => (tab = 'diff')}>Diff</button><button class="tab" class:active={tab === 'file'} onclick={() => (tab = 'file')}>File</button><button class="tab" class:active={tab === 'history'} onclick={() => (tab = 'history')}>History</button><span class="grow"></span>{#if file}<button class="btn small" style="align-self:center" onclick={openRestore}><RotateCcw size={14} /> Restore this version…</button>{/if}</div>
        <div class="view">
          {#if tab === 'diff'}{#if diff}<DiffView {diff} mode={app.prefs?.diff_view ?? 'side-by-side'} />{:else}<div class="empty">Select a file.</div>{/if}
          {:else if tab === 'file'}{#if content?.binary}<div class="empty"><b>Binary file</b></div>{:else if content}<pre class="selectable mono ft">{content.text}</pre>{/if}
          {:else}{#each fhist as c}<button class="hrow" onclick={() => (sel = c.sha)}><span class="kbd">{c.short}</span><span class="grow ellipsis">{c.subject}</span><span class="faint">{fmtDateTime(c.date_iso)}</span></button>{/each}{/if}
        </div>
      {:else}<div class="empty" style="flex:1">{commits.length === 0 ? 'No history to show.' : 'Select a commit.'}</div>{/if}
    </section>
  </div>
</div>

{#if branchDlg}<Dialog title="Create branch from commit" onclose={() => (branchDlg = false)} width={460}><div><label class="label" for="bn">New branch name</label><input id="bn" class="field" bind:value={bname} placeholder="feature/my-branch" /></div><div class="muted">Starts at {sel?.slice(0, 7)}. You stay on your current branch.</div>
  {#snippet footer()}<button class="btn" onclick={() => (branchDlg = false)}>Cancel</button><button class="btn primary" disabled={!bname.trim()} onclick={createBranch}>Create branch</button>{/snippet}</Dialog>{/if}
{#if tagDlg}<Dialog title="Create local tag" onclose={() => (tagDlg = false)} width={460}><div><label class="label" for="tn">Tag name</label><input id="tn" class="field" bind:value={tname} placeholder="v1.0.0" /></div><div><label class="label" for="tm">Annotation</label><input id="tm" class="field" bind:value={tmsg} /></div><div class="muted">Local only until you publish it from Releases.</div>
  {#snippet footer()}<button class="btn" onclick={() => (tagDlg = false)}>Cancel</button><button class="btn primary" disabled={!tname.trim() || !tmsg.trim()} onclick={createTag}>Create tag</button>{/snippet}</Dialog>{/if}
{#if reverting}<ConfirmDialog title="Revert this commit?" confirmLabel="Revert" danger={false} onconfirm={revert} oncancel={() => (reverting = false)}>Creates a <b>new local commit</b> that undoes <span class="kbd">{sel?.slice(0, 7)}</span>. History is not rewritten and nothing is pushed. Requires a clean working tree; conflicts can be resolved or aborted.</ConfirmDialog>{/if}
{#if restoring}
  <Dialog title="Restore file version" onclose={() => (restoring = false)} width={760}>
    <div class="selectable">Replace the working copy of <b class="mono">{file}</b> with its content at <span class="kbd">{sel?.slice(0, 7)}</span>. Only this file changes; everything else is preserved. Red lines are removed from your working copy, green lines come back.</div>
    {#if rdirty}<div class="banner warn"><b>This file has uncommitted edits.</b> Restoring overwrites them.<label class="row" style="margin-top:6px"><input type="checkbox" bind:checked={rconfirm} /> I understand my current edits to this file will be replaced.</label></div>{/if}
    <div class="panel" style="max-height:300px;overflow:auto">{#if rprev}{#if rprev.hunks.length === 0 && !rprev.binary}<div class="empty">The working copy already matches this version.</div>{:else}<DiffView diff={rprev} mode="unified" />{/if}{:else}<div class="empty">Loading preview…</div>{/if}</div>
    {#snippet footer()}<button class="btn" onclick={() => (restoring = false)}>Cancel</button><button class="btn primary" disabled={!rprev || (rdirty && !rconfirm) || (rprev.hunks.length === 0 && !rprev.binary)} onclick={doRestore}>Restore file</button>{/snippet}
  </Dialog>
{/if}

<style>
  .page { padding: 0 20px 14px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; } .top { display: flex; align-items: center; gap: 12px; } .top :global(.hi) { color: #8ec8f5; }
  .sel, .search { display: flex; align-items: center; gap: 8px; background: var(--bg-input); border: 1px solid var(--border-strong); border-radius: 8px; padding: 0 10px; height: 40px; color: var(--text-muted); }
  .plain { background: none; border: none; color: var(--text-strong); outline: none; } .plain option { background: #0c1927; } .search { width: 340px; } .sin { background: none; border: none; flex: 1; outline: none; color: var(--text-strong); }
  .cols { display: grid; grid-template-columns: minmax(380px, 46%) 1fr; gap: 12px; flex: 1; min-height: 0; } .left, .right { display: flex; flex-direction: column; min-height: 0; min-width: 0; overflow: hidden; }
  .lh { display: flex; gap: 12px; align-items: center; padding: 10px 12px; } .clist { overflow: auto; flex: 1; }
  .c { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: 1px solid transparent; border-radius: 8px; padding: 10px 12px; text-align: left; margin: 0; } .c:hover { background: var(--bg-hover); } .c.on { background: var(--bg-selected); border-color: var(--border-selected); }
  .rail { width: 14px; align-self: stretch; display: grid; place-items: center; border-left: 2px solid #2a4566; margin-left: 6px; } .node { width: 12px; height: 12px; border-radius: 50%; border: 2px solid #8fb4d8; background: var(--bg-panel); margin-left: -2px; } .node.filled { background: var(--primary); border-color: #fff; }
  .meta { display: flex; gap: 6px; align-items: center; font-size: 12.5px; flex-wrap: wrap; }
  .dh { padding: 12px 14px 4px; } .big { font-size: 20px; padding: 3px 10px; } .info { padding: 4px 14px 10px; } .info h3 { font-size: 19px; margin-bottom: 6px; }
  .body { border: 1px solid var(--border-strong); border-radius: 8px; padding: 10px; margin-top: 8px; font-size: 13px; white-space: pre-wrap; } .acts { padding: 0 14px 10px; flex-wrap: wrap; }
  .files { margin: 0 14px; border: 1px solid var(--border); border-radius: 8px; } .fh { padding: 8px 12px; } .fl { max-height: 150px; overflow: auto; } .fr { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: none; padding: 5px 12px; text-align: left; } .fr:hover { background: var(--bg-hover); } .fr.on { background: var(--bg-selected); }
  .view { overflow: auto; flex: 1; min-height: 140px; } .ft { margin: 0; padding: 10px 14px; font-size: 13px; white-space: pre-wrap; } .hrow { display: flex; gap: 12px; width: 100%; background: none; border: none; border-bottom: 1px solid var(--border); padding: 8px 14px; text-align: left; align-items: center; }
</style>
