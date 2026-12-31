import { describe, expect, it } from 'vitest';
import { chordAllowed, chordFor, COMMANDS, conflicts, eventChord, keyName, monacoOptions, DEFAULT_EDITOR } from './editorConfig';
const ev = (code: string, m: Partial<{ ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean }> = {}) => ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...m });
describe('editor shortcuts', () => {
  it('turns keyboard events into stable chords', () => {
    expect(eventChord(ev('KeyS', { ctrlKey: true, shiftKey: true }))).toBe('Ctrl+Shift+S'); expect(eventChord(ev('Slash', { ctrlKey: true }))).toBe('Ctrl+/');
    expect(eventChord(ev('F1'))).toBe('F1'); expect(eventChord(ev('ControlLeft', { ctrlKey: true }))).toBeNull(); expect(keyName('Digit4')).toBe('4');
  });
  it('requires Ctrl or Alt (or a function key) so typing text cannot trigger a command', () => {
    expect(chordAllowed('S')).toBe(false); expect(chordAllowed('Shift+S')).toBe(false); expect(chordAllowed('Ctrl+S')).toBe(true); expect(chordAllowed('Alt+Z')).toBe(true); expect(chordAllowed('F5')).toBe(true);
  });
  it('detects conflicts between defaults and custom bindings', () => {
    expect(conflicts('Ctrl+F', {}, 'replace').map((c) => c.id)).toEqual(['find']);
    expect(conflicts('Ctrl+F', { find: 'Ctrl+Alt+F' }, 'replace')).toEqual([]);
    expect(conflicts('ctrl+alt+f', { find: 'Ctrl+Alt+F' }, 'save').map((c) => c.id)).toEqual(['find']);
  });
  it('every command has a unique default chord and a custom chord overrides it', () => {
    const d = COMMANDS.map((c) => c.default); expect(new Set(d).size).toBe(d.length); expect(chordFor(COMMANDS[0], { save: 'Ctrl+Alt+S' })).toBe('Ctrl+Alt+S');
  });
  it('maps preferences to editor options', () => { expect(monacoOptions({ ...DEFAULT_EDITOR, font_size: 18, minimap: false })).toMatchObject({ fontSize: 18, minimap: { enabled: false } }); });
});
