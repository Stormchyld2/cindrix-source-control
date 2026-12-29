import { describe, it, expect, vi, beforeEach } from 'vitest';

const status = vi.fn(); const list = vi.fn();
vi.mock('../api', () => ({ api: { repo: { status: (...a: unknown[]) => status(...a) }, mapping: { list: (...a: unknown[]) => list(...a), setActive: async () => ({}) }, app: { updatePrefs: async (p: unknown) => p } } }));
vi.mock('../host/runtime', () => ({ runtime: () => ({ host: { confirmProjectSwitch: async () => true }, bridge: { cancel: () => {} } }) }));

const st = (head: string, changes = 0) => ({ head_oid: head, changes: Array.from({ length: changes }, (_, i) => ({ path: `f${i}` })), clean: changes === 0 } as never);
const defer = <T,>() => { let res!: (v: T) => void; const p = new Promise<T>((r) => (res = r)); return { p, res }; };

describe('status freshness (directive 3.5)', () => {
  beforeEach(() => { status.mockReset(); list.mockReset(); });
  it('never lets an older in-flight read overwrite the state after a local commit', async () => {
    const { app } = await import('./app.svelte');
    app.activeId = 'r1';
    const old = defer<unknown>();
    status.mockImplementationOnce(() => old.p);          // automatic refresh started BEFORE the commit
    status.mockImplementationOnce(async () => st('after-commit'));
    const auto = app.refreshStatus();                     // in flight, will answer with the pre-commit state
    const afterCommit = app.refreshStatus();              // the commit finished: must not be swallowed
    old.res(st('before-commit', 3));                      // the stale answer arrives last
    await Promise.all([auto, afterCommit]);
    expect((app.status as { head_oid: string }).head_oid).toBe('after-commit');
    expect(status).toHaveBeenCalledTimes(2);
  });
  it('applies only the newest mapping list', async () => {
    const { app } = await import('./app.svelte');
    const slow = defer<unknown>();
    list.mockImplementationOnce(() => slow.p); list.mockImplementationOnce(async () => ({ mappings: [{ id: 'new' }], active: null }));
    const a = app.refreshMappings(); const b = app.refreshMappings();
    await b; slow.res({ mappings: [{ id: 'old' }], active: null }); await a;
    expect(app.mappings.map((m) => m.id)).toEqual(['new']);
  });
});
