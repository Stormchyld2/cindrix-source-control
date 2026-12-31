import { describe, expect, it } from 'vitest';
import { absolutePath, isInside, joinPath, parentOf, uniqueCopyName } from './pathops';

describe('explorer path helpers', () => {
  it('names copies without colliding', () => {
    expect(uniqueCopyName('a.md', ['b.md'])).toBe('a.md');
    expect(uniqueCopyName('a.md', ['a.md'])).toBe('a copy.md');
    expect(uniqueCopyName('a.md', ['A.MD', 'a copy.md'])).toBe('a copy 2.md');
    expect(uniqueCopyName('Makefile', ['Makefile'])).toBe('Makefile copy');
    expect(uniqueCopyName('.env', ['.env'])).toBe('.env copy');
  });
  it('builds absolute paths with the workspace separator', () => {
    expect(absolutePath('D:\\Work\\repo', 'src/a.ts')).toBe('D:\\Work\\repo\\src\\a.ts');
    expect(absolutePath('/home/u/repo/', 'src/a.ts')).toBe('/home/u/repo/src/a.ts');
    expect(absolutePath('D:\\Work\\repo', '')).toBe('D:\\Work\\repo');
  });
  it('handles parents and containment', () => {
    expect(parentOf('a/b/c.txt')).toBe('a/b'); expect(parentOf('c.txt')).toBe('');
    expect(joinPath('', 'x')).toBe('x'); expect(joinPath('a', 'x')).toBe('a/x');
    expect(isInside('a/b', 'a/b/c')).toBe(true); expect(isInside('a/b', 'a/bc')).toBe(false);
  });
});
