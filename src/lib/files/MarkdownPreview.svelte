<script lang="ts">
  import MarkdownIt from 'markdown-it';
  import taskLists from 'markdown-it-task-lists';
  import anchor from 'markdown-it-anchor';
  import DOMPurify from 'dompurify';
  import { api } from '../api';
  import { runtime } from '../host/runtime';
  import { app } from '../stores/app.svelte';
  let { text, path, onlink, scrollRatio = 0, onscroll }: { text: string; path: string; onlink: (target: string) => void; scrollRatio?: number; onscroll?: (r: number) => void } = $props();
  const md = new MarkdownIt({ html: true, linkify: true, typographer: false }).use(taskLists, { enabled: false }).use(anchor, { slugify: (t: string) => t.trim().toLowerCase().replace(/[^\w\- ]+/g, '').replace(/\s/g, '-') });
  let el: HTMLDivElement; let html = $state('');
  const dirOf = (p: string) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
  function resolve(base: string, rel: string) { const parts = (rel.startsWith('/') ? [] : base ? base.split('/') : []); for (const s of rel.split('/')) { if (s === '..') parts.pop(); else if (s && s !== '.') parts.push(s); } return parts.join('/'); }
  const mime = (p: string) => ({ png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml', bmp: 'image/bmp' })[p.split('.').pop()!.toLowerCase()] ?? 'application/octet-stream';
  let timer: ReturnType<typeof setTimeout>;
  $effect(() => { const t = text, p = path; clearTimeout(timer); timer = setTimeout(() => { html = DOMPurify.sanitize(md.render(t), { USE_PROFILES: { html: true }, ADD_ATTR: ['data-src'], FORBID_TAGS: ['style', 'form', 'iframe', 'object', 'embed'] }); void p; void fixImages(); }, 120); });
  async function fixImages() {
    await Promise.resolve(); if (!el) return; const repo = app.activeId; if (!repo) return;
    for (const img of Array.from(el.querySelectorAll('img'))) {
      const src = img.getAttribute('src') ?? ''; if (/^(https?:|data:)/i.test(src)) { if (/^https?:/i.test(src)) { img.removeAttribute('src'); img.setAttribute('alt', `[remote image not loaded offline: ${img.alt || src}]`); } continue; }
      const rel = resolve(dirOf(path), decodeURIComponent(src.split('#')[0]));
      try { const r = await api.fs.readImage(repo, rel); if (r.base64) img.src = `data:${mime(rel)};base64,${r.base64}`; else img.alt = `[image too large: ${rel}]`; } catch { img.removeAttribute('src'); img.alt = `[missing image: ${rel}]`; }
    }
  }
  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a'); if (!a) return; const href = a.getAttribute('href') ?? ''; e.preventDefault();
    if (href.startsWith('#')) { const id = decodeURIComponent(href.slice(1)); el.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView(); return; }
    if (/^https?:/i.test(href)) { void runtime().host.openUrl(href); return; }
    onlink(resolve(dirOf(path), decodeURIComponent(href.split('#')[0])));
  }
  $effect(() => { const r = scrollRatio; if (el && Math.abs(el.scrollTop / Math.max(1, el.scrollHeight - el.clientHeight) - r) > 0.02) el.scrollTop = r * (el.scrollHeight - el.clientHeight); });
</script>
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="md selectable" bind:this={el} onclick={click} onscroll={() => onscroll?.(el.scrollTop / Math.max(1, el.scrollHeight - el.clientHeight))} aria-label="Markdown preview">{@html html}</div>
<style>
  .md { flex: 1; overflow: auto; padding: 18px 26px; line-height: 1.6; min-width: 0; background: var(--bg, #0a1522); }
  .md :global(h1), .md :global(h2) { border-bottom: 1px solid var(--border); padding-bottom: 4px; } .md :global(img) { max-width: 100%; } .md :global(pre) { background: #07101b; padding: 12px; border-radius: 6px; overflow: auto; } .md :global(code) { font-family: Consolas, monospace; font-size: 13px; }
  .md :global(table) { border-collapse: collapse; } .md :global(th), .md :global(td) { border: 1px solid var(--border); padding: 5px 10px; } .md :global(blockquote) { border-left: 3px solid #1d7fd0; margin-left: 0; padding-left: 12px; color: var(--text-dim, #9fb1c3); } .md :global(a) { color: var(--primary-hover, #4db3ff); }
  .md :global(.task-list-item) { list-style: none; margin-left: -20px; }
</style>
