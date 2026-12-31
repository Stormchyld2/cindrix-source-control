import type { EditorPrefs } from '../types';

export const DEFAULT_EDITOR: EditorPrefs = {
  disabled_extensions: [],
  font_family: "'Cascadia Code', Consolas, 'Courier New', monospace", font_size: 14, tab_size: 2, insert_spaces: true, word_wrap: 'off', minimap: true, line_numbers: 'on',
  render_whitespace: 'selection', theme: 'cindrix-dark', format_on_save: false, format_on_paste: false, bracket_colors: true, ligatures: false, smooth_scrolling: false, keybindings: {},
};

/** Editor themes: our two palettes plus Monaco's own (MIT) high-contrast and classic dark. No third-party theme packs are bundled. */
export const THEMES: { id: EditorPrefs['theme']; label: string; monaco: string }[] = [
  { id: 'cindrix-dark', label: 'Cindrix Dark', monaco: 'cindrix-dark' }, { id: 'cindrix-light', label: 'Cindrix Light', monaco: 'cindrix-light' },
  { id: 'high-contrast', label: 'High Contrast', monaco: 'hc-black' }, { id: 'classic-dark', label: 'Classic Dark', monaco: 'vs-dark' },
];
/** Monaco accepts only [a-z0-9-] theme names. */
export const extThemeName = (id: string) => 'ext-' + id.slice(4).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
export const monacoTheme = (id: string | undefined) => (id?.startsWith('ext:') ? extThemeName(id) : THEMES.find((t) => t.id === id)?.monaco ?? 'cindrix-dark');

/** Fonts are never bundled: these are common installed monospace fonts. Whether one is present is checked at run time. */
export const FONT_STACKS: { label: string; stack: string; probe: string }[] = [
  { label: 'Cascadia Code (Windows default)', stack: "'Cascadia Code', Consolas, 'Courier New', monospace", probe: 'Cascadia Code' },
  { label: 'Consolas', stack: "Consolas, 'Courier New', monospace", probe: 'Consolas' },
  { label: 'JetBrains Mono', stack: "'JetBrains Mono', Consolas, 'Courier New', monospace", probe: 'JetBrains Mono' },
  { label: 'Fira Code', stack: "'Fira Code', Consolas, 'Courier New', monospace", probe: 'Fira Code' },
  { label: 'Courier New', stack: "'Courier New', monospace", probe: 'Courier New' },
];
export const fontInstalled = (probe: string) => typeof document !== 'undefined' && !!document.fonts?.check && document.fonts.check(`14px "${probe}"`) ;

export interface EditorCommand { id: string; label: string; default: string; monacoAction?: string; note?: string }
export const COMMANDS: EditorCommand[] = [
  { id: 'save', label: 'Save file', default: 'Ctrl+S' }, { id: 'saveAll', label: 'Save all files', default: 'Ctrl+Shift+S' },
  { id: 'find', label: 'Find', default: 'Ctrl+F', monacoAction: 'actions.find' }, { id: 'replace', label: 'Replace', default: 'Ctrl+H', monacoAction: 'editor.action.startFindReplace' },
  { id: 'goToLine', label: 'Go to line…', default: 'Ctrl+G', monacoAction: 'editor.action.gotoLine' }, { id: 'formatDocument', label: 'Format document', default: 'Shift+Alt+F', monacoAction: 'editor.action.formatDocument', note: 'Available for languages with a formatter (JSON, CSS, HTML, TypeScript/JavaScript).' },
  { id: 'commandPalette', label: 'Command palette', default: 'F1', monacoAction: 'editor.action.quickCommand' }, { id: 'toggleWordWrap', label: 'Toggle word wrap', default: 'Alt+Z' },
  { id: 'commentLine', label: 'Toggle line comment', default: 'Ctrl+/', monacoAction: 'editor.action.commentLine' },
];
export const chordFor = (c: EditorCommand, custom: Record<string, string>) => custom[c.id] ?? c.default;

const NAMED: Record<string, string> = { Slash: '/', Backslash: '\\', Comma: ',', Period: '.', Semicolon: ';', Quote: "'", BracketLeft: '[', BracketRight: ']', Minus: '-', Equal: '=', Backquote: '`', Space: 'Space', Enter: 'Enter', Tab: 'Tab', Escape: 'Esc', Backspace: 'Backspace', Delete: 'Delete', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', Insert: 'Insert' };
export function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (/^F\d{1,2}$/.test(code)) return code;
  if (/^Numpad\d$/.test(code)) return 'Num' + code.slice(6);
  return NAMED[code] ?? null;
}
/** Chord of a keyboard event, e.g. `Ctrl+Shift+S`; null for a modifier on its own or an unsupported key. */
export function eventChord(e: Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>): string | null {
  const k = keyName(e.code); if (!k) return null;
  const mods = [e.ctrlKey || e.metaKey ? 'Ctrl' : '', e.altKey ? 'Alt' : '', e.shiftKey ? 'Shift' : ''].filter(Boolean);
  return [...mods, k].join('+');
}
/** A shortcut must include Ctrl or Alt, or be a function key, so typing text can never trigger a command. */
export const chordAllowed = (c: string) => /^F\d{1,2}$/.test(c.split('+').pop() ?? '') || /(^|\+)(Ctrl|Alt)(\+|$)/.test(c);
/** Commands that already use this chord (defaults and custom bindings considered together), excluding `except`. */
export function conflicts(chord: string, custom: Record<string, string>, except: string): EditorCommand[] {
  return COMMANDS.filter((c) => c.id !== except && chordFor(c, custom).toLowerCase() === chord.toLowerCase());
}
/** Chord string to Monaco's numeric key binding. */
export function toMonacoKeybinding(monaco: typeof import('monaco-editor'), chord: string): number | null {
  const parts = chord.split('+'); const key = parts.pop()!; let n = 0;
  for (const p of parts) n |= p === 'Ctrl' ? monaco.KeyMod.CtrlCmd : p === 'Alt' ? monaco.KeyMod.Alt : p === 'Shift' ? monaco.KeyMod.Shift : 0;
  const K = monaco.KeyCode as unknown as Record<string, number>;
  const code = /^[A-Z]$/.test(key) ? K['Key' + key] : /^\d$/.test(key) ? K['Digit' + key] : /^F\d+$/.test(key) ? K[key] : ({ '/': K.Slash, ',': K.Comma, '.': K.Period, ';': K.Semicolon, "'": K.Quote, '[': K.BracketLeft, ']': K.BracketRight, '-': K.Minus, '=': K.Equal, '`': K.Backquote, '\\': K.Backslash, Enter: K.Enter, Tab: K.Tab, Space: K.Space, Esc: K.Escape, Up: K.UpArrow, Down: K.DownArrow, Left: K.LeftArrow, Right: K.RightArrow, Home: K.Home, End: K.End, PageUp: K.PageUp, PageDown: K.PageDown, Delete: K.Delete, Backspace: K.Backspace, Insert: K.Insert } as Record<string, number>)[key];
  return code === undefined ? null : n | code;
}
/** Monaco option object for the saved preferences. */
export function monacoOptions(e: EditorPrefs) {
  return {
    fontFamily: e.font_family, fontSize: e.font_size, fontLigatures: e.ligatures, tabSize: e.tab_size, insertSpaces: e.insert_spaces, wordWrap: e.word_wrap as 'off' | 'on' | 'bounded', minimap: { enabled: e.minimap },
    lineNumbers: e.line_numbers as 'on' | 'off' | 'relative', renderWhitespace: e.render_whitespace as 'none' | 'selection' | 'boundary' | 'all', formatOnPaste: e.format_on_paste, smoothScrolling: e.smooth_scrolling, detectIndentation: false, bracketPairColorization: { enabled: e.bracket_colors },
  };
}
