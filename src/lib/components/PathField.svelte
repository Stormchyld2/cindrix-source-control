<script lang="ts">
  import { Folder } from '@lucide/svelte';
  import { runtime } from '../host/runtime';
  import { api } from '../api';
  let { value = $bindable(''), label = 'Local folder', pickTitle = 'Choose a folder', requireEmpty = false, oncheck }: { value: string; label?: string; pickTitle?: string; requireEmpty?: boolean; oncheck?: (r: Awaited<ReturnType<typeof api.app.checkPath>> | null) => void } = $props();
  let res = $state<Awaited<ReturnType<typeof api.app.checkPath>> | null>(null);
  let timer: ReturnType<typeof setTimeout>;
  $effect(() => { const v = value; clearTimeout(timer); if (!v.trim()) { res = null; oncheck?.(null); return; } timer = setTimeout(async () => { try { res = await api.app.checkPath(v.trim()); } catch { res = null; } oncheck?.(res); }, 250); });
  async function pick() { const p = await runtime().host.pick({ title: pickTitle, directory: true, defaultPath: value || undefined }); if (p) value = p; }
  const problem = $derived(!res ? '' : !res.valid ? (res.reason ?? 'Invalid path') : requireEmpty && res.exists && !res.is_dir ? 'That path is a file.' : requireEmpty && res.exists && !res.empty ? 'That folder is not empty. Choose an empty folder; existing files are never overwritten.' : !res.parent_exists ? 'The parent folder does not exist.' : '');
</script>
<div>
  <label class="label" for="pf">{label}</label>
  <div class="row"><input id="pf" class="field mono" bind:value placeholder="D:\Cindrix\MyRepo" spellcheck="false" autocomplete="off" aria-invalid={!!problem} /><button class="btn" onclick={pick} type="button"><Folder size={16} /> Browse…</button></div>
  {#if problem}<div class="danger" style="font-size:13px;margin-top:4px" role="alert">{problem}</div>
  {:else if res?.valid && res.exists && res.empty}<div class="ok" style="font-size:13px;margin-top:4px">Empty folder — ready.</div>
  {:else if res?.valid && !res.exists && res.parent_exists}<div class="muted" style="font-size:13px;margin-top:4px">Folder will be created.</div>{/if}
</div>
