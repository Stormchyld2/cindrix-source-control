import { describe, it, expect } from 'vitest';
import { friendly, errKind } from './errors';
import { bytes, fileName, dirName, initials } from './format';

describe('errors', () => {
  it('maps unknown values to an internal kind with a title', () => {
    expect(errKind(new Error('x'))).toBe('internal');
    expect(friendly(new Error('boom')).title.length).toBeGreaterThan(0);
  });
  it('keeps typed kinds', () => {
    expect(errKind({ kind: 'unauthorized', message: 'm' })).toBe('unauthorized');
    expect(friendly({ kind: 'unauthorized', message: 'm', detail: null }).title.length).toBeGreaterThan(0);
  });
});
describe('format', () => {
  it('formats sizes and paths', () => {
    expect(bytes(0)).toMatch(/0/); expect(bytes(2048)).toMatch(/KB|KiB/i);
    expect(fileName('a/b/c.txt')).toBe('c.txt'); expect(dirName('a/b/c.txt')).toBe('a/b/'); expect(dirName('c.txt')).toBe('');
    expect(initials('Jay Smith')).toBe('JS');
  });
});
