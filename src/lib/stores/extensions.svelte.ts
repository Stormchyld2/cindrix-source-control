import type * as Monaco from 'monaco-editor';
import { extApi } from '../api';
import { extraAssoc } from '../files/monaco';
import { extThemeName } from '../files/editorConfig';
import type { ExtList } from '../types';

/** Installed declarative extensions (themes, file associations, snippets). Data only: nothing from an extension is ever executed. */
class Extensions {
  list = $state<ExtList | null>(null); error = $state<string | null>(null);
  private snippetSubs: Monaco.IDisposable[] = []; private defined = new Set<string>();
  async load(disabled: string[]) { try { this.list = await extApi.list(disabled); this.error = null; } catch (e) { this.error = (e as { message?: string })?.message ?? 'Extensions could not be read.'; } }
  /** Register enabled extensions' contributions with the editor. Safe to call repeatedly. */
  apply(monaco: typeof Monaco) {
    for (const k of Object.keys(extraAssoc)) delete extraAssoc[k];
    this.snippetSubs.forEach((d) => d.dispose()); this.snippetSubs = [];
    const on = (this.list?.extensions ?? []).filter((x) => x.enabled);
    for (const x of on) {
      for (const a of x.fileAssociations) extraAssoc[a.extension] = a.language;
      for (const t of x.themes) { monaco.editor.defineTheme(extThemeName(t.id), { base: t.base, inherit: true, rules: [], colors: t.colors }); this.defined.add(t.id); }
    }
    const byLang = new Map<string, { prefix: string; body: string; description: string }[]>();
    for (const x of on) for (const s of x.snippets) { const l = byLang.get(s.language) ?? []; l.push(s); byLang.set(s.language, l); }
    for (const [lang, items] of byLang) {
      this.snippetSubs.push(monaco.languages.registerCompletionItemProvider(lang, { provideCompletionItems: (model, pos) => {
        const w = model.getWordUntilPosition(pos); const range = { startLineNumber: pos.lineNumber, endLineNumber: pos.lineNumber, startColumn: w.startColumn, endColumn: w.endColumn };
        return { suggestions: items.map((i) => ({ label: i.prefix, kind: monaco.languages.CompletionItemKind.Snippet, insertText: i.body, insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet, documentation: i.description, detail: 'Snippet (extension)', range })) };
      } }));
    }
  }
  themes() { return (this.list?.extensions ?? []).filter((x) => x.enabled).flatMap((x) => x.themes.map((t) => ({ id: t.id, label: `${t.name} (${x.name})` }))); }
}
export const exts = new Extensions();
