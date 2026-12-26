<script lang="ts">
  import type { FileDiff, DiffLine } from '../types';
  interface Props {
    diff: FileDiff; mode?: 'side-by-side' | 'unified'; selectable?: boolean; unstage?: boolean;
    onhunk?: (hunk: number, lines: number[]) => void; focusHunk?: number;
  }
  let { diff, mode = 'side-by-side', selectable = false, unstage = false, onhunk, focusHunk = -1 }: Props = $props();

  type Cell = { line: DiffLine; idx: number } | null;
  interface Row { l: Cell; r: Cell; ctx?: boolean }
  function rows(lines: DiffLine[]): Row[] {
    const out: Row[] = []; let dels: Cell[] = []; let adds: Cell[] = [];
    const flush = () => { const n = Math.max(dels.length, adds.length); for (let i = 0; i < n; i++) out.push({ l: dels[i] ?? null, r: adds[i] ?? null }); dels = []; adds = []; };
    lines.forEach((line, idx) => {
      if (line.kind === 'del') dels.push({ line, idx });
      else if (line.kind === 'add') adds.push({ line, idx });
      else if (line.kind === 'no_newline') { /* shown as a note on the previous row */ }
      else { flush(); out.push({ l: { line, idx }, r: { line, idx }, ctx: true }); }
    });
    flush(); return out;
  }
  let sel = $state<Record<number, number[]>>({});
  const toggle = (h: number, i: number) => { const s = new Set(sel[h] ?? []); s.has(i) ? s.delete(i) : s.add(i); sel[h] = [...s]; };
  const isSel = (h: number, i: number) => (sel[h] ?? []).includes(i);
  $effect(() => { diff; sel = {}; });
  $effect(() => { if (focusHunk >= 0) document.getElementById(`hunk-${focusHunk}`)?.scrollIntoView({ block: 'nearest' }); });
  const noNl = (lines: DiffLine[]) => lines.some((l) => l.kind === 'no_newline');
</script>

{#if diff.binary}
  <div class="empty"><strong>Binary file</strong><span>A text diff is not available for binary content. The file is tracked and committed as-is.</span></div>
{:else if diff.hunks.length === 0}
  <div class="empty"><span>No textual changes to show.</span></div>
{:else}
  <div class="diff mono selectable" role="table" aria-label="Diff of {diff.path}">
    {#each diff.hunks as h, hi}
      <div class="hunk" id="hunk-{hi}" class:focus={hi === focusHunk}>
        <div class="hh">
          <span class="hdr">{h.header}</span>
          {#if onhunk}
            <span class="acts">
              {#if selectable && (sel[hi]?.length ?? 0) > 0}<button class="btn small" onclick={() => onhunk(hi, sel[hi])}>{unstage ? 'Unstage' : 'Stage'} {sel[hi].length} line{sel[hi].length > 1 ? 's' : ''}</button>{/if}
              <button class="btn small" onclick={() => onhunk(hi, [])}>{unstage ? 'Unstage hunk' : 'Stage hunk'}</button>
            </span>
          {/if}
        </div>
        {#if mode === 'unified'}
          {#each h.lines as line, i}
            {#if line.kind !== 'no_newline'}
              <div class="ln {line.kind}">
                {#if selectable && line.kind !== 'context'}<input type="checkbox" aria-label="Select line" checked={isSel(hi, i)} onchange={() => toggle(hi, i)} />{:else}<span class="cb"></span>{/if}
                <span class="no">{line.old_no ?? ''}</span><span class="no">{line.new_no ?? ''}</span>
                <span class="sg">{line.kind === 'add' ? '+' : line.kind === 'del' ? '−' : ' '}</span><span class="tx">{line.text}</span>
              </div>
            {/if}
          {/each}
        {:else}
          <div class="sbs">
            {#each rows(h.lines) as r}
              <div class="half {r.l ? (r.ctx ? 'context' : 'del') : 'empty'}">
                {#if selectable && r.l && !r.ctx}<input type="checkbox" aria-label="Select removed line" checked={isSel(hi, r.l.idx)} onchange={() => toggle(hi, r.l!.idx)} />{:else}<span class="cb"></span>{/if}
                <span class="no">{r.l?.line.old_no ?? ''}</span><span class="sg">{r.l && !r.ctx ? '−' : ''}</span><span class="tx">{r.l?.line.text ?? ''}</span>
              </div>
              <div class="half {r.r ? (r.ctx ? 'context' : 'add') : 'empty'}">
                {#if selectable && r.r && !r.ctx}<input type="checkbox" aria-label="Select added line" checked={isSel(hi, r.r.idx)} onchange={() => toggle(hi, r.r!.idx)} />{:else}<span class="cb"></span>{/if}
                <span class="no">{r.r?.line.new_no ?? ''}</span><span class="sg">{r.r && !r.ctx ? '+' : ''}</span><span class="tx">{r.r?.line.text ?? ''}</span>
              </div>
            {/each}
          </div>
        {/if}
        {#if noNl(h.lines)}<div class="nonl">\ No newline at end of file</div>{/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .diff { font-size: 13px; line-height: 1.5; min-width: 0; }
  .hunk { border-bottom: 1px solid var(--border); } .hunk.focus { outline: 1px solid var(--primary); outline-offset: -1px; }
  .hh { display: flex; justify-content: space-between; align-items: center; background: var(--diff-hunk-bg); color: var(--accent-cyan); padding: 3px 10px; position: sticky; top: 0; z-index: 1; min-height: 30px; }
  .acts { display: flex; gap: 6px; }
  .ln { display: grid; grid-template-columns: 22px 46px 46px 16px 1fr; align-items: start; }
  .sbs { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  .half { display: grid; grid-template-columns: 22px 44px 16px 1fr; align-items: start; min-width: 0; border-right: 1px solid var(--border); }
  .no { color: var(--text-faint); text-align: right; padding-right: 8px; user-select: none; }
  .sg { color: var(--text-muted); user-select: none; text-align: center; }
  .tx { white-space: pre-wrap; word-break: break-word; padding-right: 8px; }
  .cb { width: 22px; } .ln input, .half input { margin: 3px 4px; width: 14px; height: 14px; }
  .add { background: var(--diff-add-bg); } .del { background: var(--diff-del-bg); }
  .add .no, .del .no { color: var(--text); } .half.empty { background: #0a1623; }
  .nonl { color: var(--text-faint); padding: 2px 70px; font-style: italic; }
</style>
