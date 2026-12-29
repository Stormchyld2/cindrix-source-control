<script lang="ts">
  import { LayoutGrid, Tag as TagIcon, RefreshCw, Plus, Ellipsis, Calendar, GitBranch, Pencil, FileText, Download, Package, Lock, Globe, Upload, WifiOff, TriangleAlert, ExternalLink, CircleCheck } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import { fmtDate, fmtDateTime, bytes } from '../format';
  import Dialog from '../components/Dialog.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import Menu from '../components/Menu.svelte';
  import type { Release, Tag, TagState, TagDetail, ResolvedCommit, RemoteBranch } from '../types';

  const repo = $derived(app.activeId!);
  let top = $state<'overview' | 'releases' | 'tags'>('releases'); let rels = $state<Release[]>([]); let tags = $state<Tag[]>([]); let tstates = $state<TagState[] | null>(null); let tagErr = $state(''); let tdetail = $state<TagDetail | null>(null); let delRemote = $state<TagState | null>(null); let delLocalFrom = $state<TagState | null>(null);
  const remoteTags = $derived(tstates ? tstates.filter((t) => t.remote).map((t) => t.name) : null);
  let err = $state<{ kind: string; message: string } | null>(null); let loading = $state(true); let sel = $state<number | null>(null); let dtab = $state<'details' | 'assets'>('details');
  let order = $state<'new' | 'old'>('new'); let vis = $state<{ private: boolean; full_name: string } | null>(null);
  let dlg = $state<null | { edit: Release | null }>(null); let tagDlg = $state(false); let pushing = $state<Tag | null>(null); let delTag = $state<Tag | null>(null);
  // form
  let fTag = $state(''); let fTarget = $state(''); let fName = $state(''); let fBody = $state(''); let fDraft = $state(true); let fPre = $state(false); let fLatest = $state(true); let fFiles = $state<string[]>([]); let fOk = $state(false); let busy = $state(false);
  // Release target (directive 3.7): chosen explicitly from remote branches, tags or a verified commit — never guessed or substituted.
  let tKind = $state<'branch' | 'tag' | 'commit'>('branch'); let tBranch = $state(''); let tTag = $state(''); let tCommit = $state('');
  let rbr = $state<RemoteBranch[] | null>(null); let rbrNote = $state(''); let resolved = $state<ResolvedCommit | null>(null); let resolveErr = $state(''); let resolving = $state(false);
  let snap = $state('');
  async function loadTargets() {
    rbr = null; rbrNote = '';
    try { rbr = await api.repo.remoteBranches(repo); }
    catch (e) {
      const local = await api.repo.branches(repo).catch(() => [] as import('../types').Branch[]);
      rbr = local.filter((b) => b.remote && !b.name.endsWith('/HEAD')).map((b) => ({ name: b.name.split('/').slice(1).join('/'), oid: b.sha }));
      rbrNote = `The remote could not be read (${(e as { message?: string }).message ?? 'offline'}), so this list comes from your last fetch and may be out of date.`;
    }
    if (tKind === 'branch' && !tBranch) tBranch = rbr.find((b) => b.name === app.status?.branch)?.name ?? rbr.find((b) => b.name === 'main')?.name ?? rbr[0]?.name ?? '';
  }
  async function resolveCommit() {
    resolved = null; resolveErr = ''; const v = tCommit.trim(); if (!v) return;
    resolving = true;
    try { resolved = await api.repo.resolveCommit(repo, v); } catch (e) { resolveErr = (e as { message?: string }).message ?? 'That commit could not be found.'; }
    resolving = false;
  }
  const target = $derived.by((): { value: string | undefined; problem: string } => {
    if (dlg?.edit) return { value: undefined, problem: '' };
    if (tKind === 'branch') return rbr === null ? { value: undefined, problem: 'Loading remote branches…' } : rbr.some((b) => b.name === tBranch) ? { value: tBranch, problem: '' } : { value: undefined, problem: 'Choose a branch that exists on the remote.' };
    if (tKind === 'tag') return tags.some((t) => t.name === tTag) || (tstates ?? []).some((t) => t.name === tTag) ? { value: tTag, problem: '' } : { value: undefined, problem: 'Choose an existing tag.' };
    if (!tCommit.trim()) return { value: undefined, problem: 'Enter a commit id.' };
    if (resolveErr) return { value: undefined, problem: resolveErr };
    if (!resolved || resolved.input !== tCommit.trim()) return { value: undefined, problem: 'Press Verify to check that this commit exists.' };
    return { value: resolved.oid, problem: '' };
  });
  let tName = $state(''); let tMsg = $state(''); let tTarget = $state('');

  async function load() {
    loading = true;
    tags = await api.repo.tags(repo).catch(() => []);
    try { const r = await api.releases.list(repo); rels = r.releases; err = null; if (sel === null || !rels.some((x) => x.id === sel)) sel = rels[0]?.id ?? null; vis = await api.releases.visibility(repo).catch(() => null); }
    catch (e) { const x = e as { kind: string; message: string }; err = { kind: x.kind, message: x.message }; rels = []; }
    finally { loading = false; }
  }
  $effect(() => { app.rev; void load(); });
  const sorted = $derived([...rels].sort((a, b) => (order === 'new' ? 1 : -1) * ((b.published_at ?? b.created_at ?? '').localeCompare(a.published_at ?? a.created_at ?? ''))));
  const latest = $derived([...rels].filter((r) => !r.draft && !r.prerelease).sort((a, b) => (b.published_at ?? '').localeCompare(a.published_at ?? ''))[0]);
  const cur = $derived(rels.find((r) => r.id === sel) ?? null);
    async function checkRemote() {
    tagErr = '';
    const r = await app.run('Comparing local and remote tags', () => api.repo.tagStates(repo), { refresh: false });
    if (r) tstates = r; else tagErr = 'The remote could not be read, so only local tags are shown. Check your connection and sign-in, then try again.';
  }
  const tagRows = $derived<TagState[]>(tstates ?? tags.map((t) => ({ name: t.name, state: 'local_only' as const, local: t, remote: null })));
  const stateLabel = (t: TagState) => (!tstates ? 'Not checked' : ({ local_only: 'Local only', remote_only: 'Remote only', synchronized: 'Synchronized', divergent: 'Divergent' })[t.state]);
  const stateTone = (t: TagState) => (!tstates ? 'faint' : ({ local_only: 'warn', remote_only: 'info', synchronized: 'ok', divergent: 'danger' })[t.state]);
  async function showDetail(name: string) { const d = await app.run('Reading tag', () => api.repo.tagDetail(repo, name), { refresh: false }); if (d) tdetail = d; }
  async function fetchOne(name: string) { await app.run(`Fetching tag ${name}`, (o) => api.repo.fetchTag(repo, name, o), { cancellable: true, success: `Tag ${name} fetched from the remote. No other tags or branches were changed.`, refresh: false }); await app.refreshStatus(); tags = await api.repo.tags(repo).catch(() => tags); await checkRemote(); }
  async function rmRemoteTag() { const t = delRemote!; delRemote = null; const r = await app.run(`Deleting tag ${t.name} on the remote`, (o) => api.repo.deleteRemoteTag(repo, t.name, o), { cancellable: true, success: `Deleted ${t.name} on the remote. Your local copy (if any) was not touched.`, refresh: false }); if (r) await checkRemote(); }

  function openForm(r: Release | null) {
    dlg = { edit: r }; fOk = false; fFiles = [];
    fTag = r?.tag_name ?? ''; fName = r?.name ?? ''; fBody = r?.body ?? ''; fDraft = r ? r.draft : true; fPre = r?.prerelease ?? false; fLatest = r ? r.id === latest?.id : true;
    tKind = 'branch'; tBranch = ''; tTag = ''; tCommit = ''; resolved = null; resolveErr = '';
    snap = JSON.stringify([fTag, fName, fBody, fDraft, fPre, fLatest]);
    if (!r) void loadTargets();
  }
  async function addFiles() { const f = await runtime().host.pick({ title: 'Choose a file to attach', directory: false }); if (f && !fFiles.includes(f)) fFiles = [...fFiles, f]; }
  async function save() {
    busy = true;
    const d = { tag_name: fTag.trim(), target: target.value, name: fName, body: fBody, draft: fDraft, prerelease: fPre, make_latest: fPre || fDraft ? false : fLatest };
    const r = await app.run(dlg?.edit ? 'Updating release' : 'Creating release', async () => {
      const rel = dlg!.edit ? await api.releases.update(repo, dlg!.edit.id, d) : await api.releases.create(repo, d);
      for (const f of fFiles) await api.releases.upload(repo, rel.id, f);
      return rel;
    }, { success: (x) => `${x.draft ? 'Draft saved' : 'Release published'}: ${x.tag_name}${fFiles.length ? ` with ${fFiles.length} attachment${fFiles.length > 1 ? 's' : ''}` : ''}.` });
    busy = false; if (r) { dlg = null; sel = r.id; }
  }
  async function dlAsset(id: number) { const d = await runtime().host.pick({ title: 'Choose where to save the download', directory: true }); if (!d) return; await app.run('Downloading', () => api.releases.downloadAsset(repo, id, d), { success: (r) => `Saved to ${r.path}. It was not opened or run.`, refresh: false }); }
  async function mkTag() { const r = await app.run('Creating tag', () => api.repo.createTag(repo, tName, tMsg, tTarget || undefined), { success: `Local annotated tag ${tName} created. It is not on GitHub until you publish it.` }); if (r) tagDlg = false; }
  async function pushTag() { const t = pushing!; pushing = null; const r = await app.run(`Publishing tag ${t.name}`, (o) => api.repo.pushTag(repo, t.name, o), { cancellable: true, success: `Tag ${t.name} published to the remote.` }); if (r) await checkRemote(); }
  async function rmTag() { const t = delTag!; delTag = null; await app.run('Deleting tag', () => api.repo.deleteTag(repo, t.name), { success: `Deleted local tag ${t.name}. The remote was not touched.` }); if (tstates) await checkRemote(); }
  const tagMissing = $derived(fTag && !dlg?.edit && tags.some((t) => t.name === fTag) && remoteTags && !remoteTags.includes(fTag));
  const notes = (s: string | null) => s ?? '';
  const canLatest = $derived(!fPre && !fDraft);
  const dirty = $derived(!!dlg && (dlg.edit ? JSON.stringify([fTag, fName, fBody, fDraft, fPre, fLatest]) !== snap || fFiles.length > 0 : true));
  let discardAsk = $state(false);
  function closeForm() { if (dlg?.edit && dirty) discardAsk = true; else dlg = null; }
</script>

<div class="wrap">
  <div class="row bar">
    <div class="tabs grow" style="border:none">
      <button class="tab" class:active={top === 'overview'} onclick={() => (top = 'overview')}><LayoutGrid size={16} /> Overview</button>
      <button class="tab" class:active={top === 'releases'} onclick={() => (top = 'releases')}><TagIcon size={16} /> Releases</button>
      <button class="tab" class:active={top === 'tags'} onclick={() => { top = 'tags'; if (!tstates && app.status?.remotes.length) void checkRemote(); }}><TagIcon size={16} /> Tags</button>
    </div>
    <button class="btn" onclick={load}><RefreshCw size={15} class={loading ? 'spin' : ''} /> Refresh</button>
    <button class="btn primary" disabled={!!err} onclick={() => openForm(null)}><Plus size={16} /> Create Release</button>
  </div>

  {#if err && top !== 'tags'}
    <div class="banner {err.kind === 'offline' || err.kind === 'not_connected' || err.kind === 'no_github_remote' ? 'info' : 'danger'}" role="alert">{#if err.kind === 'offline'}<WifiOff size={20} />{:else}<TriangleAlert size={20} />{/if}<div class="grow selectable"><b>{err.kind === 'offline' ? 'Offline' : err.kind === 'not_connected' ? 'GitHub is not connected' : err.kind === 'no_github_remote' ? 'No GitHub remote' : 'Could not load releases'}</b><div>{err.message}</div><div class="muted">Local tags still work: see the Tags tab.</div></div>
      <button class="btn small" onclick={() => (err?.kind === 'not_connected' ? app.go('settings') : load())}>{err?.kind === 'not_connected' ? 'Open Settings' : 'Retry'}</button></div>
  {/if}

  {#if top === 'overview'}
    <div class="grid"><div class="panel pad"><span class="muted">Releases on GitHub</span><h2>{rels.length}</h2></div><div class="panel pad"><span class="muted">Latest release</span><h2>{latest?.tag_name ?? '—'}</h2></div><div class="panel pad"><span class="muted">Local tags</span><h2>{tags.length}</h2></div>
      <div class="panel pad"><span class="muted">Repository visibility</span><h2 class="row">{#if vis}{#if vis.private}<Lock size={20} /> Private{:else}<Globe size={20} /> Public{/if}{:else}—{/if}</h2></div></div>
    {#if vis && !vis.private}<div class="banner warn"><Globe size={18} /> This repository is <b>public</b>. Published releases and their attachments are visible to everyone.</div>{/if}
    <div class="panel pad col"><b>Local tags not yet on a release</b>{#each tags.filter((t) => !rels.some((r) => r.tag_name === t.name)) as t}<div class="row"><span class="kbd">{t.name}</span><span class="muted">{t.message}</span></div>{:else}<span class="muted">All local tags have a matching release.</span>{/each}</div>
  {:else if top === 'tags'}
    <div class="row"><button class="btn primary" onclick={() => { tName = ''; tMsg = ''; tTarget = ''; tagDlg = true; }}><Plus size={16} /> Create annotated tag</button><button class="btn" onclick={checkRemote} disabled={!app.status?.remotes.length}><RefreshCw size={15} /> Check what is on the remote</button><span class="muted">Tags are local until you publish them.</span></div>
    {#if tagErr}<div class="banner warn" role="alert"><TriangleAlert size={18} /><div class="grow">{tagErr}</div><button class="btn small" onclick={checkRemote}>Retry</button></div>{/if}
    <div class="panel tbl"><div class="th row"><span style="width:170px">Tag</span><span style="width:90px">Type</span><span class="grow">Commit and annotation</span><span style="width:130px">Created</span><span style="width:130px">Remote state</span><span style="width:330px"></span></div>
      {#each tagRows as t (t.name)}<div class="tr row"><b style="width:170px" class="ellipsis" title={t.name}>{t.name}</b><span style="width:90px" class="badge">{t.local ? (t.local.annotated ? 'annotated' : 'lightweight') : 'remote'}</span>
        <span class="grow ellipsis muted">{#if t.local}<span class="mono">{t.local.target}</span> · {t.local.message || 'no annotation'}{:else if t.remote}<span class="mono">{t.remote.commit.slice(0, 7)}</span> · fetch it to read its annotation{/if}</span>
        <span style="width:130px" class="muted">{t.local ? fmtDate(t.local.date_iso) : '—'}</span>
        <span style="width:130px" class={stateTone(t)} title={t.state === 'divergent' ? 'The local and remote tags have the same name but point at different objects. Nothing is overwritten automatically.' : undefined}>{stateLabel(t)}</span>
        <span style="width:330px" class="row" >
          <button class="btn small" onclick={() => showDetail(t.name)} disabled={!t.local} title={t.local ? 'Show the commit and annotation' : 'Fetch this tag to see its details'}>Details</button>
          {#if t.state === 'remote_only'}<button class="btn small" onclick={() => fetchOne(t.name)}><Download size={14} /> Fetch</button>{/if}
          {#if t.local && (!tstates || t.state === 'local_only')}<button class="btn small" disabled={!app.status?.remotes.length} onclick={() => (pushing = t.local)}><Upload size={14} /> Publish…</button>{/if}
          {#if t.local}<button class="btn small danger" onclick={() => (delTag = t.local)} title="Removes only the copy on this computer">Delete local</button>{/if}
          {#if t.remote}<button class="btn small danger" onclick={() => (delRemote = t)} title="Removes the tag on GitHub; your local copy stays">Delete remote…</button>{/if}
        </span></div>{:else}<div class="empty">No tags yet. Create an annotated tag to mark a version.</div>{/each}</div>
  {:else if !err}
    <div class="cols">
      <section class="panel left"><div class="ph row"><b class="grow">Releases ({rels.length})</b><select class="field" style="width:auto" bind:value={order} aria-label="Order"><option value="new">Newest First</option><option value="old">Oldest First</option></select></div>
        <div style="overflow:auto">{#each sorted as r (r.id)}<button class="rel" class:on={sel === r.id} onclick={() => (sel = r.id)}><span class="rail"><span class="node" class:filled={sel === r.id}></span></span><span class="grow"><span class="row"><TagIcon size={16} class="cyan" /><b>{r.tag_name}</b>{#if r.id === latest?.id}<span class="badge ok">Latest</span>{/if}{#if r.prerelease}<span class="badge info">Prerelease</span>{/if}{#if r.draft}<span class="badge warn">Draft</span>{/if}</span><span class="muted ellipsis" style="display:block">{r.name ?? ''}</span><span class="faint row"><Calendar size={13} /> {fmtDate(r.published_at ?? r.created_at)}</span></span><span class="badge {r.draft ? 'warn' : 'ok'}">{r.draft ? 'Draft' : 'Published'}</span></button>{:else}<div class="empty">{loading ? 'Loading…' : 'No releases yet. Create one to publish a version.'}</div>{/each}</div></section>
      <section class="panel right">
        {#if cur}
          <div class="rh row"><TagIcon size={30} class="cyan" /><div class="grow"><div class="row"><h3 style="font-size:24px">{cur.tag_name}</h3>{#if cur.id === latest?.id}<span class="badge ok">Latest Release</span>{/if}</div><div class="muted">{cur.name}</div></div><button class="btn" onclick={() => openForm(cur)}><Pencil size={15} /> Edit Release</button>
            <Menu items={[{ label: 'Open on GitHub', onclick: () => runtime().host.openUrl(cur.html_url) }]}>{#snippet trigger()}<span class="btn icon"><Ellipsis size={16} /></span>{/snippet}</Menu></div>
          <div class="info row"><span class={cur.draft ? 'warn' : 'ok'}>● {cur.draft ? 'Draft (not public)' : 'Published'}</span><span class="row"><Calendar size={14} /> {fmtDateTime(cur.published_at ?? cur.created_at)}</span><span class="row"><GitBranch size={14} /> {cur.target_commitish}</span>{#if vis}<span class="row">{#if vis.private}<Lock size={14} /> Private repository{:else}<Globe size={14} /> Public repository{/if}</span>{/if}</div>
          <div class="tabs" style="padding:0 10px"><button class="tab" class:active={dtab === 'details'} onclick={() => (dtab = 'details')}><FileText size={15} /> Release Details</button><button class="tab" class:active={dtab === 'assets'} onclick={() => (dtab = 'assets')}><Package size={15} /> Assets ({cur.assets.length})</button></div>
          <div class="pane">{#if dtab === 'details'}
            <div class="two"><div class="panel2"><div class="ph"><b>Release Notes</b></div><pre class="notes selectable">{notes(cur.body) || 'No release notes.'}</pre></div>
              <div class="panel2"><div class="ph"><b>Release Properties</b></div><div class="kv"><span class="muted">Tag</span><span class="kbd">{cur.tag_name}</span><span class="muted">State</span><span>{cur.draft ? 'Draft' : 'Published'}</span><span class="muted">Latest</span><span>{cur.id === latest?.id ? 'Yes' : 'No'}</span><span class="muted">Prerelease</span><span>{cur.prerelease ? 'Yes' : 'No'}</span><span class="muted">Local tag</span><span>{tags.some((t) => t.name === cur.tag_name) ? 'Present' : 'Not in this clone'}</span></div></div></div>
          {:else}
            <div class="panel2 tbl"><div class="th row"><span class="grow">Name</span><span style="width:90px">Size</span><span style="width:90px">Downloads</span><span style="width:110px"></span></div>{#each cur.assets as a}<div class="tr row"><Package size={16} class="muted" /><span class="grow ellipsis">{a.name}</span><span style="width:90px">{bytes(a.size)}</span><span style="width:90px">{a.download_count}</span><button class="btn small primary" style="width:110px" onclick={() => dlAsset(a.id)}><Download size={14} /> Download</button></div>{:else}<div class="empty">No attachments.</div>{/each}</div>
          {/if}</div>
        {:else}<div class="empty" style="flex:1">{rels.length ? 'Select a release.' : ''}</div>{/if}
      </section>
    </div>
  {/if}
</div>

{#if dlg}
  <Dialog title={dlg.edit ? `Edit release ${dlg.edit.tag_name}` : 'Create release'} onclose={closeForm} width={680}>
    <div class="row"><div class="grow"><label class="label" for="rt">Tag</label><input id="rt" class="field" list="tl" bind:value={fTag} disabled={!!dlg.edit} placeholder="v1.0.0" /><datalist id="tl">{#each tags as t}<option value={t.name}></option>{/each}</datalist></div><div class="grow"><label class="label" for="rg">Target (used only if the tag is not on GitHub yet)</label>
      {#if dlg.edit}<div class="muted" style="padding-top:8px">{dlg.edit.target_commitish} <span class="faint">(a release's target cannot be changed)</span></div>
      {:else}
        <div class="row"><select class="field" style="width:120px" bind:value={tKind} aria-label="Target type"><option value="branch">Branch</option><option value="tag">Tag</option><option value="commit">Commit</option></select>
        {#if tKind === 'branch'}<select id="rg" class="field grow" bind:value={tBranch} aria-label="Target branch">{#each rbr ?? [] as b}<option value={b.name}>{b.name}</option>{/each}</select>
        {:else if tKind === 'tag'}<select id="rg" class="field grow" bind:value={tTag} aria-label="Target tag"><option value="">Choose a tag…</option>{#each tstates ?? tags.map((t) => ({ name: t.name })) as t}<option value={t.name}>{t.name}</option>{/each}</select>
        {:else}<input id="rg" class="field grow mono" bind:value={tCommit} placeholder="commit id (7 to 40 characters)" oninput={() => { resolved = null; resolveErr = ''; }} onkeydown={(e) => { if (e.key === 'Enter') void resolveCommit(); }} /><button class="btn small" disabled={!tCommit.trim() || resolving} onclick={resolveCommit}>Verify</button>{/if}</div>
        {#if rbrNote && tKind === 'branch'}<div class="faint" style="font-size:12.5px">{rbrNote}</div>{/if}
        {#if tKind === 'commit' && resolved && resolved.input === tCommit.trim()}<div class="ok" style="font-size:13px">Verified: <span class="mono">{resolved.oid}</span> · {resolved.subject}{#if resolved.expanded} — the short id was expanded to the full id shown, and that full id is what will be sent.{/if}</div>{#if !resolved.on_remote}<div class="warn" style="font-size:13px">This commit is not on any remote branch you have fetched. GitHub may reject it until you push the commit.</div>{/if}{/if}
        {#if target.problem && !(tKind === 'commit' && !tCommit.trim())}<div class="warn" style="font-size:13px">{target.problem}</div>{/if}
      {/if}</div></div>
    {#if tagMissing}<div class="banner warn">Tag <b>{fTag}</b> exists locally but not on the remote. Publishing the release will create the tag on GitHub at the target above instead of your local tag. To use your local tag, publish it first from the Tags tab.</div>{/if}
    <div><label class="label" for="rn">Title</label><input id="rn" class="field" bind:value={fName} /></div>
    <div><label class="label" for="rb">Release notes</label><textarea id="rb" class="field" rows="7" bind:value={fBody}></textarea></div>
    <div class="row" style="flex-wrap:wrap"><label class="row"><input type="checkbox" bind:checked={fDraft} /> Save as draft (not public)</label><label class="row"><input type="checkbox" bind:checked={fPre} /> Prerelease</label><label class="row" title={canLatest ? undefined : 'Drafts and prereleases cannot be the latest release'}><input type="checkbox" checked={canLatest && fLatest} disabled={!canLatest} onchange={(e) => (fLatest = e.currentTarget.checked)} /> Set as latest release{#if !canLatest}<span class="faint"> (not available for drafts and prereleases)</span>{/if}</label></div>
    <div><div class="row"><b>Attachments</b><button class="btn small" onclick={addFiles}><Plus size={14} /> Add file…</button></div>{#each fFiles as f}<div class="row mono muted" style="font-size:13px">{f} <button class="btn small ghost" onclick={() => (fFiles = fFiles.filter((x) => x !== f))}>Remove</button></div>{/each}{#if !fFiles.length}<div class="faint">Only files you choose here are uploaded.</div>{/if}</div>
    <div class="banner {fDraft ? 'info' : 'warn'}">{#if fDraft}A draft is only visible to people with write access.{:else}<span class="selectable"><b>This publishes the release{vis ? ` on a ${vis.private ? 'private' : 'public'} repository (${vis.full_name})` : ''}.</b> {vis && !vis.private ? 'Everyone on the internet will be able to see it and download attachments.' : 'People with access to the repository will see it.'}</span>{/if}
      <label class="row" style="margin-top:6px"><input type="checkbox" bind:checked={fOk} /> {fDraft ? 'Save this draft to GitHub' : 'I confirm I want to publish this release'}</label></div>
    {#snippet footer()}{#if dlg?.edit}<span class="grow {dirty ? 'warn' : 'faint'}" aria-live="polite">{dirty ? 'Unsaved changes' : 'No changes yet'}</span>{/if}<button class="btn" onclick={closeForm}>Cancel</button><button class="btn primary" disabled={!fOk || !fTag.trim() || busy || !dirty || (!dlg?.edit && !target.value)} onclick={save}>{dlg?.edit ? 'Save changes' : fDraft ? 'Save draft' : 'Publish release'}</button>{/snippet}
  </Dialog>
{/if}
{#if tagDlg}<Dialog title="Create annotated tag" onclose={() => (tagDlg = false)} width={480}><div><label class="label" for="tn">Tag name</label><input id="tn" class="field" bind:value={tName} placeholder="v1.0.0" /></div><div><label class="label" for="tm">Annotation</label><input id="tm" class="field" bind:value={tMsg} /></div><div><label class="label" for="tt">Commit (optional, defaults to HEAD)</label><input id="tt" class="field mono" bind:value={tTarget} placeholder="HEAD" /></div><div class="muted">The tag is created locally. Nothing is published.</div>
  {#snippet footer()}<button class="btn" onclick={() => (tagDlg = false)}>Cancel</button><button class="btn primary" disabled={!tName.trim() || !tMsg.trim()} onclick={mkTag}>Create tag</button>{/snippet}</Dialog>{/if}
{#if pushing}<ConfirmDialog title="Publish tag {pushing.name}?" confirmLabel="Publish tag" danger={false} onconfirm={pushTag} oncancel={() => (pushing = null)}>This sends tag <b>{pushing.name}</b> to <b>origin</b>. It becomes visible to anyone who can see the repository{vis ? ` (${vis.private ? 'private' : 'public'})` : ''}. It does not create a release.</ConfirmDialog>{/if}
{#if discardAsk}<ConfirmDialog title="Discard your changes?" confirmLabel="Discard changes" onconfirm={() => { discardAsk = false; dlg = null; }} oncancel={() => (discardAsk = false)}>You edited this release but did not save. Closing will discard those edits. Nothing was sent to GitHub.</ConfirmDialog>{/if}
{#if tdetail}<Dialog title="Tag {tdetail.name}" onclose={() => (tdetail = null)} width={560}><div class="kv" style="grid-template-columns:120px 1fr"><span class="muted">Type</span><span>{tdetail.annotated ? 'Annotated' : 'Lightweight'}</span><span class="muted">Points at</span><span class="selectable"><span class="mono">{tdetail.commit.slice(0, 12)}</span> {tdetail.commit_subject}</span><span class="muted">Commit date</span><span>{fmtDateTime(tdetail.commit_date)}</span>{#if tdetail.annotated}<span class="muted">Tagged by</span><span>{tdetail.tagger}</span><span class="muted">Tagged on</span><span>{fmtDateTime(tdetail.tagged_date)}</span><span class="muted">Annotation</span><pre class="notes selectable" style="max-height:180px">{tdetail.message}</pre>{/if}</div>{#snippet footer()}<button class="btn primary" onclick={() => (tdetail = null)}>Close</button>{/snippet}</Dialog>{/if}
{#if delRemote}<ConfirmDialog title="Delete tag {delRemote.name} on the remote?" confirmLabel="Delete on remote" typed={delRemote.name} onconfirm={rmRemoteTag} oncancel={() => (delRemote = null)}>This removes the tag <b>{delRemote.name}</b> from <b>origin</b> on GitHub. Anyone who has already fetched it keeps their copy, and releases that use it may break. Your local tag is <b>not</b> deleted. This cannot be undone from this app.</ConfirmDialog>{/if}
{#if delTag}<ConfirmDialog title="Delete local tag {delTag.name}?" confirmLabel="Delete tag" onconfirm={rmTag} oncancel={() => (delTag = null)}>Removes the tag from this computer only. A published copy on GitHub is not touched.</ConfirmDialog>{/if}

<style>
  .wrap { padding: 0 20px 14px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; } .bar { background: var(--bg-panel); border: 1px solid var(--border); border-radius: 8px; padding: 6px 10px 0; } .bar .btn { margin-bottom: 6px; }
  .cols { display: grid; grid-template-columns: minmax(340px, 36%) 1fr; gap: 12px; flex: 1; min-height: 0; } .left, .right { display: flex; flex-direction: column; min-height: 0; overflow: hidden; } .ph { padding: 10px 12px; } .cyan { color: #4db3ff; }
  .rel { display: flex; gap: 10px; align-items: center; width: 100%; background: none; border: 1px solid transparent; border-bottom-color: var(--border); padding: 12px; text-align: left; } .rel:hover { background: var(--bg-hover); } .rel.on { background: var(--bg-selected); border-color: var(--border-selected); }
  .rail { width: 12px; align-self: stretch; display: grid; place-items: center; border-left: 2px solid #2a4566; } .node { width: 12px; height: 12px; border-radius: 50%; border: 2px solid #8fb4d8; background: var(--bg-panel); margin-left: -2px; } .node.filled { background: var(--primary); border-color: #fff; }
  .rh { padding: 16px; } .info { padding: 8px 16px 12px; gap: 22px; flex-wrap: wrap; } .pane { padding: 12px 14px; overflow: auto; flex: 1; min-height: 0; } .two { display: grid; grid-template-columns: 1.6fr 1fr; gap: 12px; }
  .panel2 { border: 1px solid var(--border); border-radius: 8px; background: #0a1522; } .notes { margin: 0; padding: 12px; white-space: pre-wrap; font: 14px/1.5 var(--font-ui); max-height: 340px; overflow: auto; } .kv { display: grid; grid-template-columns: 100px 1fr; gap: 8px 10px; padding: 12px; }
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; } .pad { padding: 14px 16px; } .tbl { overflow: hidden; } .th { padding: 8px 14px; color: var(--text-muted); border-bottom: 1px solid var(--border); } .tr { padding: 9px 14px; border-bottom: 1px solid var(--border); }
</style>
