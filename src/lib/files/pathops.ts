/** Pure helpers for explorer file operations (unit-tested). */

/** `report.md` -> `report copy.md` -> `report copy 2.md`, never colliding with `existing` (case-insensitive, like Windows). */
export function uniqueCopyName(name: string, existing: Iterable<string>): string {
  const taken = new Set([...existing].map((n) => n.toLowerCase()));
  if (!taken.has(name.toLowerCase())) return name;
  const dot = name.lastIndexOf('.');
  const [stem, ext] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ''];
  let n = 1;
  for (;;) {
    const cand = `${stem} copy${n === 1 ? '' : ' ' + n}${ext}`;
    if (!taken.has(cand.toLowerCase())) return cand;
    n++;
  }
}

/** Absolute path for display/copy using the platform separator of the workspace root. */
export function absolutePath(root: string, rel: string): string {
  const sep = root.includes('\\') || /^[A-Za-z]:/.test(root) ? '\\' : '/';
  const base = root.replace(/[\\/]+$/, '');
  return rel ? base + sep + rel.split('/').join(sep) : base;
}

export const parentOf = (p: string) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
export const joinPath = (dir: string, name: string) => (dir ? dir + '/' + name : name);
/** True when `child` is `parent` itself or inside it. */
export const isInside = (parent: string, child: string) => child === parent || child.startsWith(parent + '/');
