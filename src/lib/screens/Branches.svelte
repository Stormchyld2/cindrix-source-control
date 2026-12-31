<script lang="ts">
  import { GitBranch, Search, Filter, Plus, Ellipsis, Check, ArrowUp, ArrowDown, TriangleAlert, Trash2, ArrowLeftRight, GitMerge, ExternalLink, FileText } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { fmtDateTime } from '../format';
  import Menu from '../components/Menu.svelte';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import ConflictEditor from '../components/ConflictEditor.svelte';
  import { ctx } from '../stores/contextmenu.svelte';
  import { Pencil } from '@lucide/svelte';
  import type { Branch, CommitSummary } from '../types';

  const repo = $derived(app.activeId!);
  const st = $derived(app.status);
  let all = $state<Branch[]>([]); let kind = $state<'local' | 'remote'>('local'); let q = $state(''); let sel = $state<string | null>(null);
  let tab = $state<'status' | 'merge' | 'commits' | 'compare'>('status');
  let createDlg = $state(false); let nname = $state(''); let nstart = $state(''); let nswitch = $state(true);
  let delDlg = $state<Branch | null>(null); let forceDel = $state(false); let mergeDlg = $state(false); let resolveFile = $state<string | null>(null); let abortDlg = $state(false);
  let commits = $state<CommitSummary[]>([]); let cmpBase = $state(''); let cmp = $state<{ only_in_base: number; only_in_head: number } | null>(null); let upDlg = $state(false); let upVal = $state('');
  // Rename (directive §5): local first; the GitHub rename is a separate, separately confirmed step.
  let renDlg = $state<Branch | null>(null); let renNew = $state(''); let renRemote = $state(false); let renTyped = $state(''); let renErr = $state('');
  const renValid = $derived(renNew.trim() !== '' && renNew !== renDlg?.name && /^[^\s~^:?*\[\\-][^\s~^:?*\[\\]*$/.test(renNew) && !renNew.includes('..') && !renNew.endsWith('/') && !renNew.endsWith('.') && !renNew.endsWith('.lock') && !renNew.includes('//') && !renNew.includes('@{'));
  const renUnchanged = $derived(renNew === renDlg?.name);
  const renTaken = $derived(!!renNew && !renUnchanged && all.some((b) => !b.remote && b.name === renNew));
  const canRenRemote = $derived(!!renDlg?.upstream && !!app.status?.remotes.some((r) => r.fetch_url.includes('github.com')));
  /** Local and GitHub outcomes are reported independently so a partial failure stays recoverable. */
  let renLocalDone = $state(false); let renRemoteErr = $state('');
  function openRename(b: Branch) { if (b.remote) return; renDlg = b; renNew = b.name; renRemote = false; renTyped = ''; renErr = ''; renLocalDone = false; renRemoteErr = ''; }
  async function renameOnGitHub(old: string, nw: string) {
    renRemoteErr = '';
    const r = await app.run(`Renaming ${old} on GitHub`, (o) => api.repo.renameBranchRemote(repo, old, nw, o), { cancellable: true, success: (x) => x.note });
    if (!r) { renRemoteErr = `The local branch is now ${nw}, but renaming it on GitHub failed (see the message above). Nothing was lost. You can retry the GitHub step here, or close this dialog and rename it later.`; return false; }
    return true;
  }
  async function doRename() {
    const b = renDlg!; renErr = '';
    if (renLocalDone) { if (await renameOnGitHub(b.name, renNew)) { sel = renNew; renDlg = null; renLocalDone = false; renRemote = false; renTyped = ''; } return; }
    const r = await app.run(`Renaming ${b.name}`, () => api.repo.renameBranch(repo, b.name, renNew), { success: `Renamed ${b.name} to ${renNew} on this computer. Your commits and uncommitted files are unchanged.` });
    if (!r) { renErr = 'The branch was not renamed. The message above says why; nothing changed.'; return; }
    sel = renNew;
    if (renRemote) { renLocalDone = true; if (!(await renameOnGitHub(b.name, renNew))) return; }
    renDlg = null; renLocalDone = false; renRemote = false; renTyped = '';
  }
  function branchMenu(e: MouseEvent, b: Branch) {
    sel = b.name;
    ctx.open(e, [
      { label: b.remote ? 'Check out as local branch' : 'Switch to branch', disabled: b.current, onclick: () => sw(b) },
      { label: 'Rename branch…', disabled: b.remote, hint: b.remote ? 'local branches only' : '', onclick: () => openRename(b) },
      { label: 'Create branch from here…', onclick: () => { nname = ''; nstart = b.name; createDlg = true; } },
      { label: 'Merge into current…', disabled: b.current || !current || !!merging, onclick: () => { sel = b.name; mergeDlg = true; } },
      { divider: true },
      { label: 'Set upstream…', disabled: b.remote, onclick: () => { upVal = b.upstream ?? ''; upDlg = true; } },
      { label: 'Compare with…', onclick: () => { tab = 'compare'; } },
      { label: 'Copy branch name', onclick: () => void navigator.clipboard?.writeText(b.name) },
      { divider: true },
      { label: 'Delete local branch…', danger: true, disabled: b.current || b.remote, onclick: () => { forceDel = false; delDlg = b; } },
    ], 'Branch actions');
  }
  let conflictFiles = $state<{ path: string; binary: boolean }[]>([]);

  $effect(() => { app.rev; api.repo.branches(repo).then((b) => { all = b; if (!sel || !b.some((x) => x.name === sel && x.remote === (kind === 'remote'))) sel = b.find((x) => x.current)?.name ?? b[0]?.name ?? null; }).catch(app.fail); });
  $effect(() => { app.rev; if (st?.merge_in_progress || st?.rebase_in_progress || (st?.changes.some((c) => c.conflicted))) api.repo.conflicts(repo).then((c) => (conflictFiles = c.files)).catch(() => (conflictFiles = [])); else conflictFiles = []; });
  const list = $derived(all.filter((b) => b.remote === (kind === 'remote') && b.name.toLowerCase().includes(q.toLowerCase())));
  const cur = $derived(all.find((b) => b.name === sel && b.remote === (kind === 'remote')) ?? null);
  const current = $derived(all.find((b) => b.current));
  const nLocal = $derived(all.filter((b) => !b.remote).length); const nRemote = $derived(all.filter((b) => b.remote).length);
  $effect(() => { const b = cur, t = tab; app.rev; if (b && t === 'commits') api.repo.log(repo, { rev: b.name, limit: 50 }).then((r) => (commits = r.commits)).catch(() => (commits = [])); });
  $effect(() => { const b = cur, base = cmpBase; cmp = null; if (b && base && tab === 'compare') api.repo.compare(repo, base, b.name).then((c) => (cmp = c)).catch(() => {}); });
  const inConflict = $derived(conflictFiles.length > 0);
  const merging = $derived(st?.merge_in_progress || st?.rebase_in_progress);

  const sw = (b: Branch) => b.remote
    ? app.run(`Creating local branch from ${b.name}`, () => api.repo.createBranch(repo, b.name.split('/').slice(1).join('/'), b.name, true), { success: `Created a local branch tracking ${b.name} and switched to it.` })
    : app.run(`Switching to ${b.name}`, () => api.repo.switchBranch(repo, b.name), { success: `Switched to ${b.name}` });
  async function create() { const r = await app.run('Creating branch', () => api.repo.createBranch(repo, nname, nstart || undefined, nswitch), { success: `Branch ${nname} created${nswitch ? ' and checked out' : ''}.` }); if (r) createDlg = false; }
  async function del() { const b = delDlg!; delDlg = null; await app.run('Deleting branch', () => api.repo.deleteBranch(repo, b.name, forceDel), { success: `Deleted local branch ${b.name}.` }); forceDel = false; }
  async function merge() { mergeDlg = false; const r = await app.run(`Merging ${cur!.name}`, () => api.repo.merge(repo, cur!.name), { success: (m) => (m.already_up_to_date ? 'Already up to date.' : m.fast_forward ? 'Fast-forwarded. Nothing was pushed.' : 'Merged locally. Nothing was pushed.') }); if (r === undefined) tab = 'status'; }
  async function setUp() { const r = await app.run('Setting upstream', () => api.repo.setUpstream(repo, cur!.name, upVal), { success: `${cur!.name} now tracks ${upVal}.` }); if (r) upDlg = false; }
  async function abort() { abortDlg = false; await app.run('Aborting', () => api.repo.abort(repo), { success: 'Aborted. Your branch is back to how it was before the merge.' }); }
  const cont = () => app.run('Completing merge', () => api.repo.continueOp(repo), { success: 'Merge completed locally. Nothing was pushed.' });
</script>

<div class="wrap">
  <section class="panel statbar">
    <div class="s"><GitBranch size={28} class="ic" /><div><span class="muted">Current Branch</span><div class="cyan">{current?.name ?? st?.branch ?? 'detached HEAD'}</div></div></div>
    <div class="s"><ArrowUp size={24} class="ic" /><div><span class="muted">Ahead / Behind</span><div>↑ {st?.ahead ?? 0} ↓ {st?.behind ?? 0} <span class="faint">(last fetch)</span></div></div></div>
    <div class="s"><GitBranch size={28} class="ic" /><div><span class="muted">Total Branches</span><div>{all.length} ({nLocal} local, {nRemote} remote)</div></div></div>
    <div class="s grow"><GitMerge size={28} class="ic" /><div><span class="muted">Merge Status</span><div>{#if inConflict}<span class="warn"><TriangleAlert size={14} /> Conflicts ({conflictFiles.length} file{conflictFiles.length > 1 ? 's' : ''})</span>{:else if merging}<span class="warn">Merge in progress</span>{:else}<span class="ok">No merge in progress</span>{/if}</div></div></div>
  </section>
  <div class="cols">
    <section class="panel left">
      <div class="tabs2"><button class:active={kind === 'local'} onclick={() => (kind = 'local')}>Local Branches ({nLocal})</button><button class:active={kind === 'remote'} onclick={() => (kind = 'remote')}>Remote Branches ({nRemote})</button></div>
      <div class="row" style="padding:10px"><div class="search grow"><Search size={16} /><input class="sin" type="search" placeholder="Search branches…" bind:value={q} aria-label="Search branches" /></div></div>
      <div style="padding:0 10px 10px"><div><button class="btn primary" onclick={() => { nname = ''; nstart = ''; createDlg = true; }}><Plus size={16} /> Create Branch</button></div></div>
      <div class="th row"><span class="grow">Branch</span><span style="width:130px;text-align:center">Ahead / Behind</span><span style="width:28px"></span></div>
      <div class="bl" role="listbox" aria-label="Branches">
        {#each list as b (b.name)}
          <button class="b" class:on={sel === b.name} oncontextmenu={(e) => branchMenu(e, b)} role="option" aria-selected={sel === b.name} onclick={() => (sel = b.name)} ondblclick={() => !b.current && sw(b)}>
            {#if b.current}<Check size={16} class="cyan" />{:else}<span style="width:16px"></span>{/if}<GitBranch size={16} class="muted" /><span class="grow ellipsis">{b.name}</span>
            {#if b.is_default}<span class="badge info">default</span>{/if}{#if b.current && inConflict}<span class="badge warn"><TriangleAlert size={11} /> Conflicts</span>{/if}
            <span class="ab">{#if b.upstream || b.remote}↑ {b.ahead} / ↓ {b.behind}{:else}<span class="faint">no upstream</span>{/if}</span>
          </button>
        {:else}<div class="empty">{all.length === 0 ? 'No branches yet — make a first commit.' : 'No branches match.'}</div>{/each}
      </div>
    </section>

    <section class="panel right">
      {#if cur}
        <div class="rh row"><GitBranch size={30} class="cyan" /><div class="grow"><div class="row"><h3 style="font-size:20px">{cur.name}</h3>{#if cur.current}<span class="badge info">Active</span>{/if}</div><div class="muted ellipsis">{cur.subject || 'No commits'}</div></div></div>
        <div class="row" style="padding:0 16px 10px;flex-wrap:wrap">
          <button class="btn" disabled={cur.current} onclick={() => sw(cur)}><ArrowLeftRight size={16} /> {cur.remote ? 'Check out as local' : 'Switch To'}</button>
          <button class="btn" disabled={cur.current || !current || !!merging} onclick={() => (mergeDlg = true)}><GitMerge size={16} /> Merge into {current?.name ?? 'current'}…</button>
          <button class="btn" disabled={cur.remote} title={cur.remote ? 'Only local branches can be renamed here' : 'Rename this branch'} onclick={() => openRename(cur)}><Pencil size={16} /> Rename Branch…</button>
          <button class="btn danger" disabled={cur.current || cur.remote} onclick={() => { forceDel = false; delDlg = cur; }}><Trash2 size={16} /> Delete…</button>
          <Menu items={[{ label: 'Set upstream…', disabled: cur.remote, onclick: () => { upVal = cur.upstream ?? ''; upDlg = true; } }, { label: 'Create branch from here…', onclick: () => { nname = ''; nstart = cur.name; createDlg = true; } }, { label: 'Compare with…', onclick: () => { tab = 'compare'; } }]}>{#snippet trigger()}<span class="btn icon"><Ellipsis size={16} /></span>{/snippet}</Menu>
        </div>
        <div class="tabs" style="padding:0 14px"><button class="tab" class:active={tab === 'status'} onclick={() => (tab = 'status')}>Status</button><button class="tab" class:active={tab === 'merge'} onclick={() => (tab = 'merge')}>Merge</button><button class="tab" class:active={tab === 'commits'} onclick={() => (tab = 'commits')}>Commits</button><button class="tab" class:active={tab === 'compare'} onclick={() => (tab = 'compare')}>Compare</button></div>
        <div class="pane">
          {#if tab === 'status'}
            {#if inConflict || merging}
              <div class="banner danger"><TriangleAlert size={26} /><div class="grow"><b style="font-size:17px">{inConflict ? 'Merge Conflict Detected' : 'Merge in progress'}</b><div>{inConflict ? `This branch has ${conflictFiles.length} conflicted file${conflictFiles.length > 1 ? 's' : ''}. Nothing is lost: your work and theirs are both preserved until you decide.` : 'All conflicts are resolved. Complete the merge to create the merge commit.'}</div></div></div>
              {#if inConflict}<div class="panel2 tbl"><div class="th row"><b>Conflicted Files ({conflictFiles.length})</b></div>{#each conflictFiles as f}<div class="tr row"><FileText size={16} class="danger" /><span class="grow mono ellipsis">{f.path}</span>{#if f.binary}<span class="badge">binary</span>{/if}<span class="badge danger">Conflict</span><button class="btn small" onclick={() => (resolveFile = f.path)}>Resolve…</button></div>{/each}</div>{/if}
              <div class="panel2" style="padding:12px 14px"><b>Resolution Steps</b><ol class="steps"><li>Open each conflicted file with <b>Resolve…</b>.</li><li>Compare base, ours and theirs.</li><li>Choose one side or combine them in the result editor.</li><li>Mark each file resolved (it is staged for you).</li><li>Review the result in <button class="lnk" onclick={() => app.go('changes')}>Changes</button>.</li><li>Continue the merge to commit locally — or abort to undo it.</li></ol></div>
              <div class="row"><button class="btn primary" disabled={inConflict} onclick={cont}>Continue merge</button><button class="btn danger" onclick={() => (abortDlg = true)}>Abort merge…</button></div>
            {:else}
              <div class="kv"><span class="muted">Upstream</span><span>{cur.upstream ?? 'None configured'}</span><span class="muted">Ahead / Behind</span><span>↑ {cur.ahead} / ↓ {cur.behind} <span class="faint">(from the last fetch)</span></span><span class="muted">Latest commit</span><span><span class="kbd">{cur.sha}</span> {cur.subject}</span></div>
              {#if !cur.remote && !cur.upstream}<div class="banner info">This branch has no upstream. Set one with <b>⋯ › Set upstream…</b> or publish it with Push.</div>{/if}
              {#if cur.behind > 0}<div class="banner info">This branch is behind its upstream by {cur.behind}. Use Pull to integrate.</div>{/if}
            {/if}
          {:else if tab === 'merge'}
            <div class="selectable">Merge <b>{cur.name}</b> into <b>{current?.name}</b>. This creates a local merge commit (or fast-forwards); nothing is published. If your working tree has uncommitted changes, the merge is refused so nothing is overwritten.</div>
            <button class="btn primary" style="align-self:flex-start" disabled={cur.current || !!merging} onclick={() => (mergeDlg = true)}>Merge into {current?.name}…</button>
          {:else if tab === 'commits'}
            {#each commits as c}<div class="tr row"><span class="kbd">{c.short}</span><span class="grow ellipsis">{c.subject}</span><span class="muted">{c.author}</span><span class="faint">{fmtDateTime(c.date_iso)}</span></div>{:else}<div class="empty">No commits.</div>{/each}
          {:else}
            <div class="row"><span class="muted">Compare</span><b>{cur.name}</b><span class="muted">with</span><select class="field" style="width:auto" bind:value={cmpBase} aria-label="Compare against"><option value="">Choose a branch…</option>{#each all.filter((b) => b.name !== cur.name) as b}<option value={b.name}>{b.name}</option>{/each}</select></div>
            {#if cmp}<div class="kv"><span class="muted">Only in {cmpBase}</span><span>{cmp.only_in_base} commit{cmp.only_in_base === 1 ? '' : 's'}</span><span class="muted">Only in {cur.name}</span><span>{cmp.only_in_head} commit{cmp.only_in_head === 1 ? '' : 's'}</span></div>{/if}
          {/if}
        </div>
      {:else}<div class="empty" style="flex:1">Select a branch.</div>{/if}
    </section>
  </div>
</div>

{#if createDlg}<Dialog title="Create branch" onclose={() => (createDlg = false)} width={480}>
  <div><label class="label" for="nb">Branch name</label><input id="nb" class="field" bind:value={nname} placeholder="feature/my-change" spellcheck="false" /></div>
  <div><label class="label" for="ns">Start from</label><select id="ns" class="field" bind:value={nstart}><option value="">Current commit ({current?.name ?? 'HEAD'})</option>{#each all as b}<option value={b.name}>{b.name}</option>{/each}</select></div>
  <label class="row"><input type="checkbox" bind:checked={nswitch} /> Switch to the new branch</label>
  {#snippet footer()}<button class="btn" onclick={() => (createDlg = false)}>Cancel</button><button class="btn primary" disabled={!nname.trim()} onclick={create}>Create</button>{/snippet}</Dialog>{/if}
{#if upDlg}<Dialog title="Set upstream" onclose={() => (upDlg = false)} width={460}><div><label class="label" for="up">Track remote branch</label><select id="up" class="field" bind:value={upVal}><option value="">Choose…</option>{#each all.filter((b) => b.remote) as b}<option value={b.name}>{b.name}</option>{/each}</select></div>
  {#snippet footer()}<button class="btn" onclick={() => (upDlg = false)}>Cancel</button><button class="btn primary" disabled={!upVal} onclick={setUp}>Set upstream</button>{/snippet}</Dialog>{/if}
{#if mergeDlg && cur}<ConfirmDialog title="Merge branches?" confirmLabel="Merge locally" danger={false} onconfirm={merge} oncancel={() => (mergeDlg = false)}>Merge <b>{cur.name}</b> into <b>{current?.name}</b>. A local merge commit is created; nothing is pushed. {#if st && !st.clean}<div class="banner warn" style="margin-top:8px">You have uncommitted changes. The merge will be refused to protect them — commit or discard them first.</div>{/if}</ConfirmDialog>{/if}
{#if renDlg}
  <Dialog title="Rename branch {renDlg.name}" onclose={() => (renDlg = null)} width={620}>
    <div class="rn-field"><label class="label" for="rnn">New name</label><input id="rnn" class="field mono" bind:value={renNew} disabled={renLocalDone} spellcheck="false" aria-invalid={!!renNew && !renUnchanged && (!renValid || renTaken)} />
      {#if renUnchanged}<div class="faint rn-note">Type a new name to enable renaming. This is the branch's current name.</div>
      {:else if renTaken}<div class="danger rn-note">A local branch named <b>{renNew}</b> already exists. Choose another name; nothing will be overwritten.</div>
      {:else if !renValid}<div class="danger rn-note">That is not a valid Git branch name: no spaces, no <span class="mono">~ ^ : ? * [ \</span>, no leading dash, no <span class="mono">..</span>.</div>{/if}</div>
    <div class="rn-scope">
      <div class="rn-row"><b>On this computer</b><span>{renLocalDone ? 'Done. The branch is now ' : 'The branch will be renamed to '}<span class="mono">{renNew || '…'}</span>. Your commits, uncommitted files and working folder are not touched.{#if renDlg.current} You stay on this branch under its new name.{/if}</span></div>
      <div class="rn-row"><b>On GitHub</b><span>{#if renRemote}This branch will also be renamed on GitHub, then the old remote-tracking reference is removed and the new branch is tracked.{:else}Not changed. GitHub keeps the old branch name.{/if}</span></div>
    </div>
    {#if renDlg.is_default}<div class="banner warn selectable"><TriangleAlert size={18} /> <span><b>{renDlg.name} looks like this repository's default branch.</b> Other people's clones, pull requests and build settings may refer to it. Rename it on GitHub only if you coordinate that change.</span></div>{/if}
    {#if canRenRemote}
      <label class="row"><input type="checkbox" bind:checked={renRemote} disabled={renLocalDone} /> <span>Also rename it on GitHub <span class="faint">(a separate step; GitHub moves open pull requests)</span></span></label>
      {#if renRemote}<div class="rn-field"><label class="label" for="rnc">Type <b>{renNew || 'the new name'}</b> to confirm renaming <b>{renDlg.name}</b> on GitHub</label><input id="rnc" class="field mono" bind:value={renTyped} autocomplete="off" spellcheck="false" />
        <div class="faint rn-note">If the branch is protected or your token lacks permission, GitHub refuses and the local rename stays in place.</div></div>{/if}
    {:else}<div class="faint rn-note">This branch has no GitHub upstream, so only a local rename is offered.</div>{/if}
    {#if renErr}<div class="banner danger" role="alert">{renErr}</div>{/if}
    {#if renRemoteErr}<div class="banner warn" role="alert"><TriangleAlert size={18} /> <span>{renRemoteErr}</span></div>{/if}
    {#snippet footer()}<button class="btn" onclick={() => (renDlg = null)}>{renLocalDone ? 'Close (keep local rename)' : 'Cancel'}</button><button class="btn primary" disabled={renUnchanged || !renValid || renTaken || (renRemote && renTyped !== renNew)} onclick={doRename}>{renLocalDone ? 'Retry GitHub rename' : renRemote ? 'Rename here and on GitHub' : 'Rename locally'}</button>{/snippet}
  </Dialog>
{/if}
{#if delDlg}<ConfirmDialog title="Delete branch {delDlg.name}?" confirmLabel="Delete branch" onconfirm={del} oncancel={() => (delDlg = null)}>Deletes the <b>local</b> branch only (the remote is not touched). Git refuses if it has unmerged commits.
  <label class="row" style="margin-top:10px"><input type="checkbox" bind:checked={forceDel} /> Force delete even if unmerged (commits may become unreachable)</label></ConfirmDialog>{/if}
{#if abortDlg}<ConfirmDialog title="Abort the merge?" confirmLabel="Abort merge" onconfirm={abort} oncancel={() => (abortDlg = false)}>Returns the branch to its state before the merge began. Conflict resolutions you made during this merge are discarded; your earlier commits are untouched.</ConfirmDialog>{/if}
{#if resolveFile}<Dialog title="Resolve {resolveFile}" onclose={() => (resolveFile = null)} width={1100}><div style="height:68vh;display:flex;flex-direction:column;margin:-18px"><ConflictEditor {repo} file={resolveFile} onresolved={() => { resolveFile = null; void app.changed(); }} /></div></Dialog>{/if}

<style>
  .wrap { display: flex; flex-direction: column; gap: 12px; padding: 0 20px 14px; flex: 1; min-height: 0; }
  .statbar { display: flex; padding: 10px 6px; } .s { display: flex; gap: 14px; align-items: center; padding: 0 22px; border-right: 1px solid var(--border); } .s:last-child { border: none; } .s :global(.ic) { color: #4aa3e8; } .cyan { color: #4db3ff; }
  .cols { display: grid; grid-template-columns: minmax(380px, 44%) 1fr; gap: 12px; flex: 1; min-height: 0; } .left, .right { display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .tabs2 { display: grid; grid-template-columns: 1fr 1fr; margin: 10px 10px 0; } .tabs2 button { border: 1px solid var(--border-strong); background: var(--bg-raised); padding: 8px; color: var(--text); } .tabs2 button:first-child { border-radius: 6px 0 0 6px; } .tabs2 button:last-child { border-radius: 0 6px 6px 0; } .tabs2 button.active { background: var(--primary); color: #fff; border-color: var(--primary); }
  .search { display: flex; align-items: center; gap: 8px; background: var(--bg-input); border: 1px solid var(--border-strong); border-radius: 8px; padding: 0 10px; height: 38px; color: var(--text-muted); } .sin { background: none; border: none; flex: 1; outline: none; color: var(--text-strong); }
  .th { padding: 6px 14px; color: var(--text-muted); border-bottom: 1px solid var(--border); font-size: 13px; } .bl { overflow: auto; flex: 1; }
  .b { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: 1px solid transparent; border-bottom-color: var(--border); padding: 10px 14px; text-align: left; } .b:hover { background: var(--bg-hover); } .b.on { background: var(--bg-selected); border-color: var(--border-selected); } .ab { width: 130px; text-align: center; font-size: 14px; flex: none; }
  .rh { padding: 16px; } .pane { padding: 14px 16px; display: flex; flex-direction: column; gap: 12px; overflow: auto; flex: 1; }
  .tbl { overflow: hidden; } .tr { padding: 8px 12px; border-top: 1px solid var(--border); } .panel2 { border: 1px solid var(--border); border-radius: 8px; background: #0a1522; }
  .steps { margin: 8px 0 0; padding-left: 22px; display: grid; grid-template-columns: 1fr 1fr; gap: 4px 24px; } .lnk { background: none; border: none; color: var(--primary-hover); padding: 0; text-decoration: underline; }
  .kv { display: grid; grid-template-columns: 150px 1fr; gap: 8px 12px; }
  .rn-field { display: flex; flex-direction: column; gap: 6px; } .rn-note { font-size: 13px; line-height: 1.45; }
  .rn-scope { border: 1px solid var(--border); border-radius: 8px; background: #0a1522; display: flex; flex-direction: column; } .rn-row { display: grid; grid-template-columns: 130px 1fr; gap: 12px; padding: 10px 14px; line-height: 1.5; } .rn-row + .rn-row { border-top: 1px solid var(--border); }
</style>
