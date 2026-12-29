# Implementation architecture

Reusable parts are host-independent so Cindrix Codex (and later Imprint) can embed them without forking.

| Layer | Location | Notes |
|---|---|---|
| Git engine | `crates/cindrix-git` | Drives the installed `git` executable. Argument arrays only (no shell), hardened `-c` options, `GIT_TERMINAL_PROMPT=0`, per-repository mutation lock, timeout and cancellation, output redaction, path/ref/URL validation. |
| Credentials | `crates/cindrix-credentials` | Windows Credential Manager (generic credentials, `CindrixSourceControl/` prefix) via `windows-sys`. Non-Windows builds refuse to store. |
| Settings | `crates/cindrix-store` | JSON files, atomic write, corrupt file moved aside, newer schema refused, no secrets. Portable mode when `cindrix-portable.flag` sits next to the exe (data in `CindrixData`). |
| GitHub | `crates/cindrix-github` | REST only: repositories, workflows, dispatch (validated against declared inputs), runs, logs, artifacts, releases and assets. Token is not forwarded across redirects. |
| Service | `crates/cindrix-core` | One JSON operation surface `Service::call(op, args, op_id)` with a typed `ApiError`. |
| Host (standalone) | `src-tauri` | Tauri 2 shell: window, native pickers, open-URL, reveal. Exposes `sc_call` and `sc_cancel`. `sc-devserver` is a loopback HTTP bridge used by tests only. |
| UI | `src/` | Svelte 5 + TypeScript. Host contracts in `src/lib/host/types.ts` (`Bridge`, `HostAdapter`: active project, path pickers, unsaved-work confirmation, notifications, settings). A Codex host supplies its own adapter. |

## Security and trust boundaries
- No SQL or SQLite anywhere (JSON + filesystem only).
- Tokens go to Git through `GIT_ASKPASS` (the app exe re-invoked with `--askpass`) with values in the environment, never argv, and `credential.helper` blanked. Tokens never appear in settings, logs, errors or process arguments (`redact()` covers URL credentials and GitHub token shapes).
- Nothing publishes automatically: commit is local; push, tag push, release and dispatch are explicit user actions.
- Destructive operations (discard, restore, revert, delete branch, remove mapping keeps files) require a `confirmed` flag enforced in the service, not only the UI.
- Repository hooks, filters and credential helpers are Git behaviours the user already trusts when running Git in that repository; hook failures are reported as typed errors. The application never offers an arbitrary-command terminal.
- Remotes are never silently re-pointed; changing a URL is an explicit confirmed action.

## Donor recovery
Full findings, decision, provenance limits, owner approval and the defect-to-test map: [DONOR-ASSESSMENT.md](DONOR-ASSESSMENT.md).

LithoMark `migration/kindling-foundation` was inspected read-only (findings: owner-authored, small, unfit as a core: `add -A` commits, `status --short` parsing, silent origin repointing, blocking calls). The engine was rebuilt; only ideas were reused (argument arrays, atomic JSON write). Nothing was copied, no donor code was modified, and the Kindling-imported file was not touched.

## Development workflow
`bash tests/e2e/seed.sh <dir>` builds real repositories with bare remotes; `node tests/e2e/flows.mjs` runs the built UI against the real Rust service via Playwright. CI (`.github/workflows/ci.yml`) runs everything on Linux and native Windows and uploads the portable build.
