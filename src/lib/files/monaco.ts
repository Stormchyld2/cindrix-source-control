// Lazy Monaco loader (MIT). Everything is bundled locally by Vite, so the editor works fully offline.
import type * as Monaco from 'monaco-editor';
let ready: Promise<typeof Monaco> | null = null;

export function loadMonaco(): Promise<typeof Monaco> {
  ready ??= (async () => {
    const [monaco, editorWorker, jsonWorker, cssWorker, htmlWorker, tsWorker] = await Promise.all([
      import('monaco-editor'),
      import('monaco-editor/editor/editor.worker.js?worker'),
      import('monaco-editor/language/json/json.worker.js?worker'),
      import('monaco-editor/language/css/css.worker.js?worker'),
      import('monaco-editor/language/html/html.worker.js?worker'),
      import('monaco-editor/language/typescript/ts.worker.js?worker'),
    ]);
    (self as unknown as { MonacoEnvironment: Monaco.Environment }).MonacoEnvironment = {
      getWorker(_id: string, label: string) {
        if (label === 'json') return new jsonWorker.default();
        if (label === 'css' || label === 'scss' || label === 'less') return new cssWorker.default();
        if (label === 'html' || label === 'handlebars' || label === 'razor') return new htmlWorker.default();
        if (label === 'typescript' || label === 'javascript') return new tsWorker.default();
        return new editorWorker.default();
      },
    };
    monaco.editor.defineTheme('cindrix-dark', {
      base: 'vs-dark', inherit: true, rules: [],
      colors: { 'editor.background': '#0b1624', 'editor.lineHighlightBackground': '#12253a', 'editorLineNumber.foreground': '#51657a', 'editorLineNumber.activeForeground': '#9fb1c3', 'editorCursor.foreground': '#4db3ff', 'editor.selectionBackground': '#1d4f86aa' },
    });
    monaco.editor.defineTheme('cindrix-light', { base: 'vs', inherit: true, rules: [], colors: {} });
    // The TypeScript service has no project to resolve; keep its checks to syntax so unrelated "cannot find module" noise is not shown as real problems.
    const ts = ((monaco as unknown as { typescript?: unknown }).typescript ?? (monaco.languages as unknown as { typescript?: unknown }).typescript) as { typescriptDefaults: { setDiagnosticsOptions(o: object): void }; javascriptDefaults: { setDiagnosticsOptions(o: object): void } } | undefined;
    ts?.typescriptDefaults.setDiagnosticsOptions({ noSemanticValidation: true, noSyntaxValidation: false });
    ts?.javascriptDefaults.setDiagnosticsOptions({ noSemanticValidation: true, noSyntaxValidation: false });
    return monaco;
  })();
  return ready;
}

const EXT: Record<string, string> = {
  ts: 'typescript', tsx: 'typescript', js: 'javascript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript', json: 'json', jsonc: 'json', md: 'markdown', markdown: 'markdown', html: 'html', htm: 'html',
  svelte: 'html', vue: 'html', css: 'css', scss: 'scss', less: 'less', yml: 'yaml', yaml: 'yaml', rs: 'rust', py: 'python', toml: 'ini', ini: 'ini', xml: 'xml', svg: 'xml', sh: 'shell', ps1: 'powershell',
  bat: 'bat', cmd: 'bat', sql: 'sql', c: 'c', h: 'c', cpp: 'cpp', cs: 'csharp', go: 'go', java: 'java', txt: 'plaintext', lock: 'plaintext', gitignore: 'plaintext',
};
/** File associations contributed by installed declarative extensions (they can only point at languages built into the editor). */
export const extraAssoc: Record<string, string> = {};
export const languageOf = (path: string) => { const e = path.split('.').pop()?.toLowerCase() ?? ''; return extraAssoc[e] ?? EXT[e] ?? 'plaintext'; };
/** Honest status of language intelligence for a file (shown in the status bar). */
export function intelligenceOf(path: string): { lang: string; level: 'full' | 'syntax' | 'highlight'; note: string } {
  const lang = languageOf(path);
  if (['typescript', 'javascript'].includes(lang)) return { lang, level: 'syntax', note: 'Syntax checking, completion and hover (built-in); project-wide type checking is not available.' };
  if (['json', 'css', 'scss', 'less', 'html'].includes(lang) && !path.endsWith('.svelte')) return { lang, level: 'full', note: 'Validation, completion and hover (built-in).' };
  if (path.endsWith('.svelte')) return { lang: 'svelte', level: 'highlight', note: 'Highlighted as HTML; Svelte-specific diagnostics are not available.' };
  return { lang, level: 'highlight', note: 'Syntax highlighting only. No language server is running, so the absence of problems here does not mean the file is error-free.' };
}
export const IMAGE_EXT = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'ico', 'avif']);
export const isImage = (p: string) => IMAGE_EXT.has(p.split('.').pop()?.toLowerCase() ?? '');
export const isMarkdown = (p: string) => /\.(md|markdown)$/i.test(p);
