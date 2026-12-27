# Acceptance matrix and verification evidence

Legend: **WIN** = passed on native Windows (GitHub-hosted `windows-latest`, Git for Windows 2.56.1) in CI run [52039348349](https://github.com/Stormchyld2/cindrix-source-control/actions/runs/52039348349) at commit `1868d113a3a47178254b21f88ea8233cf9b66bdb` (the run that built the packaged exe; later commits only touch docs, the matrix and eager creation of the data folder).
**LIVE** = passed against the real GitHub REST API from CI using the job token on this repository. **PRIV** = genuinely needs a private repository. **OWNER** = needs the owner's desktop. **LNX** = passed on Linux only. **GAP** = not verified. Passing CI is evidence, not owner acceptance.

| Requirement (spec: Acceptance and verification) | Status | Evidence / limitation |
|---|---|---|
| Initialize / open / clone | WIN | Engine (18 tests) and service tests on real Git; UI clone dialog e2e on Linux only. |
| Dynamic repository selection | LIVE (public repo) | `get_repo`, `list_branches` against the real API. Listing a user's **private** repositories needs a personal token: PRIV/OWNER. |
| Authentication | Partial | Real API accepted the job token; a bad token maps to Unauthorized without leaking it (LIVE). Personal-token entry, Credential Manager storage with a real PAT, and device flow: OWNER (device flow not exposed). |
| Remembered mappings, restart persistence | WIN | Store and service restart tests. |
| Offline edit / status / stage / commit / history | WIN | Engine + UI e2e (commit only staged files, nothing published). |
| Push / pull / fetch / sync | WIN (local bare remotes) | Engine tests, e2e explicit push. Pushing to github.com with app-token askpass transport: PRIV/OWNER (needs a personal token). |
| Divergent branches, conflict resolution | WIN | Engine test plus UI e2e that resolves a real merge conflict via the conflict editor and asserts nothing is published. |
| File restore, destructive-op safeguards | WIN | Service refuses unconfirmed discard; e2e checks it. |
| Tags | WIN (local, explicit push) | Real Git tag tests. Pushing a tag to GitHub not run (would modify repo refs). |
| Releases | LIVE | Draft prerelease create, asset upload, list, download, edit, delete against the real API; existing releases verified unchanged. Publishing a non-draft release deliberately not run (would create a public tag). |
| Workflow monitoring, jobs, logs, artifacts | LIVE | Runs, jobs, job log and artifact zip download (and never-overwrite) against this repository's real CI runs. |
| Workflow dispatch | GAP (blocked) | GitHub only dispatches workflows present on the default branch; `main` has none until PR #1 merges. Input validation and request shape are mock-tested only. Re-test after owner acceptance and merge. |
| Failure / permission handling | Partial | Typed errors tested (offline, unauthorized, rate limited, hooks). Windows permission denial not exercised. |
| Credential redaction | WIN | Redaction tests; secrets never in argv by design; bad-token error checked not to leak. |
| Windows Credential Manager | WIN | `windows_credential_manager_roundtrip` passed natively. |
| No unintended publication | WIN | e2e asserts remote HEAD unchanged after local commit and after conflict resolution. |
| No data loss | Partial | Never-overwrite downloads, forget-mapping keeps files, corrupt settings preserved; no fault-injection run. |
| No SQL dependencies | WIN | None in Cargo.lock / package.json. |
| Packaged exe launch | WIN (automated, hard-fail) | Release exe launched in portable mode on a real Windows desktop session; stays alive 15 s with window titled "Cindrix Source Control"; CI **fails** if `CindrixData` is not created or not writable; screenshot saved as CI artifact `launch-check-<sha>`. Human look-and-feel testing: OWNER. |
| Data folder initialization (review of 6d0dbed) | WIN | `cindrix-store::ensure_data_dir` creates and write-probes the folder, never falls back to another location, never touches existing data, returns actionable errors; the host shows them in an error dialog and exits, and the main window is created only after the check passes. Tests: success, existing directory with data preserved, invalid paths (target is a file, parent is a file, empty path, illegal characters on Windows), permission denied (Unix mode bits; native Windows deny-ACL via `icacls` passed in CI). |
| Settings persistence across restarts (packaged app) | WIN | `tests/e2e/packaged.mjs` drives a release build of the same commit (identical except test-only WebView2 debug-port window arguments, because WebView2 ignored the environment-variable route): changes a setting in the real UI, kills the app, relaunches, reads it back in the UI and in `settings.json`; a pre-existing file in `CindrixData` is preserved; with `CindrixData` replaced by a file the app does not start, the file is untouched and nothing is created under `%APPDATA%`. 3/3 steps passed. |
| Standalone vs embedded host contracts | Standalone only | Codex host adapter not implemented (Codex repo untouched by instruction). |

## Known limitations
Donor-defect regression map: see [DONOR-ASSESSMENT.md](DONOR-ASSESSMENT.md). Placeholder logo; no update check; no Actions test-result panel; no syntax highlighting; frontend unit tests are minimal; UI e2e covers a small number of flows.
