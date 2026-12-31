/**
 * Host-independent contracts. Everything under src/lib depends only on these interfaces, never on Tauri.
 * The standalone shell, the dev/e2e bridge and (later) the Codex host each provide an implementation.
 */
export interface ApiError { kind: string; message: string; detail?: unknown }

export interface CallOptions { opId?: string }

/** Transport to the application service (Rust `cindrix-core`). */
export interface Bridge {
  call<T = unknown>(op: string, args?: Record<string, unknown>, opts?: CallOptions): Promise<T>;
  cancel(opId: string): Promise<void>;
}

export interface PickOptions { title?: string; defaultPath?: string; directory?: boolean }

/** Host services the UI needs but must not implement itself. */
export interface HostAdapter {
  readonly name: string;
  /** Native folder / file selection. Resolves null when cancelled. */
  pick(opts: PickOptions): Promise<string | null>;
  openUrl(url: string): Promise<void>;
  reveal(path: string): Promise<void>;
  /** Unsaved-document coordination: Codex resolves this against open editors. Standalone: always true. */
  confirmProjectSwitch(targetName: string): Promise<boolean>;
  /** Custom window chrome (standalone only). Absent when the host draws its own frame. */
  window?: { minimize(): Promise<void>; toggleMaximize(): Promise<void>; close(): Promise<void>; startDrag(): Promise<void> };
  /** Open a tool panel in its own native window (standalone shell only; absent in the dev bridge). */
  openPanel?(panel: string, repo: string): Promise<void>;
  /** Optional native notification hook; UI always shows in-app toasts too. */
  notify?(title: string, body: string): void;
}

export interface Runtime { bridge: Bridge; host: HostAdapter }
