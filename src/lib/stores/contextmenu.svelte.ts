export interface CtxItem { label?: string; onclick?: () => void | Promise<void>; danger?: boolean; disabled?: boolean; divider?: boolean; hint?: string; checked?: boolean }

/** One application-wide context menu: opened at the pointer (or a given point), clamped to the window, keyboard operable. */
class ContextMenuStore {
  items = $state<CtxItem[]>([]); x = $state(0); y = $state(0); visible = $state(false); label = $state('Context menu');
  open(e: MouseEvent | { clientX: number; clientY: number; preventDefault?: () => void; stopPropagation?: () => void }, items: CtxItem[], label = 'Context menu') {
    e.preventDefault?.(); e.stopPropagation?.();
    const list = items.filter((i, k, a) => !(i.divider && (k === 0 || k === a.length - 1 || a[k - 1].divider)));
    if (!list.some((i) => !i.divider)) return;
    this.items = list; this.x = e.clientX; this.y = e.clientY; this.label = label; this.visible = true;
  }
  close() { this.visible = false; }
}
export const ctx = new ContextMenuStore();
