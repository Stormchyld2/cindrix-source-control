<script lang="ts">
  import { Search, Plus, Check, FolderOpen, TriangleAlert } from '@lucide/svelte';
  import Dialog from './Dialog.svelte';
  import { app } from '../stores/app.svelte';
  let { onclose }: { onclose: () => void } = $props();
  let q = $state('');
  const list = $derived(app.mappings.filter((m) => !q.trim() || `${m.display_name} ${m.local_path} ${m.branch ?? ''}`.toLowerCase().includes(q.trim().toLowerCase())));
  const wsStatus = (m: (typeof app.mappings)[number]) => (!m.exists ? 'Folder missing' : !m.is_repo ? 'Not a Git repository' : m.clean === undefined ? 'Status unknown' : m.clean ? 'Clean' : `${m.changes ?? '?'} uncommitted change${m.changes === 1 ? '' : 's'}`);
  async function pick(id: string) { if (await app.setActive(id)) onclose(); }
  function add() { onclose(); app.go('repositories'); }
</script>
<Dialog title="Switch Workspace" {onclose} width={640}>
  <div class="search"><Search size={16} /><input type="search" placeholder="Search workspaces by name, folder or branch" bind:value={q} aria-label="Search workspaces" /></div>
  <p class="muted note">Switching only changes which repository is shown. Uncommitted and unpublished work in every workspace stays exactly as it is.</p>
  {#if app.mappings.length === 0}
    <div class="empty"><FolderOpen size={32} /><b>No workspaces yet</b><span>Add a repository to create your first workspace.</span></div>
  {:else if list.length === 0}
    <div class="empty"><span>No workspace matches “{q}”.</span></div>
  {:else}
    <ul class="list" role="listbox" aria-label="Workspaces">
      {#each list as m (m.id)}
        <li>
          <button class="item" class:active={m.id === app.activeId} role="option" aria-selected={m.id === app.activeId} onclick={() => pick(m.id)}>
            <div class="top"><b class="ellipsis">{m.display_name}</b>{#if m.id === app.activeId}<span class="badge ok"><Check size={12} /> Active</span>{/if}</div>
            <div class="path ellipsis selectable" title={m.local_path}>{m.local_path}</div>
            <div class="meta">
              <span>Branch: <b>{m.branch ?? (m.detached ? 'detached HEAD' : '—')}</b></span>
              <span class:warn={m.clean === false || !m.exists || !m.is_repo}>{#if !m.exists || !m.is_repo}<TriangleAlert size={12} /> {/if}{wsStatus(m)}</span>
            </div>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={add}><Plus size={16} /> Add workspace</button>
    <button class="btn primary" onclick={onclose}>Cancel</button>
  {/snippet}
</Dialog>
<style>
  .search { display: flex; align-items: center; gap: 8px; background: var(--bg-input, #0b1624); border: 1px solid var(--border-strong); border-radius: 8px; padding: 0 10px; }
  .search input { flex: 1; background: none; border: none; height: 38px; color: var(--text); outline: none; }
  .note { font-size: 13px; margin: 0; }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; max-height: 46vh; overflow: auto; }
  .item { width: 100%; text-align: left; background: var(--bg-raised); border: 1px solid var(--border); border-radius: 10px; padding: 10px 12px; display: flex; flex-direction: column; gap: 4px; color: var(--text); }
  .item:hover { background: var(--bg-hover); } .item.active { border-color: #1d7fd0; background: var(--bg-nav-active); }
  .top { display: flex; justify-content: space-between; gap: 8px; align-items: center; font-size: 15px; }
  .path { font-size: 12.5px; color: var(--text-dim, #9fb1c3); } .meta { display: flex; gap: 18px; font-size: 13px; flex-wrap: wrap; } .meta .warn { color: var(--warn, #e6b450); }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 24px; color: var(--text-dim, #9fb1c3); }
</style>
