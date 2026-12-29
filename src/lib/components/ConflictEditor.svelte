<script lang="ts">
  import { app } from '../stores/app.svelte';
  import { api } from '../api';
  import type { ConflictFile } from '../types';
  let { repo, file, onresolved }: { repo: string; file: string; onresolved: () => void } = $props();
  let cf = $state<ConflictFile | null>(null); let text = $state(''); let err = $state('');
  $effect(() => { const f = file; cf = null; err = ''; api.repo.conflictFile(repo, f).then((c) => { cf = c; text = c.working.replace(/\r\n/g, '\n'); }).catch((e) => (err = e.message ?? 'Could not load the conflicted file')); });
  const markers = $derived(text.split('\n').filter((l) => /^(<{7}|>{7}|={7}$)/.test(l)).length);
  const nl = (s: string | null) => (s ?? '').replace(/\r\n/g, '\n');
  const ours = () => (text = nl(cf!.ours)); const theirs = () => (text = nl(cf!.theirs)); const base = () => (text = nl(cf!.base));
  const both = () => (text = nl(cf!.ours).replace(/\n?$/, '\n') + nl(cf!.theirs));
  const reset = () => (text = cf!.working.replace(/\r\n/g, '\n'));
  async function save() { const r = await app.run('Saving resolution', () => api.repo.resolveContent(repo, file, text), { success: `${file} marked resolved and staged.` }); if (r) onresolved(); }
  async function side(s: 'ours' | 'theirs') { const r = await app.run('Resolving', () => api.repo.resolveSide(repo, file, s), { success: `${file}: kept ${s === 'ours' ? 'your branch' : 'incoming'} version.` }); if (r) onresolved(); }
</script>
{#if err}<div class="banner danger" role="alert">{err}</div>
{:else if !cf}<div class="empty">Loading conflict…</div>
{:else if cf.binary}
  <div class="col" style="padding:16px">
    <div class="banner warn"><b>Binary conflict.</b> This file cannot be merged line by line. Choose which complete version to keep; the other is discarded from the result (it stays in history).</div>
    <div class="row"><button class="btn" onclick={() => side('ours')}>Keep mine (current branch)</button><button class="btn" onclick={() => side('theirs')}>Keep theirs (incoming)</button></div>
  </div>
{:else}
  <div class="ce">
    <div class="three">
      <div class="pane"><div class="ph">Base <span class="faint">(common ancestor)</span></div><pre class="selectable">{cf.base ?? '(file did not exist)'}</pre></div>
      <div class="pane"><div class="ph">Ours <span class="faint">(current branch)</span></div><pre class="selectable">{cf.ours ?? '(deleted on this side)'}</pre></div>
      <div class="pane"><div class="ph">Theirs <span class="faint">(incoming)</span></div><pre class="selectable">{cf.theirs ?? '(deleted on that side)'}</pre></div>
    </div>
    <div class="res">
      <div class="row ph"><b>Resolved result</b> <span class="grow"></span>
        <button class="btn small" onclick={ours}>Use ours</button><button class="btn small" onclick={theirs}>Use theirs</button><button class="btn small" onclick={both}>Use both</button><button class="btn small" onclick={base} disabled={cf.base === null}>Use base</button><button class="btn small ghost" onclick={reset}>Reset</button></div>
      <textarea class="field mono" bind:value={text} spellcheck="false" aria-label="Resolved result"></textarea>
      <div class="row"><span class:danger={markers > 0} class:ok={markers === 0}>{markers > 0 ? `${markers} conflict marker line${markers > 1 ? 's' : ''} remain` : 'No conflict markers remain'}</span>
        <span class="grow"></span><span class="faint">Line endings ({cf.eol === '\r\n' ? 'CRLF' : 'LF'}) are preserved on save.</span>
        <button class="btn primary" disabled={markers > 0} onclick={save}>Mark resolved</button></div>
    </div>
  </div>
{/if}
<style>
  .ce { display: flex; flex-direction: column; gap: 10px; padding: 10px; min-height: 0; flex: 1; }
  .three { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; max-height: 38%; min-height: 120px; }
  .pane { border: 1px solid var(--border); border-radius: 8px; overflow: hidden; display: flex; flex-direction: column; min-width: 0; } .ph { padding: 6px 10px; background: var(--bg-raised); font-size: 13px; }
  pre { margin: 0; padding: 8px 10px; overflow: auto; font: 12.5px/1.45 var(--font-mono); flex: 1; white-space: pre; }
  .res { display: flex; flex-direction: column; gap: 8px; flex: 1; min-height: 160px; } .res textarea { flex: 1; resize: none; font-size: 13px; white-space: pre; overflow: auto; }
</style>
