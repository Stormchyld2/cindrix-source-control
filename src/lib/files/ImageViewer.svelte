<script lang="ts">
  import { ZoomIn, ZoomOut, Maximize, RotateCcw } from '@lucide/svelte';
  import { api } from '../api';
  import type { Doc } from '../stores/files.svelte';
  let { doc }: { doc: Doc } = $props();
  let url = $state(''); let err = $state(''); let zoom = $state(1); let fit = $state(true); let dim = $state(''); let size = $state(0);
  const mime = (p: string) => ({ png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', bmp: 'image/bmp', svg: 'image/svg+xml', ico: 'image/x-icon', avif: 'image/avif' })[p.split('.').pop()!.toLowerCase()] ?? 'application/octet-stream';
  $effect(() => { const d = doc; url = ''; err = ''; api.fs.readImage(d.repo, d.path).then((r) => { if (r.too_large) err = 'This image is larger than 25 MB and is not previewed.'; else { size = r.size; url = `data:${mime(d.path)};base64,${r.base64}`; } }).catch((e) => (err = e.message)); });
  const z = (f: number) => { fit = false; zoom = Math.min(16, Math.max(0.05, zoom * f)); };
</script>
<div class="iv">
  <div class="tb" role="toolbar" aria-label="Image tools">
    <button class="btn small icon" aria-label="Zoom out" title="Zoom out" onclick={() => z(0.8)}><ZoomOut size={16} /></button>
    <span class="muted">{fit ? 'Fit' : Math.round(zoom * 100) + '%'}</span>
    <button class="btn small icon" aria-label="Zoom in" title="Zoom in" onclick={() => z(1.25)}><ZoomIn size={16} /></button>
    <button class="btn small icon" aria-label="Fit to window" title="Fit to window" onclick={() => (fit = true)}><Maximize size={16} /></button>
    <button class="btn small icon" aria-label="Actual size" title="Actual size (100%)" onclick={() => { fit = false; zoom = 1; }}><RotateCcw size={16} /></button>
    <span class="grow"></span><span class="muted">{dim}{dim ? ' · ' : ''}{(size / 1024).toFixed(1)} KB</span>
  </div>
  <div class="vp">{#if err}<div class="empty">{err}</div>{:else if url}<img src={url} alt={doc.path} class:fit style:zoom={fit ? undefined : zoom} onload={(e) => { const i = e.currentTarget as HTMLImageElement; dim = `${i.naturalWidth} × ${i.naturalHeight}`; }} />{:else}<div class="empty">Loading…</div>{/if}</div>
</div>
<style>
  .iv { flex: 1; display: flex; flex-direction: column; min-width: 0; } .tb { display: flex; gap: 6px; align-items: center; padding: 6px 10px; border-bottom: 1px solid var(--border); }
  .vp { flex: 1; overflow: auto; display: grid; place-items: center; background: repeating-conic-gradient(#0d1b2b 0% 25%, #0a1522 0% 50%) 50% / 20px 20px; } img.fit { max-width: 100%; max-height: 100%; object-fit: contain; } .empty { color: var(--text-dim, #9fb1c3); }
</style>
