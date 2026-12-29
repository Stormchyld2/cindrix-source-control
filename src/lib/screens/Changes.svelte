<script lang="ts">
  import { ArrowUp, ChevronDown, ChevronRight, FileText, FilePlus, Trash2, Undo2, Ellipsis, Maximize2, Settings2, Check, Info, ArrowLeft, ArrowRight, FileJson, TriangleAlert, ArrowLeftRight, GitMerge } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { fileName, dirName, fmtDateTime } from '../format';
  import DiffView from '../components/DiffView.svelte';
  import Menu from '../components/Menu.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import IgnoreDialog from '../components/IgnoreDialog.svelte';
  import ConflictEditor from '../components/ConflictEditor.svelte';
  import type { FileChange, FileDiff, CommitSummary, ChangeKind } from '../types';

  const repo = $derived(app.activeId!);
  const st = $derived(app.status);
  const changes = $derived(st?.changes ?? []);
  let group = $state<'status' | 'stage'>('status');
  let sel = $state<string | null>(null); let picked = $state<Set<string>>(new Set());
  let tab = $state<'diff' | 'file' | 'history'>('diff'); let source = $state<'unstaged' | 'staged'>('unstaged');
  let diff = $state<FileDiff | null>(null); let diffErr = $state(''); let fileText = $state<{ binary: boolean; text: string | null; truncated: boolean } | null>(null);
  let fhist = $state<CommitSummary[]>([]); let hunkFocus = $state(-1);
  let msg = $state(''); let discarding = $state<string[] | null>(null); let ignoreOpen = $state(false); let collapsed = $state<Record<string, boolean>>({});
  let mode = $state<'side-by-side' | 'unified'>(app.prefs?.diff_view ?? 'side-by-side');

  const cur = $derived(changes.find((c) => c.path === sel) ?? null);
  const eff = (c: FileChange): ChangeKind => (c.conflicted ? 'conflicted' : c.staged !== 'none' ? c.staged : c.unstaged);
  const letter = (k: ChangeKind) => ({ modified: 'M', added: 'A', deleted: 'D', renamed: 'R', copied: 'C', type_changed: 'T', untracked: 'U', conflicted: '!', none: '' })[k];
  const cls = (k: ChangeKind) => ({ modified: 'M', added: 'A', deleted: 'D', renamed: 'R', copied: 'A', type_changed: 'M', untracked: 'U', conflicted: 'C', none: 'M' })[k];
  const word = (k: ChangeKind) => ({ modified: 'Modified', added: 'Added', deleted: 'Removed', renamed: 'Renamed', copied: 'Copied', type_changed: 'Type changed', untracked: 'Untracked', conflicted: 'Conflicted', none: '' })[k];
  const isStaged = (c: FileChange) => c.staged !== 'none' && c.unstaged === 'none';
  const partial = (c: FileChange) => c.staged !== 'none' && c.unstaged !== 'none';

  const groups = $derived.by(() => {
    const g: { key: string; title: string; files: FileChange[] }[] = [];
    if (group === 'stage') {
      g.push({ key: 'conf', title: 'Conflicted', files: changes.filter((c) => c.conflicted) });
      g.push({ key: 'staged', title: 'Staged Changes', files: changes.filter((c) => !c.conflicted && c.staged !== 'none') });
      g.push({ key: 'unstaged', title: 'Unstaged Changes', files: changes.filter((c) => !c.conflicted && c.unstaged !== 'none') });
    } else {
      for (const [k, t, kinds] of [['conf', 'Conflicted', ['conflicted']], ['mod', 'Modified', ['modified', 'type_changed']], ['add', 'Added', ['added', 'copied']], ['del', 'Removed', ['deleted']], ['ren', 'Renamed', ['renamed']], ['unt', 'Untracked', ['untracked']]] as [string, string, ChangeKind[]][])
        g.push({ key: k, title: t, files: changes.filter((c) => kinds.includes(eff(c))) });
    }
    return g.filter((x) => x.files.length);
  });

  // keep selection valid; default to the first file
  $effect(() => { const list = changes; untrack(() => { if (!list.some((c) => c.path === sel)) sel = list[0]?.path ?? null; if (picked.size) picked = new Set([...picked].filter((p) => list.some((c) => c.path === p))); }); });
  // the Files page's Commit action asks for a specific file to be selected here (never staged automatically)
  $effect(() => { const p = app.pendingSelect; if (p && changes.some((c) => c.path === p)) untrack(() => { sel = p; app.pendingSelect = null; }); });
  // choose the diff source that has content for the selected file
  $effect(() => { const c = cur; if (c) source = c.unstaged !== 'none' ? 'unstaged' : 'staged'; });
  // Root cause of the diff "flash": this effect re-runs on every app.rev change (each status refresh) and used to
  // blank `diff`/`fileText` first, unmounting the diff view (losing scroll, selected lines, hunk focus). Now the
  // current content stays mounted while the new data loads, and it is replaced only when it actually differs.
  let shownKey = '';
  let reqSeq = 0;
  $effect(() => {
    const f = sel, s = source, t = tab; app.rev; const id = repo; st?.head_oid;
    const key = `${id}|${f}|${s}|${t}`;
    if (key !== shownKey) { diff = null; diffErr = ''; fileText = null; shownKey = key; hunkIdx = 0; hunkFocus = -1; }
    if (!f || !cur || cur.conflicted) return;
    const my = ++reqSeq; const stale = () => my !== reqSeq;
    if (t === 'diff') api.repo.diff(id, f, s).then((d) => { if (!stale() && JSON.stringify(d) !== JSON.stringify(diff)) diff = d; diffErr = ''; }).catch((e) => { if (!stale()) diffErr = e.message; });
    else if (t === 'file') api.repo.fileContent(id, f).then((x) => { if (!stale() && JSON.stringify(x) !== JSON.stringify(fileText)) fileText = x; }).catch((e) => { if (!stale()) diffErr = e.kind === 'io' ? 'This file no longer exists in the working tree.' : e.message; });
    else api.repo.fileHistory(id, f).then((x) => { if (!stale() && JSON.stringify(x.commits) !== JSON.stringify(fhist)) fhist = x.commits; }).catch((e) => { if (!stale()) diffErr = e.message; });
  });

  const total = $derived(diff ? `${diff.additions + diff.deletions} change${diff.additions + diff.deletions === 1 ? '' : 's'} (${diff.additions} addition${diff.additions === 1 ? '' : 's'}, ${diff.deletions} deletion${diff.deletions === 1 ? '' : 's'})` : '');
  const allStaged = $derived(changes.length > 0 && changes.every((c) => isStaged(c)));
  const someStaged = $derived(changes.some((c) => c.staged !== 'none'));
  const stagedCount = $derived(changes.filter((c) => c.staged !== 'none').length);

  const stage = (p: string[]) => app.run('Staging', () => api.repo.stage(repo, p));
  const unstage = (p: string[]) => app.run('Unstaging', () => api.repo.unstage(repo, p));
  function toggle(c: FileChange) { return isStaged(c) ? unstage([c.path]) : stage([c.path]); }
  function click(e: MouseEvent, c: FileChange) {
    if (e.ctrlKey || e.metaKey) { const n = new Set(picked); n.has(c.path) ? n.delete(c.path) : n.add(c.path); picked = n; }
    else { picked = new Set(); }
    sel = c.path; if (tab === 'file' && c.conflicted) tab = 'diff';
  }
  const targets = $derived(picked.size ? [...picked] : sel ? [sel] : []);
  async function commit() {
    if (!st) return;
    const r = await app.run('Committing', () => api.repo.commit(repo, msg), { success: (c) => `Committed ${c.short} locally. Nothing was pushed.` });
    if (r) msg = '';
  }
  /** Explicit, user-initiated: commit first; only if that succeeds, push. A failed push keeps the local commit and can be retried. */
  async function commitAndPush() {
    if (!st) return;
    const c = await app.run('Committing', () => api.repo.commit(repo, msg), { refresh: false });
    if (!c) return;
    msg = '';
    const pushed = await app.run('Pushing', (o) => api.repo.push(repo, !st!.upstream || st!.upstream_gone, o), { cancellable: true, success: `Committed ${c.short} and pushed it to the remote.` });
    if (!pushed) app.toast('warning', `Commit ${c.short} was created locally but the push did not complete`, 'Your commit is safe. Fix the problem shown above, then press Push or Commit & Push again.', 'changes', { scope: 'commit-push' });
  }
  const canPush = $derived(!!st && st.remotes.length > 0);
  async function commitAll() { if (await app.run('Staging all', () => api.repo.stageAll(repo), { refresh: false })) await commit(); }
  async function doDiscard() { const p = discarding!; discarding = null; await app.run('Discarding changes', () => api.repo.discard(repo, p), { success: `Discarded changes to ${p.length} file${p.length > 1 ? 's' : ''}.` }); }
  async function hunk(h: number, lines: number[]) { if (!sel) return; await app.run(source === 'staged' ? 'Unstaging' : 'Staging', () => api.repo.applyHunk(repo, sel!, h, lines, source === 'staged'), { success: undefined }); }
  async function resolved() { await app.changed(); }
  const needsIdentity = $derived(st && (!st.identity.name || !st.identity.email) && !(app.prefs?.git_user_name && app.prefs?.git_user_email));
  let idName = $state(''); let idEmail = $state('');
  async function saveIdentity() { await app.run('Saving identity', () => api.app.updatePrefs({ git_user_name: idName, git_user_email: idEmail }), { success: 'Identity saved for commits made in this app.' }).then(() => app.loadInfo()); }
  let hunkIdx = $state(0);
  const nav = (d: number) => { if (!diff?.hunks.length) return; hunkIdx = (hunkIdx + d + diff.hunks.length) % diff.hunks.length; hunkFocus = hunkIdx; };
  const msgOk = $derived(msg.trim().length > 0 && stagedCount > 0 && !(st?.changes.some((c) => c.conflicted)));
  const conflicts = $derived(changes.filter((c) => c.conflicted));
</script>

<div class="wrap">
  <section class="panel statbar" aria-label="Repository state">
    <div class="s"><span class="ic">▣</span><div><span class="muted">Workspace</span><div class={st && !st.clean ? 'warn' : ''}>{st ? (st.clean ? 'Clean' : `+ ${changes.length} uncommitted change${changes.length === 1 ? '' : 's'}`) : '…'}</div></div></div>
    <div class="s"><span class="ic">⑂</span><div><span class="muted">Branch</span><div>{st?.branch ?? 'detached'}</div></div></div>
    <div class="s"><span class="ic">⇅</span><div><span class="muted">Ahead / Behind</span><div>↑ {st?.ahead ?? 0} ↓ {st?.behind ?? 0} {#if st?.upstream}<span class="faint" title="From the last fetch; fetch to refresh">(last fetch)</span>{:else}<span class="faint">(no upstream)</span>{/if}</div></div></div>
    <div class="s grow"><span class="ic">◷</span><div><span class="muted">Last Commit</span><div class="ellipsis">{st?.last_commit ? `${st.last_commit.short} – ${st.last_commit.subject}` : 'No commits yet'}</div><span class="faint">{fmtDateTime(st?.last_commit?.date_iso)}</span></div></div>
    <div class="s"><span class="dot" class:warn={st && !st.clean} class:ok={st?.clean}></span><div><span class="muted">Working Tree</span><div class={st && !st.clean ? 'warn' : 'ok'}>{st ? (st.clean ? 'Clean' : 'Modified') : '…'}</div></div></div>
  </section>

  {#if st?.merge_in_progress || st?.rebase_in_progress}
    <div class="banner danger"><GitMerge size={20} /><div class="grow"><b>{st.merge_in_progress ? 'A merge' : 'A rebase'} is in progress{conflicts.length ? ` with ${conflicts.length} conflicted file${conflicts.length > 1 ? 's' : ''}` : ''}.</b> {conflicts.length ? 'Open each conflicted file to resolve it.' : 'All conflicts are resolved.'}</div>
      {#if !conflicts.length}<button class="btn primary small" onclick={() => app.run('Completing', () => api.repo.continueOp(repo), { success: 'Completed locally. Nothing was pushed.' })}>Continue</button>{/if}
      <button class="btn small" onclick={() => app.go('branches')}>Branches</button></div>
  {/if}

  <div class="cols">
    <section class="panel list" aria-label="Changed files">
      <div class="lh">
        <input type="checkbox" aria-label="Stage or unstage all" checked={allStaged} indeterminate={someStaged && !allStaged} onchange={() => (allStaged ? app.run('Unstaging all', () => api.repo.unstageAll(repo)) : app.run('Staging all', () => api.repo.stageAll(repo)))} disabled={!changes.length} />
        <b>Changes ({changes.length})</b>
        <button class="btn small" disabled={!targets.length} onclick={() => stage(targets)}><Check size={14} /> Stage Selected</button>
        <button class="btn small" disabled={!targets.length} onclick={() => unstage(targets)}>Unstage Selected</button>
        <button class="btn small icon" aria-label="Discard changes to selected" title="Discard changes…" disabled={!targets.length} onclick={() => (discarding = targets)}><Undo2 size={15} /></button>
        <Menu items={[{ label: 'Group by status', hint: group === 'status' ? '✓' : '', onclick: () => (group = 'status') }, { label: 'Group by staged / unstaged', hint: group === 'stage' ? '✓' : '', onclick: () => (group = 'stage') }, { label: '', divider: true, onclick: () => {} }, { label: 'Edit .gitignore…', onclick: () => (ignoreOpen = true) }, { label: 'Refresh', onclick: () => app.changed() }]}>
          {#snippet trigger()}<span class="btn small icon"><Ellipsis size={16} /></span>{/snippet}
        </Menu>
      </div>
      <div class="files">
        {#each groups as g (g.key)}
          <button class="gh" onclick={() => (collapsed[g.key] = !collapsed[g.key])} aria-expanded={!collapsed[g.key]}>{#if collapsed[g.key]}<ChevronRight size={16} />{:else}<ChevronDown size={16} />{/if} {g.title} ({g.files.length})</button>
          {#if !collapsed[g.key]}
            {#each g.files as c (g.key + c.path)}
              <div class="f" class:on={sel === c.path} class:pk={picked.has(c.path)} role="row" tabindex="0" onclick={(e) => click(e, c)} onkeydown={(e) => { if (e.key === 'Enter') sel = c.path; if (e.key === ' ') { e.preventDefault(); toggle(c); } }}>
                <input type="checkbox" aria-label="Stage {c.path}" checked={c.staged !== 'none'} indeterminate={partial(c)} disabled={c.conflicted} onclick={(e) => e.stopPropagation()} onchange={() => toggle(c)} />
                {#if eff(c) === 'added' || eff(c) === 'untracked'}<FilePlus size={18} class="ok" />{:else if eff(c) === 'deleted'}<Trash2 size={18} class="danger" />{:else if c.path.endsWith('.json')}<FileJson size={18} class="muted" />{:else}<FileText size={18} class="muted" />{/if}
                <span class="fn ellipsis" title={c.path}>{#if c.orig_path}<span class="faint">{c.orig_path} → </span>{/if}{#if group === 'stage' || true}<span class="faint">{dirName(c.path)}</span>{/if}{fileName(c.path)}</span>
                {#if partial(c)}<span class="faint small" title="Part of this file is staged">partly staged</span>{/if}
                <span class="file-badge {cls(eff(c))}" title={word(eff(c))}>{letter(eff(c))}</span>
              </div>
            {/each}
          {/if}
        {:else}
          <div class="empty">{#if st}<Check size={34} class="ok" /><b>Working tree clean</b><span>No uncommitted changes. Edit files in your editor and they appear here.</span>{:else}Loading…{/if}</div>
        {/each}
      </div>
    </section>

    <section class="panel viewer" aria-label="File viewer">
      {#if cur}
        <div class="vh">
          <FileText size={26} class="muted" />
          <div class="grow"><b class="ellipsis" style="font-size:17px">{fileName(cur.path)}</b><div class="muted ellipsis">{dirName(cur.path).replace(/\/$/, '').split('/').join(' › ')}{dirName(cur.path) ? ' › ' : ''}{fileName(cur.path)}</div></div>
          <span class="file-badge {cls(eff(cur))}">{letter(eff(cur))}</span><span>{word(eff(cur))}</span>
          <button class="btn small icon" aria-label="Toggle diff layout" title="Switch side-by-side / unified" onclick={() => { mode = mode === 'unified' ? 'side-by-side' : 'unified'; void api.app.updatePrefs({ diff_view: mode }); }}><ArrowLeftRight size={15} /></button>
        </div>
        {#if cur.conflicted}
          <ConflictEditor {repo} file={cur.path} onresolved={resolved} />
        {:else}
          <div class="tabs"><button class="tab" class:active={tab === 'diff'} onclick={() => (tab = 'diff')}>Diff</button><button class="tab" class:active={tab === 'file'} onclick={() => (tab = 'file')}>File</button><button class="tab" class:active={tab === 'history'} onclick={() => (tab = 'history')}>History</button></div>
          {#if tab === 'diff'}
            <div class="dt row">
              <span class="muted">{diff ? total : ''}</span><span class="grow"></span>
              {#if cur.staged !== 'none' && cur.unstaged !== 'none'}<div class="seg"><button class:active={source === 'unstaged'} onclick={() => (source = 'unstaged')}>Unstaged</button><button class:active={source === 'staged'} onclick={() => (source = 'staged')}>Staged</button></div>
              {:else}<span class="badge">{source === 'staged' ? 'Staged vs HEAD' : cur.unstaged === 'untracked' ? 'New file' : 'Working copy vs index'}</span>{/if}
              <button class="btn small" onclick={() => nav(-1)}><ArrowLeft size={14} /> Previous</button><button class="btn small" onclick={() => nav(1)}>Next <ArrowRight size={14} /></button>
            </div>
            <div class="body">
              {#if diffErr}<div class="banner danger" role="alert">{diffErr}</div>
              {:else if diff}<DiffView {diff} {mode} selectable={cur.unstaged !== 'untracked' && !diff.binary && cur.unstaged !== 'deleted' || source === 'staged'} unstage={source === 'staged'} onhunk={cur.unstaged === 'untracked' ? undefined : hunk} focusHunk={hunkFocus} />
              {:else}<div class="empty">Loading diff…</div>{/if}
            </div>
          {:else if tab === 'file'}
            <div class="body">{#if fileText?.binary}<div class="empty"><b>Binary file</b><span>Contents are not shown.</span></div>{:else if fileText}<pre class="selectable mono ft">{fileText.text}</pre>{#if fileText.truncated}<div class="muted" style="padding:8px">Showing the first 2 MB.</div>{/if}{:else if diffErr}<div class="banner danger">{diffErr}</div>{:else}<div class="empty">Loading…</div>{/if}</div>
          {:else}
            <div class="body">{#each fhist as c}<div class="hrow"><span class="kbd">{c.short}</span><span class="grow ellipsis">{c.subject}</span><span class="muted">{c.author}</span><span class="faint">{fmtDateTime(c.date_iso)}</span></div>{:else}<div class="empty">No commits touch this file yet.</div>{/each}</div>
          {/if}
        {/if}
      {:else}<div class="empty" style="flex:1"><FileText size={38} /><span>Select a file to see its changes.</span></div>{/if}
    </section>
  </div>

  <section class="panel commit" aria-label="Commit">
    <b>Commit Message</b>
    {#if needsIdentity}
      <div class="banner warn" style="margin-top:8px"><TriangleAlert size={18} /><div class="grow"><b>Git does not know who you are yet.</b> Enter a name and email to use for commits made here.
        <div class="row" style="margin-top:8px"><input class="field" placeholder="Name" bind:value={idName} aria-label="Git user name" /><input class="field" placeholder="Email" bind:value={idEmail} aria-label="Git user email" /><button class="btn small" disabled={!idName.trim() || !idEmail.includes('@')} onclick={saveIdentity}>Save</button></div></div></div>
    {/if}
    <div class="row" style="align-items:stretch;margin-top:8px">
      <textarea class="field grow" rows="3" placeholder="Describe your changes (summary on the first line)" bind:value={msg} aria-label="Commit message" onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && msgOk) commit(); }}></textarea>
      <div class="col" style="width:300px;gap:6px">
        <div class="btn-split" style="width:100%"><button class="btn primary grow" style="height:40px" disabled={!msgOk} onclick={commit} title={stagedCount === 0 ? 'Stage at least one file first' : ''}><Check size={18} /> Commit Locally {#if stagedCount}({stagedCount}){/if}</button>
          <Menu items={[{ label: 'Commit & Push', disabled: !msgOk || !canPush, onclick: commitAndPush }, { label: 'Stage all changes, then commit locally', disabled: !changes.length || !msg.trim(), onclick: commitAll }]} label="More commit options">{#snippet trigger()}<span class="btn primary" style="height:40px;width:34px;border-top-left-radius:0;border-bottom-left-radius:0;border-left-color:#ffffff40"><ChevronDown size={16} /></span>{/snippet}</Menu></div>
        <button class="btn grow" style="height:36px" disabled={!msgOk || !canPush} onclick={commitAndPush} title={!canPush ? 'This repository has no remote to push to' : stagedCount === 0 ? 'Stage at least one file first' : 'Commit the staged files, then push this branch'}><ArrowUp size={16} /> Commit &amp; Push</button>
        <div class="note"><Info size={16} /><span>This will create a local commit only. Use <b>Push</b> to publish to GitHub.</span></div>
      </div>
    </div>
  </section>
</div>

{#if discarding}
  <ConfirmDialog title="Discard changes?" confirmLabel="Discard" onconfirm={doDiscard} oncancel={() => (discarding = null)}>
    This permanently discards your uncommitted edits to {discarding.length === 1 ? 'this file' : `these ${discarding.length} files`} and cannot be undone:
    <ul class="mono" style="margin:8px 0 0;padding-left:20px">{#each discarding.slice(0, 8) as p}<li>{p}</li>{/each}{#if discarding.length > 8}<li>…and {discarding.length - 8} more</li>{/if}</ul>
    Untracked files in the list are deleted from disk. Staged versions are kept.
  </ConfirmDialog>
{/if}
{#if ignoreOpen}<IgnoreDialog {repo} onclose={() => (ignoreOpen = false)} />{/if}

<style>
  .wrap { display: flex; flex-direction: column; gap: 12px; padding: 0 20px 14px; flex: 1; min-height: 0; }
  .statbar { display: flex; padding: 10px 6px; } .s { display: flex; gap: 12px; align-items: center; padding: 0 20px; border-right: 1px solid var(--border); } .s:last-child { border: none; } .ic { font-size: 26px; color: #4aa3e8; }
  .cols { display: grid; grid-template-columns: minmax(340px, 42%) 1fr; gap: 12px; flex: 1; min-height: 360px; }
  .list, .viewer { display: flex; flex-direction: column; min-height: 0; min-width: 0; overflow: hidden; }
  .lh { display: flex; gap: 8px; align-items: center; padding: 10px 12px; border-bottom: 1px solid var(--border); flex-wrap: wrap; } .lh b { margin-right: auto; font-size: 16px; }
  .files { overflow: auto; flex: 1; padding: 4px 0; }
  .gh { display: flex; gap: 6px; align-items: center; width: 100%; background: none; border: none; color: var(--text-strong); font-weight: 600; padding: 8px 12px; text-align: left; font-size: 15px; }
  .f { display: flex; gap: 10px; align-items: center; padding: 6px 12px; margin: 0 6px; border-radius: 6px; border: 1px solid transparent; min-height: 38px; } .f:hover { background: var(--bg-hover); }
  .f.on { background: var(--bg-selected); border-color: var(--border-selected); } .f.pk { box-shadow: inset 3px 0 0 var(--primary); }
  .fn { flex: 1; min-width: 0; font-size: 15px; } .small { font-size: 12px; }
  .vh { display: flex; gap: 12px; align-items: center; padding: 12px 14px; }
  .viewer .tabs { padding: 0 8px; } .dt { padding: 8px 12px; border-bottom: 1px solid var(--border); font-size: 13.5px; }
  .body { overflow: auto; flex: 1; min-height: 0; } .ft { margin: 0; padding: 10px 14px; font-size: 13px; white-space: pre-wrap; word-break: break-word; }
  .hrow { display: flex; gap: 12px; align-items: center; padding: 8px 14px; border-bottom: 1px solid var(--border); }
  .commit { padding: 12px 14px; } .commit textarea { min-height: 78px; }
  .note { display: flex; gap: 8px; font-size: 13px; color: var(--text-muted); border: 1px solid var(--border-strong); border-radius: 8px; padding: 8px 10px; }
</style>
