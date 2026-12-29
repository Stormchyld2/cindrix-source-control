<script lang="ts">
  import { Folder, FolderGit2, Copy } from '@lucide/svelte';
  import GhIcon from './Github.svelte';
  import Dialog from './Dialog.svelte';
  import PathField from './PathField.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  let { onclose }: { onclose: () => void } = $props();
  type Mode = 'local' | 'github' | 'both' | 'template';
  let mode = $state<Mode>('both'); let name = $state(''); let desc = $state(''); let isPrivate = $state(true); let org = $state(''); let tpl = $state('');
  let parent = $state(app.prefs?.workspace_location ?? ''); let confirmPublic = $state(false);
  let readme = $state(true); let gitignore = $state('none'); let license = $state('none'); let branch = $state(app.prefs?.default_branch_name ?? 'main'); let publish = $state(false);
  let steps = $state<string[] | null>(null); let result = $state<Awaited<ReturnType<typeof api.mapping.createRepository>> | null>(null); let failure = $state('');
  const connected = $derived(app.gh?.connected);
  const needsGh = $derived(mode !== 'local'); const needsLocal = $derived(mode === 'local' || mode === 'both');
  const templates = $derived((app.remoteList?.repos ?? []).filter((r) => r.is_template));
  const validName = $derived(/^[A-Za-z0-9._-]{1,100}$/.test(name) && !name.startsWith('.') && !name.endsWith('.git'));
  const sep = $derived(/^[A-Za-z]:|\\/.test(parent) ? '\\' : '/');
  const dest = $derived(needsLocal && parent && name ? `${parent.replace(/[\\/]+$/, '')}${sep}${name}` : '');
  const canGo = $derived(validName && (!needsGh || connected) && (!needsLocal || !!parent) && (isPrivate || mode === 'local' || confirmPublic) && (mode !== 'template' || !!tpl) && /^[^\s~^:?*\[\\]+$/.test(branch || 'x'));
  const MODES: { id: Mode; title: string; sub: string; icon: any }[] = [
    { id: 'both', title: 'Local + GitHub', sub: 'New folder on this computer linked to a new GitHub repository', icon: FolderGit2 },
    { id: 'local', title: 'Local only', sub: 'A repository on this computer. No account or internet needed', icon: Folder },
    { id: 'github', title: 'GitHub only', sub: 'Create it on GitHub; clone it later', icon: GhIcon },
    { id: 'template', title: 'From a template', sub: 'Generate from one of your template repositories', icon: Copy },
  ];
  async function go() {
    failure = ''; const [to, tn] = mode === 'template' ? tpl.split('/') : [undefined, undefined];
    const label = mode === 'local' ? `Creating ${name} locally` : `Creating ${name}`;
    try {
      const r = await app.run(label, () => api.mapping.createRepository({ mode, name, description: desc, private: isPrivate, org: org || undefined, template_owner: to, template_name: tn, parent_path: needsLocal ? parent : undefined, readme, gitignore, license: mode === 'github' ? license : undefined, branch: needsLocal ? branch : undefined, publish: mode === 'both' && publish }), { refresh: true, success: () => `Created ${name}.` });
      if (!r) { failure = 'The repository could not be created. The message above says why; nothing else was changed.'; return; }
      result = r; steps = r.steps;
      if (mode !== 'local') app.remoteList = await api.github.repos(true).catch(() => app.remoteList);
      if (r.mapping) await app.setActive(r.mapping.mapping.id);
    } catch (e) { failure = String(e); }
  }
</script>
<Dialog title="Create Repository" onclose={onclose} width={680}>
  {#if steps}
    <div class="banner ok"><b>Done.</b></div>
    <ul class="steps">{#each steps as s}<li class="selectable">{s}</li>{/each}</ul>
    {#if result?.publish_error}<div class="banner warn">Publishing did not complete. Your local commit is safe; use Push when ready.</div>{/if}
  {:else}
    <div class="modes" role="radiogroup" aria-label="What to create">
      {#each MODES as m}<button class="mode" class:active={mode === m.id} role="radio" aria-checked={mode === m.id} onclick={() => (mode = m.id)}><m.icon size={22} /><b>{m.title}</b><span class="muted">{m.sub}</span></button>{/each}
    </div>
    {#if needsGh && !connected}<div class="banner warn">GitHub is not connected, so this option is unavailable. Connect in Settings > GitHub, or choose <b>Local only</b>.</div>{/if}
    {#if mode === 'template'}
      <div><label class="label" for="tp">Template</label><select id="tp" class="field" bind:value={tpl}><option value="">Choose an authorized template…</option>{#each templates as t}<option value={t.full_name}>{t.full_name}</option>{/each}</select>
        {#if templates.length === 0}<div class="muted" style="font-size:13px;margin-top:4px">No template repositories found in your list.</div>{/if}</div>
    {/if}
    <div><label class="label" for="rn">Repository name</label><input id="rn" class="field" bind:value={name} spellcheck="false" aria-invalid={!!name && !validName} />{#if name && !validName}<div class="danger" style="font-size:13px">Use letters, numbers, dots, dashes and underscores (not starting with a dot).</div>{/if}</div>
    <div><label class="label" for="rd">Description (optional)</label><input id="rd" class="field" bind:value={desc} /></div>
    {#if needsGh}
      <div class="row"><div class="grow"><label class="label" for="ro">Owner</label><input id="ro" class="field" bind:value={org} placeholder="{app.gh?.account?.login ?? 'you'} (personal account)" /></div>
        <div><span class="label">Visibility</span><div class="seg" role="group" aria-label="Visibility"><button class:active={isPrivate} onclick={() => { isPrivate = true; confirmPublic = false; }}>Private</button><button class:active={!isPrivate} onclick={() => (isPrivate = false)}>Public</button></div></div></div>
      {#if !isPrivate}<label class="banner warn row"><input type="checkbox" bind:checked={confirmPublic} /> <span>I understand a public repository is visible to everyone on the internet.</span></label>{/if}
    {/if}
    {#if needsLocal}
      <PathField bind:value={parent} label="Parent folder (the repository gets its own folder inside)" pickTitle="Choose where the local folder goes" />{#if dest}<div class="muted mono" style="font-size:13px">{dest}</div>{/if}
      <div class="row"><div class="grow"><label class="label" for="rb">Default branch name</label><input id="rb" class="field" bind:value={branch} spellcheck="false" /></div></div>
    {/if}
    {#if mode !== 'template'}
      <div class="row" style="flex-wrap:wrap;gap:16px"><label class="row"><input type="checkbox" bind:checked={readme} /> Add a README</label>
        <label class="row">.gitignore <select class="field" style="width:auto" bind:value={gitignore} aria-label=".gitignore template"><option value="none">None</option><option>Node</option><option>Rust</option><option>Python</option><option>Windows</option><option>Visual Studio</option></select></label>
        {#if mode === 'github'}<label class="row">License <select class="field" style="width:auto" bind:value={license} aria-label="License"><option value="none">None</option><option value="mit">MIT</option><option value="apache-2.0">Apache 2.0</option><option value="gpl-3.0">GPL 3.0</option></select></label>{/if}</div>
    {/if}
    {#if mode === 'both'}<label class="row"><input type="checkbox" bind:checked={publish} /> Publish the first commit to GitHub when created <span class="faint">(off: nothing is pushed until you press Push)</span></label>{/if}
    <div class="muted" style="font-size:13px">{#if mode === 'local'}Nothing leaves this computer.{:else if mode === 'both'}The GitHub repository is created empty and linked as <span class="mono">origin</span>; your local folder keeps the only history.{:else if mode === 'github'}Only the GitHub repository is created. Use Clone to get a local copy.{:else}After it is generated, use Clone to bring it to this computer.{/if}</div>
    {#if failure}<div class="banner danger" role="alert">{failure}</div>{/if}
  {/if}
  {#snippet footer()}{#if steps}<button class="btn primary" onclick={onclose}>Close</button>{:else}<button class="btn" onclick={onclose}>Cancel</button><button class="btn primary" disabled={!canGo} onclick={go}>{mode === 'local' ? 'Create locally' : mode === 'github' ? 'Create on GitHub' : mode === 'template' ? 'Generate from template' : 'Create'}</button>{/if}{/snippet}
</Dialog>
<style>
  .modes { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .mode { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; text-align: left; padding: 10px 12px; border: 1px solid var(--border); border-radius: 10px; background: var(--bg-raised); color: var(--text); }
  .mode.active { border-color: #1d7fd0; background: var(--bg-nav-active); } .mode span { font-size: 12.5px; }
  .steps { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; }
</style>
