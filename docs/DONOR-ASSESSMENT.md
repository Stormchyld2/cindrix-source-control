# LithoMark donor assessment, implementation decision and owner approval

## Owner approval
On 2026-12-27 Jason (repository owner) accepted this donor assessment and approved the recommended **independent implementation approach**: build a new, reusable, host-independent Git engine; carry forward only useful architectural and design patterns; do not copy defective donor code or introduce uncleared third-party code; address every identified donor defect through the new architecture with regression tests; do not modify LithoMark or any other Cindrix repository. The approval authorizes the approach only. Final application acceptance remains subject to independent verification and owner testing.

## Decision
The donor Git code is small and unfit as a core. It was **not copied**. The engine in `crates/cindrix-git` was written new. Only ideas were reused: argument-array invocation with an explicit working directory, a "not a repository" probe, init/remote-add/fetch command shapes, the status-card/empty-state UX idea, and the JSON-file-with-version write pattern. The Kindling-imported `staging.rs` and the arbitrary-command terminal were not used. No LithoMark CSS tokens, icons or fonts were taken (design tokens come from the owner-approved mockups).

## Provenance limits (as verified by the inspection thread)
- Authorship of the four donor files was verified from commit history and a search of upstream Kindling only; no other provenance is visible. LithoMark has no LICENSE file.
- Anything imported from upstream Kindling (MIT, Copyright (c) 2025 Josh Smith) would need the MIT notice retained; none of it is in this repository.
- `tauri-plugin-mcp` (no licence) was excluded.
- Donor behaviour was exercised on Linux Git only, never natively on Windows.

## Donor defect to regression test map
| # | Donor defect | Regression test (all run in CI, Linux and native Windows) |
|---|---|---|
| 1 | `status --short` text parsing: non-ASCII paths escaped, renames free text | `cindrix-git/tests/engine.rs::status_models_staged_unstaged_deleted_renamed_and_unicode` (porcelain v2 `-z`, `café ü.txt`) |
| 2 | `add -A` on commit; no staged/unstaged model | `engine.rs::commit_only_staged_never_add_all`; UI e2e step "commit only staged files" in `tests/e2e/flows.mjs` |
| 3 | Silent origin repoint; credentials echoed in remote URL | `engine.rs::remote_never_silently_repointed_and_urls_redacted`; `cindrix-git` redaction unit tests |
| 4 | Hardcoded push/pull, no divergence handling, rejected push seen as Ok | `engine.rs::push_pull_fetch_divergence_conflict_resolution_flow` (typed `PushRejected`, divergent pull), `sync_publishes_then_stops_when_behind_on_conflict` |
| 5 | Failures as Ok with exit code; no typed errors, cancellation or timeout | typed `GitError`/`ApiError` asserted throughout; `engine.rs::cancellation_and_no_hang_without_credentials`; `hook_failure_is_typed_and_commit_not_created`; `identity_missing_is_typed` |
| 6 | Blocking calls, credential prompts can hang, no validation, no mutation lock | `engine.rs::cancellation_and_no_hang_without_credentials`, `rejects_path_escape_and_option_injection`; runner sets `GIT_TERMINAL_PROMPT=0`, serialises mutations, `CREATE_NO_WINDOW` on Windows (no automated console-flash test: GAP) |
| 7 | Arbitrary-command terminal | `cindrix-core/tests/service.rs::donor_regression_no_arbitrary_command_operation_exists` |
| 8 | One-page UI, no Changes/History/Branches/Actions/Releases/diff/conflicts/tags | Implemented new; see `docs/ACCEPTANCE-MATRIX.md` |

## Full donor findings (verbatim from the read-only inspection thread)

### Original findings document

Repo: Stormchyld2/LithoMark (private, no LICENSE file, no declared licence in GitHub metadata)
Branch: `migration/kindling-foundation` @ `96e640cf7eb88cc5c0b586d5b946d09337ee0a99` (813 commits, 532 files). `main` @ 222774bf has none of this.
Nothing in LithoMark was modified. Nothing was pushed to cindrix-source-control.

## 1. What exists (all of the Git code is small)
| Path | Blob | Lines | Commits (all 2026-09-29/10-08, author Jason Williams = Stormchyld2) |
|---|---|---|---|
| src-tauri/src/commands/system_tools.rs | bce48c83 | 198 | f50a16e (add), 4330304 |
| src/lib/components/GitWorkspace.svelte | 9a92f11b | 174 | b6cfc86, ba7f773 |
| src/lib/components/GitWorkspace.test.ts | 16a67ddf | 54 | 313f007 |
| src-tauri/src/project_registry.rs | b9fa5130 | 189 | cd986cd, 3e2a0b0, 5a21387 |
Registered in lib.rs (6cbc598) and App.svelte (c9da924). There is NO GitHub REST code, no credential storage, no Octokit/keyring/git2 anywhere on the branch (searched files and full history with pickaxe). Everything else Git-related in the branch is architecture prose in docs/.

## 2. Reuse rights
- The four files above were first committed by Jason Williams (Stormchyld2's GitHub noreply id 176687889) AFTER the 2026-09-26 Kindling import, and none of those paths/identifiers exist in upstream smith-and-web/kindling (GitHub code search: 0 hits for system_tools, GitWorkspace, project_registry). Conclusion: owner-authored, so Jason can license them into cindrix-source-control. Limit: I verified authorship from history and upstream search only; I cannot see any other provenance.
- Upstream Kindling is MIT, "Copyright (c) 2025 Josh Smith" (smith-and-web/kindling LICENSE). Anything imported in bd7efa2 (e.g. src-tauri/src/commands/staging.rs, blob b65ded3f, atomic file replace) is Kindling code: copying needs the MIT notice retained. Recommendation: do not copy staging.rs; write an independent atomic-write helper (project_registry.rs `write` already shows the same idea, owner-authored).
- Kindling's licence excludes Press design system, brand artwork, icons, DESIGN_GUIDE.md. Do not take any LithoMark CSS tokens (--color-*), icons or fonts. GitWorkspace.svelte only references CSS variables, no assets.
- LithoMark itself has no LICENSE file (package.json says MIT, Cargo.toml has none). Not an obstacle for the owner's own files; it would matter for anything else.
- Unclear / not cleared: tauri-plugin-mcp (no licence, dev-only). Not relevant; exclude.

## 3. SQL / writing dependencies
- The four Git files have no SQL or writing dependency. (27 other files on the branch use rusqlite; none are these.)
- project_registry.rs is tied to LithoMark project.yaml identity (`verified_project_root`, `project_discovery`, models::Project). Not reusable as is. The pattern (JSON file, version field, deny_unknown_fields, stage + rename-swap with rollback, never delete user dirs on forget, corrupt index left untouched) is worth re-implementing for the repository-to-folder mapping; keyed by canonical path/remote not project UUID.
- GitWorkspace.svelte depends on LithoMark `Project` type, `lucide-svelte`, direct `invoke`, CSS vars. Svelte 5 runes ($props/$state/$derived/onclick) are compatible with Svelte 5.

## 4. How complete / correct is it (I compiled the Rust functions and ran them against real git on Linux)
Harness: evidence/donor-git-behaviour-harness.rs. Results:
- Works: repo probe, init, add origin, commit all, push to a local bare remote, fetch/pull basic. Donor vitest GitWorkspace.test.ts passes (1 test; mocked invoke, proves nothing about Git).
- NOT native-Windows verified. Linux git only.
Defects that make it unfit as a core (must be redesigned, not patched):
1. `git status --short` text lines: non-ASCII paths come back quoted/octal-escaped ("caf\303\251 \303\274.txt"); renames are free text. Needs `status --porcelain=v2 -z --branch`.
2. No staged vs unstaged model. `git_commit_all` runs `add -A` first: it committed an unrelated untracked file and ignored what I had staged. Violates the spec (commit only staged changes).
3. `git_set_origin` silently repoints an existing origin (spec: never silently repoint), and the status returns the raw remote URL including embedded credentials (`https://user:SECRET@...` was echoed back). Must redact.
4. Push is hardcoded `push -u origin HEAD`; pull is bare `pull` and fails on divergence with exit 128 ("Need to specify how to reconcile"); rejected push surfaces only as Ok result with exit 1. No ahead/behind, no upstream info.
5. Failures are returned as Ok(CommandResult) with nonzero exit code; no typed errors, no cancellation, no timeout.
6. Calls blocking std::process::Command inside async fns (blocks the runtime). No GIT_TERMINAL_PROMPT=0 / credential-prompt handling (can hang), no GIT_OPTIONAL_LOCKS, no hook/filter policy, no CREATE_NO_WINDOW on Windows (console flash), no serialization of mutations, no path/ref validation, `command` is string-joined for display only.
7. `run_project_terminal_command` (PowerShell -Command / sh -lc with arbitrary string) is the "integrated terminal". Spec forbids arbitrary command execution and requires no terminal. DO NOT import it or TerminalWorkspace.svelte.
8. UI is one page of cards (repo, remote, commit-all, fetch/pull/push, raw output pane). None of Changes/History/Branches/Actions/Releases/diff/conflicts/tags exist.

## 5. Net recommendation
Reusable as ideas/starting text, small: argument-array invocation with current_dir, absolute-path root check, "not a repository" probe, init/remote-add/fetch command shapes, the status-card/empty-state UX idea, and the registry write pattern. Everything else must be built new (spec-driven Rust Git engine, porcelain v2 parser, GitHub REST, Windows Credential Manager, typed bridge, mockup-based UI). The donor saves perhaps a day, not the core. Copies of the four files plus the harness are alongside this file in /mnt/project-files/donor-recovery/ (source/ is marked as owner-authored, reference only; do not commit staging.rs-derived code).
