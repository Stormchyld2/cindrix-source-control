<script lang="ts">
  import Dialog from './Dialog.svelte';
  import PathField from './PathField.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  let { onclose }: { onclose: () => void } = $props();
  let mode = $state<'new' | 'template'>('new'); let name = $state(''); let desc = $state(''); let isPrivate = $state(true); let org = $state(''); let tpl = $state('');
  let link = $state(true); let path = $state(app.prefs?.workspace_location ?? ''); let confirmPublic = $state(false);
  const connected = $derived(app.gh?.connected);
  const templates = $derived((app.remoteList?.repos ?? []).filter((r) => r.is_template));
  const validName = $derived(/^[A-Za-z0-9._-]{1,100}$/.test(name));
  const full = $derived(link && path ? `${path.replace(/[\\/]+$/, '')}${/^[A-Za-z]:|\\/.test(path) ? '\\' : '/'}${name}` : '');
  async function go() {
    const [to, tn] = mode === 'template' ? tpl.split('/') : [undefined, undefined];
    const r = await app.run(`Creating ${name} on GitHub`, () => api.mapping.createRemote({ name, description: desc, private: isPrivate, org: org || undefined, template_owner: to, template_name: tn, local_path: link && mode === 'new' ? full : undefined }),
      { success: (x) => x.note ?? `Created ${x.repo.full_name}. Clone it to work locally.` });
    if (r) { onclose(); app.remoteList = await api.github.repos(true).catch(() => app.remoteList); if (r.mapping) await app.setActive(r.mapping.mapping.id); }
  }
</script>
<Dialog title="Create Repository" {onclose} width={620}>
  {#if !connected}<div class="banner warn">GitHub is not connected, so a remote repository cannot be created. Connect in Settings > GitHub, or use <b>Connect Local Folder</b> to initialize a local-only repository.</div>{/if}
  <div class="seg" role="group"><button class:active={mode === 'new'} onclick={() => (mode = 'new')}>New repository</button><button class:active={mode === 'template'} onclick={() => (mode = 'template')}>From template</button></div>
  {#if mode === 'template'}
    <div><label class="label" for="tp">Template</label><select id="tp" class="field" bind:value={tpl}><option value="">Choose an authorized template…</option>{#each templates as t}<option value={t.full_name}>{t.full_name}</option>{/each}</select>
      {#if templates.length === 0}<div class="muted" style="font-size:13px;margin-top:4px">No template repositories found in your list.</div>{/if}</div>
  {/if}
  <div><label class="label" for="rn">Repository name</label><input id="rn" class="field" bind:value={name} spellcheck="false" aria-invalid={!!name && !validName} />{#if name && !validName}<div class="danger" style="font-size:13px">Use letters, numbers, dots, dashes and underscores.</div>{/if}</div>
  <div><label class="label" for="rd">Description (optional)</label><input id="rd" class="field" bind:value={desc} /></div>
  <div class="row"><div class="grow"><label class="label" for="ro">Owner</label><input id="ro" class="field" bind:value={org} placeholder="{app.gh?.account?.login ?? 'you'} (personal account)" /></div>
    <div><span class="label">Visibility</span><div class="seg" role="group"><button class:active={isPrivate} onclick={() => { isPrivate = true; confirmPublic = false; }}>Private</button><button class:active={!isPrivate} onclick={() => (isPrivate = false)}>Public</button></div></div></div>
  {#if !isPrivate}<label class="banner warn row"><input type="checkbox" bind:checked={confirmPublic} /> <span>I understand a public repository is visible to everyone on the internet.</span></label>{/if}
  {#if mode === 'new'}<label class="row"><input type="checkbox" bind:checked={link} /> Also create a local folder linked to it</label>{:else}<div class="muted" style="font-size:13px">After the repository is generated, use Clone Repository to bring it to this computer.</div>{/if}
  {#if link && mode === 'new'}<PathField bind:value={path} label="Parent folder for the local copy" pickTitle="Choose where the local folder goes" />{#if full}<div class="muted mono" style="font-size:13px">{full}</div>{/if}
    <div class="muted" style="font-size:13px">The local folder is initialized and linked as <span class="mono">origin</span>. Nothing is pushed until you press Push.</div>{/if}
  {#snippet footer()}<button class="btn" onclick={onclose}>Cancel</button><button class="btn primary" disabled={!connected || !validName || (!isPrivate && !confirmPublic) || (mode === 'template' && !tpl) || (link && mode === 'new' && !path)} onclick={go}>Create</button>{/snippet}
</Dialog>
