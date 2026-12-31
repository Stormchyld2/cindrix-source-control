// Domain types mirroring the Rust service (serde output). Keep in sync with crates/*.
export type ChangeKind = 'modified' | 'added' | 'deleted' | 'renamed' | 'copied' | 'type_changed' | 'untracked' | 'conflicted' | 'none';
export interface FileChange { path: string; orig_path: string | null; staged: ChangeKind; unstaged: ChangeKind; conflicted: boolean }
export interface Remote { name: string; fetch_url: string; push_url: string }
export interface CommitSummary { sha: string; short: string; author: string; email: string; date_iso: string; subject: string; refs: string[]; parents: string[] }
export interface RepoStatus {
  branch: string | null; detached: boolean; head_oid: string | null; upstream: string | null; ahead: number; behind: number;
  counts_from_last_fetch: boolean; upstream_gone: boolean; changes: FileChange[]; merge_in_progress: boolean; rebase_in_progress: boolean; clean: boolean;
  identity: { name: string | null; email: string | null }; remotes: Remote[]; root: string; default_branch: string | null; last_commit: CommitSummary | null;
}
export type LineKind = 'context' | 'add' | 'del' | 'no_newline';
export interface DiffLine { kind: LineKind; old_no: number | null; new_no: number | null; text: string }
export interface Hunk { header: string; old_start: number; old_len: number; new_start: number; new_len: number; lines: DiffLine[] }
export interface FileDiff { path: string; binary: boolean; additions: number; deletions: number; preamble: string; hunks: Hunk[] }
export interface ChangedFile { path: string; status: string; additions: number | null; deletions: number | null }
export interface CommitDetail { summary: CommitSummary; body: string; files: ChangedFile[] }
export interface Branch { name: string; remote: boolean; current: boolean; upstream: string | null; ahead: number; behind: number; sha: string; subject: string; is_default: boolean }
export interface Tag { name: string; sha: string; target: string; annotated: boolean; message: string; date_iso: string; oid: string; commit: string }
export interface RemoteTag { name: string; oid: string; commit: string }
export type TagSync = 'local_only' | 'remote_only' | 'synchronized' | 'divergent';
export interface TagState { name: string; state: TagSync; local: Tag | null; remote: RemoteTag | null }
export interface RemoteBranch { name: string; oid: string }
export interface ResolvedCommit { oid: string; short: string; subject: string; input: string; expanded: boolean; on_remote: boolean }
export interface TagDetail { name: string; annotated: boolean; oid: string; commit: string; commit_subject: string; commit_date: string; message: string; tagger: string; tagged_date: string }
export interface ConflictFile { path: string; binary: boolean; base: string | null; ours: string | null; theirs: string | null; working: string; eol: string }
export interface MergeOutcome { fast_forward: boolean; already_up_to_date: boolean; message: string }
export interface IgnorePreview { newly_ignored_untracked: string[]; tracked_but_matching: string[] }

export interface MappingSummary {
  id: string; display_name: string; local_path: string; remote_full_name: string | null; auto_open: boolean; last_opened: string | null;
  exists: boolean; is_repo: boolean; branch?: string | null; detached?: boolean; upstream?: string | null; ahead?: number; behind?: number;
  counts_stale?: boolean; changes?: number; clean?: boolean; merge_in_progress?: boolean; conflicts?: number; upstream_gone?: boolean;
  remote_url?: string | null; github?: { owner: string; name: string };
  last_commit?: { short: string; subject: string; date: string; author: string };
}
export interface RemoteRepo {
  id: number; full_name: string; owner: string; name: string; private: boolean; is_template: boolean; default_branch: string;
  html_url: string; clone_url: string; description: string | null; pushed_at: string | null; permission_push: boolean;
}
export interface RemoteRepoList { repos: RemoteRepo[]; fetched_at: number | null; stale: boolean; mapped: Record<string, string>; source?: 'live' | 'cached'; error?: { kind: string; message?: string; detail?: unknown } }

export interface Preferences {
  theme: string; interface_scale: number; diff_view: 'side-by-side' | 'unified'; default_branch_name: string; workspace_location: string;
  default_repo_view: 'list' | 'grid'; restore_last_workspace: boolean; check_updates: boolean; confirm_destructive: boolean; file_icons: boolean;
  show_ahead_behind: boolean; auto_refresh: boolean; git_path: string | null; pull_strategy: 'merge' | 'rebase' | 'ff_only';
  git_user_name: string; git_user_email: string; git_transport: 'app-token' | 'git-helper'; github_client_id: string; last_screen: string; nav_collapsed: boolean; disabled_modules: string[];
  editor: EditorPrefs;
}
export interface EditorPrefs {
  font_family: string; font_size: number; tab_size: number; insert_spaces: boolean; word_wrap: 'off' | 'on' | 'bounded'; minimap: boolean; line_numbers: 'on' | 'off' | 'relative';
  render_whitespace: 'none' | 'selection' | 'boundary' | 'all'; theme: 'cindrix-dark' | 'cindrix-light' | 'high-contrast' | 'classic-dark'; format_on_save: boolean; format_on_paste: boolean;
  bracket_colors: boolean; ligatures: boolean; smooth_scrolling: boolean; keybindings: Record<string, string>; disabled_extensions: string[];
}
export interface GitInfo { installed: boolean; version?: string; path?: string; error?: string; remediation?: string }
export interface AppInfo { version: string; git: GitInfo; credential_backend: string; credentials_secure: boolean; settings_path: string; settings_warning: string | null; os: string; arch: string }
export interface GithubStatus {
  connected: boolean; state: 'disconnected' | 'connected' | 'expired' | 'offline' | 'credential_missing' | 'rate_limited' | 'permission_limited' | 'credential_error';
  account?: { login: string; name: string | null; avatar_url: string | null; scopes: string[]; connected_at: string };
  identity?: { user: { login: string }; scopes: string[]; fine_grained: boolean; rate_limit: { limit: number | null; remaining: number | null; reset: number | null }; notes: string[] };
  message?: string; auth_storage?: string; reset?: number;
  /** Is a token present in secure storage (null: could not be read)? */ credential_present?: boolean | null; recovered?: boolean; checked_at?: number;
}

export interface Workflow { id: number; name: string; path: string; state: string }
export interface WorkflowRun {
  id: number; name: string | null; display_title: string | null; run_number: number; run_attempt: number | null; head_branch: string | null; head_sha: string;
  event: string; status: string | null; conclusion: string | null; workflow_id: number; created_at: string; updated_at: string; run_started_at: string | null;
  html_url: string; actor: { login: string } | null;
}
export interface Step { name: string; status: string; conclusion: string | null; number: number; started_at: string | null; completed_at: string | null }
export interface Job { id: number; name: string; status: string; conclusion: string | null; started_at: string | null; completed_at: string | null; runner_name: string | null; labels: string[]; steps: Step[] }
export interface Artifact { id: number; name: string; size_in_bytes: number; expired: boolean; expires_at: string | null; created_at: string | null }
export interface DispatchInput { name: string; description: string; required: boolean; default: string | null; kind: string; options: string[] }
export interface DispatchInfo { supports_dispatch: boolean; inputs: DispatchInput[] }
export interface ReleaseAsset { id: number; name: string; size: number; download_count: number; content_type: string | null; state: string | null }
export interface Release {
  id: number; tag_name: string; name: string | null; body: string | null; draft: boolean; prerelease: boolean; target_commitish: string | null;
  created_at: string | null; published_at: string | null; html_url: string; assets: ReleaseAsset[];
}

export interface FsEntry { name: string; path: string; kind: 'dir' | 'file'; symlink: boolean; size: number; mtime_ms: number }
export type FsRead =
  | { binary: false; text: string; encoding: string; eol: 'lf' | 'crlf' | 'mixed'; latin1_fallback: boolean; size: number; mtime_ms: number; hash: string; too_large?: undefined }
  | { binary: true; size: number; mtime_ms: number; too_large?: undefined }
  | { too_large: true; size: number; mtime_ms: number; note: string; binary?: undefined };
export interface FsSearchResult { files: { path: string; matches: { line: number; col: number; len: number; text: string }[] }[]; total: number; truncated: boolean }
export interface RecoveredBuffer { repo: string; path: string; text: string; base_mtime_ms: number | null; saved_at: number }

export interface ProcInfo { id: string; label: string; shell: string; command: string; cwd: string; repo: string | null; modifies: boolean; running: boolean; exit_code: number | null; cancelled: boolean; timed_out: boolean; elapsed_ms: number; started_at: string }
export interface ProcPoll { chunks: { seq: number; stream: 'stdout' | 'stderr'; text: string; t_ms: number }[]; next: number; running: boolean; exited: boolean; exit_code: number | null; cancelled: boolean; timed_out: boolean; elapsed_ms: number; dropped: number }

export interface EnvDep { name: string; range: string; dev: boolean; locked: string | null; installed: string | null }
export interface EnvProject {
  dir: string; kinds: ('node' | 'rust' | 'python')[]; tauri: boolean;
  node: { error?: string; name?: string; package_manager?: string; package_manager_source?: string; lockfile?: string | null; node_modules?: boolean; scripts?: { name: string; command: string }[]; deps?: EnvDep[]; engines?: Record<string, string> } | null;
  rust: { name?: string; deps?: EnvDep[]; lockfile?: string | null; workspace_members?: string[]; locked_packages?: number } | null;
  python: { files?: string[]; deps?: EnvDep[]; venv?: string | null; has_tests?: boolean; pytest?: boolean } | null;
}
export interface EnvTool { id: string; label: string; found: boolean; version: string; needed_for: string; how_to_fix: string }
export interface TaskDef { id: string; name: string; program?: string; args?: string[]; command?: string; shell?: string; cwd?: string; modifies?: boolean; timeout_secs?: number }
export interface SeqDef { id: string; name: string; steps: string[]; stop_on_failure: boolean }

export type DepCompat = 'compatible' | 'incompatible' | 'missing' | 'unverified';
export type DepPresence = 'present' | 'absent' | 'not_installed' | 'not_downloaded' | 'unverified';
export interface DepNode {
  name: string; kind?: string; target?: string | null; req?: string | null; source?: string; path?: string | null; optional?: boolean; inherited?: boolean;
  resolved?: string | null; lock_id?: string | null; installed?: string | null; compat?: DepCompat; detail?: string; presence?: DepPresence; has_children?: boolean;
  provenance?: { declared?: string; resolved?: string | null; installed?: string };
}
export interface DepPackage { name: string; version?: string; dir: string; manifest: string; in_lock?: boolean; lockfile?: string | null; lock_dir?: string | null; importer?: string; notes?: string[]; deps: DepNode[] }
export interface DepRoot { dir: string; kind: 'workspace' | 'package'; manifest: string; lockfile: string | null; locked_packages?: number | null; packages: DepPackage[]; notes: string[] }
export interface DepGraph { cargo: { workspaces: DepRoot[]; excluded: { dir: string; workspace: string; note: string }[]; errors: { manifest: string; message: string }[] }; node: { projects: DepPackage[]; errors: { manifest: string; message: string }[] } }
export interface DepChildren { children: DepNode[]; total?: number; truncated?: boolean; error?: string }

export type ToolState = 'ok' | 'missing' | 'incompatible' | 'outdated' | 'installed_not_on_path' | 'installed_unconfigured' | 'version_unknown' | 'detection_failed' | 'not_required';
export interface ToolStatus { id: string; label: string; required: boolean; range: string | null; required_by: { reason: string; source: string; range: string | null }[]; state: ToolState; version: string | null; location: string | null; on_path: boolean | null; detail: string; note?: string; restart_needed?: boolean; path_added_to_session?: string[] }
export interface ToolchainReport { tools: ToolStatus[]; winget: ToolStatus; platform: string; ready: boolean; blocking: string[]; setup_order: string[] }
export type PlanStep = { type: 'run'; program: string; args: string[]; env: Record<string, string>; display: string } | { type: 'download'; tool: string; url: string; display: string } | { type: 'open'; url: string; display: string };
export interface InstallPlan { tool: string; label: string; required: string; available: boolean; unavailable_reason: string | null; mechanism?: string; source?: { name: string; url: string }; proposed?: string; destination?: string; network: boolean; admin: boolean; changes: string[]; restart: string; prerequisites: string[]; steps: PlanStep[]; command: string }

export interface RemoteEntry { name: string; path: string; type: 'file' | 'dir' | 'symlink' | 'submodule'; size: number }
export type RemoteContents =
  | { kind: 'dir'; path: string; entries: RemoteEntry[] }
  | { kind: 'file'; name: string; path: string; size: number; text?: string; binary?: boolean; too_large?: boolean; html_url: string; note?: string }
  | { kind: 'other'; type: string; name: string; html_url: string; note: string };

export interface ExtTheme { id: string; name: string; base: 'vs' | 'vs-dark' | 'hc-black'; colors: Record<string, string> }
export interface ExtInfo { id: string; name: string; version: string; license: string; description: string; enabled: boolean; themes: ExtTheme[]; fileAssociations: { extension: string; language: string }[]; snippets: { language: string; prefix: string; body: string; description: string }[] }
export interface ExtList { folder: string; exists: boolean; extensions: ExtInfo[]; rejected: { folder: string; reason: string }[]; allowed_licenses: string[]; languages: string[]; unsupported: string[] }
