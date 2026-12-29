import type { Runtime } from './types';

let current: Runtime | null = null;
export function setRuntime(r: Runtime) { current = r; }
export function runtime(): Runtime {
  if (!current) throw new Error('Runtime not initialised');
  return current;
}
