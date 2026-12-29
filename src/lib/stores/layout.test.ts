import { describe, it, expect } from 'vitest';
import { clampFloat, sanitizeLayout, DEFAULT_LAYOUT } from './layout.svelte';

describe('layout safety (amendment §8, acceptance 14)', () => {
  it('never leaves a floating window off screen after a monitor is removed or the resolution drops', () => {
    for (const f of [{ x: 3200, y: 100, w: 600, h: 400 }, { x: -2400, y: -50, w: 600, h: 400 }, { x: 100, y: 5000, w: 600, h: 400 }, { x: NaN, y: NaN, w: 0, h: 0 }, { x: 0, y: 0, w: 9000, h: 9000 }]) {
      const c = clampFloat(f, 1280, 720);
      expect(c.x).toBeGreaterThanOrEqual(0); expect(c.y).toBeGreaterThanOrEqual(0);
      expect(c.x + c.w).toBeLessThanOrEqual(1280); expect(c.y + c.h).toBeLessThanOrEqual(720);
      expect(c.w).toBeGreaterThanOrEqual(320 > 1280 ? 0 : 320);
    }
  });
  it('ignores garbage in a saved layout and keeps valid parts', () => {
    const l = sanitizeLayout({ explorer: { visible: false, width: 'wide' }, preview: { mode: 'sideways', width: 5 }, split: 'diagonal', tools: { terminal: { mode: 'floating', float: { x: 9999, y: 9999, w: 500, h: 300 } }, evil: 1 }, workspaces: { r1: { tabs: [['a.md', 7], 'x'], active: ['a.md', 3] } } }, 1024, 600);
    expect(l.explorer.visible).toBe(false); expect(l.explorer.width).toBe(DEFAULT_LAYOUT().explorer.width);
    expect(l.preview.mode).toBe('editor'); expect(l.preview.width).toBe(200); expect(l.split).toBe('none');
    expect(l.tools.terminal.mode).toBe('floating'); expect(l.tools.terminal.float.x + l.tools.terminal.float.w).toBeLessThanOrEqual(1024);
    expect(l.workspaces.r1.tabs[0]).toEqual(['a.md']); expect(l.workspaces.r1.active).toEqual(['a.md', null]);
    expect(sanitizeLayout(null).v).toBe(1); expect(sanitizeLayout('nonsense').explorer.visible).toBe(true);
  });
});
