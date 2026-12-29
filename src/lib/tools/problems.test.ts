import { describe, it, expect } from 'vitest';
import { parseProblems } from './problems';
describe('parseProblems', () => {
  it('reads tsc, svelte-check, cargo, eslint and generic output', () => {
    const t = [
      "src/a.ts(10,5): error TS2322: Type 'x' is not assignable to type 'y'.",
      'ERROR "src/b.svelte" 3:7 "Unused thing"',
      'warning: unused variable: `x`', '  --> crates/c/src/lib.rs:12:9', 'error[E0308]: mismatched types', ' --> crates/c/src/main.rs:3:5', 'error: aborting due to 1 previous error',
      'src/d.js', '  4:2  error  Missing semicolon  semi', '  9:1  warning  Unexpected console  no-console',
      'tools/x.py:7:1: error: bad thing',
    ].join('\n');
    const p = parseProblems(t, 'test');
    expect(p.map((x) => `${x.path}:${x.line}:${x.col}:${x.severity}`)).toEqual(['src/a.ts:10:5:error', 'src/b.svelte:3:7:error', 'crates/c/src/lib.rs:12:9:warning', 'crates/c/src/main.rs:3:5:error', 'src/d.js:4:2:error', 'src/d.js:9:1:warning', 'tools/x.py:7:1:error']);
    expect(p[3].code).toBe('E0308'); expect(p[4].code).toBe('semi');
  });
  it('ignores ordinary output', () => { expect(parseProblems('Compiling...\nDone in 3s\nhttps://example.com:8080/x', 't')).toEqual([]); });
});
