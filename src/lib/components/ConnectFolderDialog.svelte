<script lang="ts">
  import Dialog from './Dialog.svelte';
  import PathField from './PathField.svelte';
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  let { onclose }: { onclose: () => void } = $props();
  let path = $state(''); let branch = $state(app.prefs?.default_branch_name ?? 'main');
  let check = $state<{ valid: boolean; exists: boolean; is_dir: boolean; is_repo: boolean; empty: boolean; parent_exists: boolean } | null>(null);
  async function open() { const r = await app.run('Opening repository', () => api.mapping.openLocal(path.trim()), { success: 'Repository added.' }); if (r) { onclose(); await app.setActive(r.mapping.id); } }
  async function init() { const r = await app.run('Initializing repository', () => api.mapping.init(path.trim(), branch), { success: 'Initialized a new local repository. Nothing was published.' }); if (r) { onclose(); await app.setActive(r.mapping.id); } }
</script>
<Dialog title="Connect Local Folder" {onclose}>
  <PathField bind:value={path} label="Folder" pickTitle="Choose a project folder" oncheck={(r) => (check = r)} />
  {#if check?.valid && check.exists && check.is_repo}<div class="banner ok">This folder is already a Git repository. It will be added to your list; no files are changed.</div>
  {:else if check?.valid && check.exists && check.is_dir}<div class="banner info">This folder is not a Git repository yet. You can initialize one here; existing files are left untouched and nothing is committed or published.</div>
    <div><label class="label" for="ib">Initial branch name</label><input id="ib" class="field" bind:value={branch} /></div>
  {:else if check?.valid && !check.exists}<div class="banner info">The folder does not exist. A new repository can be initialized in a new folder.</div><div><label class="label" for="ib2">Initial branch name</label><input id="ib2" class="field" bind:value={branch} /></div>{/if}
  {#snippet footer()}
    <button class="btn" onclick={onclose}>Cancel</button>
    {#if check?.is_repo}<button class="btn primary" onclick={open}>Add repository</button>
    {:else}<button class="btn primary" disabled={!check?.valid || !check.parent_exists && !check.exists} onclick={init}>Initialize repository</button>{/if}
  {/snippet}
</Dialog>
