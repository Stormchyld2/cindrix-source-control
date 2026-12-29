<script lang="ts">
  import { api } from '../api';
  import { app } from '../stores/app.svelte';
  import { files } from '../stores/files.svelte';
  import type { CommitSummary } from '../types';
  import Dialog from '../components/Dialog.svelte';
  let { path, onclose }: { path: string; onclose: () => void } = $props();
  let commits = $state<CommitSummary[]>([]); let sel = $state<CommitSummary | null>(null); let text = $state<string | null>(null); let note = $state(''); let err = $state(''); let loading = $state(true);
  $effect(() => { const repo = app.activeId; if (!repo) return; api.repo.fileHistory(repo, path).then((r) => { commits = r.commits; if (r.commits[0]) void pick(r.commits[0]); }).catch((e) => (err = e.message)).finally(() => (loading = false)); });
  async function pick(c: CommitSummary) { sel = c; text = null; note = ''; try { const r = await api.repo.fileContent(app.activeId!, path, c.sha); text = r.binary ? null : r.text; note = r.binary ? 'Binary file: no text preview.' : r.truncated ? 'Preview truncated.' : ''; } catch (e) { note = (e as Error).message; } }
  async function restore() { if (text == null) return; const d = await files.open(path); if (d) { const m = (await import('../stores/files.svelte')).modelOf(d.key); m?.setValue(text); app.toast('info', `Loaded the ${sel!.short} version of ${path} into the editor`, 'Nothing is saved until you press Save. Undo (Ctrl+Z) returns to your previous text.'); } onclose(); }
</script>
<Dialog title="History of {path}" {onclose} width={920}>
  {#if err}<div class="errl">{err}</div>{:else if loading}<div class="muted">Loading…</div>{:else if !commits.length}<div class="muted">This file has no commits yet.</div>{:else}
  <div class="g"><div class="l" role="listbox" aria-label="Commits touching this file">{#each commits as c (c.sha)}<button class="c" class:on={sel?.sha === c.sha} role="option" aria-selected={sel?.sha === c.sha} onclick={() => pick(c)}><b>{c.subject}</b><span class="muted">{c.short} · {c.author} · {c.date_iso.slice(0, 10)}</span></button>{/each}</div>
    <div class="r"><pre class="selectable">{text ?? note ?? ''}</pre>{#if note && text != null}<div class="muted">{note}</div>{/if}</div></div>{/if}
  {#snippet footer()}<button class="btn" onclick={onclose}>Close</button><button class="btn primary" disabled={text == null} onclick={restore} title="Puts this version in the editor without saving">Load this version into the editor</button>{/snippet}
</Dialog>
<style>
  .g { display: grid; grid-template-columns: 300px 1fr; gap: 10px; height: 420px; } .l { overflow: auto; border: 1px solid var(--border); border-radius: 6px; } .c { display: flex; flex-direction: column; gap: 2px; width: 100%; text-align: left; background: none; border: none; border-bottom: 1px solid var(--border); color: inherit; padding: 8px 10px; } .c:hover, .c.on { background: var(--bg-hover); }
  .r { overflow: auto; border: 1px solid var(--border); border-radius: 6px; padding: 8px; } pre { margin: 0; font-family: Consolas, monospace; font-size: 13px; white-space: pre; } .errl { color: var(--danger, #e0626b); }
</style>
