<script lang="ts">
  import { RotateCcw, Keyboard, Type, Palette, Puzzle } from '@lucide/svelte';
  import { app } from '../stores/app.svelte';
  import { api, extApi } from '../api';
  import { COMMANDS, DEFAULT_EDITOR, FONT_STACKS, THEMES, chordAllowed, chordFor, conflicts, eventChord, fontInstalled } from './editorConfig';
  import type { EditorPrefs } from '../types';
  import { exts } from '../stores/extensions.svelte';
  import { runtime } from '../host/runtime';
  import { onMount } from 'svelte';
  onMount(() => { void exts.load(E.disabled_extensions); });
  async function openFolder() { try { const r = await extApi.ensureFolder(); await runtime().host.reveal(r.folder); } catch (e) { app.fail(e); } }
  const toggleExt = (id: string, on: boolean) => { const d = on ? E.disabled_extensions.filter((x) => x !== id) : [...E.disabled_extensions, id]; void set({ disabled_extensions: d }).then(() => exts.load(d)); };

  const E = $derived(app.prefs?.editor ?? DEFAULT_EDITOR);
  let msg = $state<string | null>(null); let recording = $state<string | null>(null); let customFont = $state('');
  async function set(patch: Partial<EditorPrefs>) { const r = await app.run('Saving', () => api.app.updatePrefs({ editor: { ...E, ...patch } }), { refresh: false }); if (r) app.prefs = r; }
  const stack = $derived(FONT_STACKS.find((f) => f.stack === E.font_family));
  $effect(() => { if (!stack) customFont = E.font_family; });
  function key(e: KeyboardEvent, id: string) {
    if (e.key === 'Escape') { recording = null; msg = null; return; }
    e.preventDefault(); const c = eventChord(e); if (!c) return;
    if (!chordAllowed(c)) { msg = `${c} would trigger while typing. Include Ctrl or Alt, or use a function key.`; return; }
    const clash = conflicts(c, E.keybindings, id);
    if (clash.length) { msg = `${c} is already used by “${clash[0].label}”. Change that shortcut first, or choose another.`; return; }
    msg = null; recording = null; const k = { ...E.keybindings }; if (c.toLowerCase() === COMMANDS.find((x) => x.id === id)!.default.toLowerCase()) delete k[id]; else k[id] = c; void set({ keybindings: k });
  }
  const resetKey = (id: string) => { const k = { ...E.keybindings }; delete k[id]; void set({ keybindings: k }); };
</script>

<section class="panel card" data-editor-settings>
  <h3><Type size={18} /> Code editor</h3>
  <div class="muted note">These settings apply to every file you open in Files. They are saved on this computer and take effect immediately.</div>
  <div class="row"><label class="grow" for="ef">Font</label>
    <select id="ef" class="field" style="width:260px" value={stack ? stack.stack : '__custom'} onchange={(e) => { const v = e.currentTarget.value; if (v !== '__custom') void set({ font_family: v }); }}>
      {#each FONT_STACKS as f}<option value={f.stack}>{f.label}{fontInstalled(f.probe) ? '' : ' (not installed here: falls back)'}</option>{/each}<option value="__custom">Custom…</option></select></div>
  {#if !stack}<div class="row"><label class="grow" for="cf">Custom font stack</label><input id="cf" class="field" style="width:260px" bind:value={customFont} onchange={() => set({ font_family: customFont })} placeholder="'My Font', monospace" /></div>{/if}
  <div class="row"><label class="grow" for="fs">Font size</label><input id="fs" type="number" min="8" max="40" class="field" style="width:100px" value={E.font_size} onchange={(e) => set({ font_size: Number(e.currentTarget.value) })} /></div>
  <label class="row"><input type="checkbox" checked={E.ligatures} onchange={(e) => set({ ligatures: e.currentTarget.checked })} /> Font ligatures (for fonts that have them)</label>
  <div class="row"><label class="grow" for="ts">Tab size</label><input id="ts" type="number" min="1" max="16" class="field" style="width:100px" value={E.tab_size} onchange={(e) => set({ tab_size: Number(e.currentTarget.value) })} /></div>
  <label class="row"><input type="checkbox" checked={E.insert_spaces} onchange={(e) => set({ insert_spaces: e.currentTarget.checked })} /> Insert spaces when Tab is pressed</label>
  <div class="row"><label class="grow" for="ww">Word wrap</label><select id="ww" class="field" style="width:160px" value={E.word_wrap} onchange={(e) => set({ word_wrap: e.currentTarget.value as never })}><option value="off">Off</option><option value="on">On</option><option value="bounded">At viewport width</option></select></div>
  <div class="row"><label class="grow" for="ln">Line numbers</label><select id="ln" class="field" style="width:160px" value={E.line_numbers} onchange={(e) => set({ line_numbers: e.currentTarget.value as never })}><option value="on">On</option><option value="relative">Relative</option><option value="off">Off</option></select></div>
  <div class="row"><label class="grow" for="rw">Show whitespace</label><select id="rw" class="field" style="width:160px" value={E.render_whitespace} onchange={(e) => set({ render_whitespace: e.currentTarget.value as never })}><option value="none">Never</option><option value="selection">In selection</option><option value="boundary">At boundaries</option><option value="all">Always</option></select></div>
  <label class="row"><input type="checkbox" checked={E.minimap} onchange={(e) => set({ minimap: e.currentTarget.checked })} /> Show minimap</label>
  <label class="row"><input type="checkbox" checked={E.bracket_colors} onchange={(e) => set({ bracket_colors: e.currentTarget.checked })} /> Colour matching brackets</label>
  <label class="row"><input type="checkbox" checked={E.smooth_scrolling} onchange={(e) => set({ smooth_scrolling: e.currentTarget.checked })} /> Smooth scrolling</label>
  <label class="row"><input type="checkbox" checked={E.format_on_save} onchange={(e) => set({ format_on_save: e.currentTarget.checked })} /> Format when saving (only languages with a formatter; others save unchanged)</label>
  <label class="row"><input type="checkbox" checked={E.format_on_paste} onchange={(e) => set({ format_on_paste: e.currentTarget.checked })} /> Format pasted text</label>
  <h3 style="margin-top:14px"><Palette size={18} /> Theme</h3>
  <div class="row"><label class="grow" for="et">Editor theme</label><select id="et" class="field" style="width:200px" value={E.theme} onchange={(e) => set({ theme: e.currentTarget.value as never })}>{#each THEMES as t}<option value={t.id}>{t.label}</option>{/each}{#each exts.themes() as t}<option value={t.id}>{t.label}</option>{/each}</select></div>
  <div class="faint note">Built-in themes plus any from installed declarative extensions (below). No marketplace themes are downloaded.</div>
  <pre class="sample" style:font-family={E.font_family} style:font-size="{E.font_size}px" style:font-variant-ligatures={E.ligatures ? 'normal' : 'none'} style:tab-size={E.tab_size} aria-label="Font preview">const total = items.filter((x) => x !== null && x >= 0)
  .map((x) => x * 2); // =&gt; &lt;= != === 0O1lI</pre>

  <h3 style="margin-top:14px"><Keyboard size={18} /> Keyboard shortcuts</h3>
  <div class="muted note">Choose a shortcut, press <b>Change</b>, then press the new keys. Shortcuts need Ctrl or Alt (or a function key). A shortcut already in use is refused.</div>
  {#each COMMANDS as c (c.id)}
    {@const cur = chordFor(c, E.keybindings)}
    <div class="row kb"><span class="grow">{c.label}{#if c.note}<span class="faint"> · {c.note}</span>{/if}</span>
      {#if recording === c.id}<input class="field rec" style="width:200px" readonly value="Press the new keys…" onkeydown={(e) => key(e, c.id)} onblur={() => (recording = null)} aria-label="Press new shortcut for {c.label}" />
      {:else}<kbd>{cur}</kbd><button class="btn small" onclick={() => { recording = c.id; msg = null; setTimeout(() => document.querySelector<HTMLInputElement>('.rec')?.focus(), 0); }} aria-label="Change shortcut for {c.label}">Change</button>
        <button class="btn small" disabled={!E.keybindings[c.id]} onclick={() => resetKey(c.id)} aria-label="Reset shortcut for {c.label}" title="Back to {c.default}"><RotateCcw size={13} /></button>{/if}</div>
  {/each}
  {#if msg}<p class="err" role="alert">{msg}</p>{/if}
  <div class="row" style="margin-top:10px"><button class="btn" onclick={() => set({ ...DEFAULT_EDITOR })}><RotateCcw size={14} /> Reset all editor settings</button></div>

  <h3 style="margin-top:14px"><Puzzle size={18} /> Extensions</h3>
  <div class="muted note">Extensions are <b>declarative data packs</b> (colour themes, file-type associations and snippets) placed in a folder on this computer. Nothing they contain is ever run, and nothing is downloaded. Each must declare one of these licences: {exts.list?.allowed_licenses.join(', ')}.</div>
  <div class="row"><button class="btn" onclick={openFolder}>Open extensions folder</button><button class="btn" onclick={() => exts.load(E.disabled_extensions)}><RotateCcw size={14} /> Rescan</button><span class="grow"></span><span class="faint">{exts.list?.folder}</span></div>
  {#if exts.error}<p class="err" role="alert">{exts.error}</p>{/if}
  {#each exts.list?.extensions ?? [] as x (x.id)}
    <label class="row ext"><input type="checkbox" checked={x.enabled} onchange={(e) => toggleExt(x.id, e.currentTarget.checked)} /> <span class="grow"><b>{x.name}</b> {x.version} · {x.license}<span class="faint"> · {x.themes.length} theme(s), {x.fileAssociations.length} file type(s), {x.snippets.length} snippet(s)</span></span></label>
  {/each}
  {#if exts.list && !exts.list.extensions.length && !exts.list.rejected.length}<p class="faint note">No extensions installed. Create a folder named after the extension id containing <code>cindrix-extension.json</code> (see the README, “Editor extensions”).</p>{/if}
  {#each exts.list?.rejected ?? [] as r}<p class="err note" role="note"><b>{r.folder}</b> was not loaded: {r.reason}</p>{/each}
  <details class="note"><summary>What extensions cannot do</summary><ul>{#each exts.list?.unsupported ?? [] as u}<li>{u}</li>{/each}</ul></details>
</section>
<style>
  .note { font-size: 12.5px; margin: 4px 0 8px; } .sample { background: #060b12; padding: 10px; border-radius: 6px; margin: 8px 0; overflow: auto; } kbd { background: #1a2b3f; border: 1px solid var(--border); border-radius: 4px; padding: 1px 7px; font: 12.5px ui-monospace, Consolas, monospace; margin-right: 6px; } .kb button { margin-left: 4px; } .err { color: #ff8a8a; }
</style>
