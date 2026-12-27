# Acceptance matrix and verification evidence

Legend: **WIN** = passed on native Windows (GitHub-hosted `windows-latest`, Git for Windows 2.56.1) in CI run [51995383295](https://github.com/Stormchyld2/cindrix-source-control/actions/runs/51995383295) at commit `27d0317ee0daa25ce3df088894889d5316131b6d`. **LNX** = passed on Linux only. **GAP** = not verified. Passing CI is evidence, not owner acceptance.

| Requirement (spec: Acceptance and verification) | Status | Evidence / limitation |
|---|---|---|
| Initialize / open / clone | WIN (engine, service) | `cindrix-git` engine tests (18) and `cindrix-core` service tests (4) on real Git. UI clone dialog: LNX e2e only. |
| Dynamic private repository selection, authentication | GAP | GitHub client tested against a local mock server (WIN). No controlled private GitHub test remote yet; real token login not exercised. Device flow not exposed. |
| Remembered mappings, restart persistence | WIN | Store and service restart tests. |
| Offline edit / status / stage / commit / history | WIN | Engine + UI e2e (commit only staged files). |
| Push / pull / fetch / sync | WIN (local bare remotes) | Engine tests and e2e explicit push. Not against github.com. |
| Divergent branches, conflict resolution | WIN (engine) | Engine test: base/ours/theirs, resolve, continue/abort. UI conflict editor: e2e flow resolves a real merge conflict through the UI ("Use both" / "Mark resolved") and asserts nothing is published; passes on Linux, Windows result recorded after the next CI run. |
| File restore, destructive-op safeguards | WIN | Service refuses unconfirmed discard; e2e checks it. |
| Tags / releases | WIN (tags local/push), GAP (GitHub releases) | Tag tests on real Git; release REST calls mock-tested only. |
| Workflow dispatch, monitoring, logs, artifacts | GAP (real GitHub) | Mock-server tests only; spec forbids treating these as native evidence. |
| Failure / permission handling | Partial | Typed errors tested (offline, unauthorized, rate limited, hooks). Permission denial on Windows not exercised. |
| Credential redaction | WIN | Redaction unit tests; secrets never in argv by design. Askpass transport not yet exercised against an authenticated remote. |
| Windows Credential Manager | WIN | `windows_credential_manager_roundtrip` passed natively. |
| No unintended publication | WIN | e2e asserts remote HEAD unchanged after local commit. |
| No data loss | Partial | Never-overwrite downloads, forget-mapping keeps files, corrupt settings preserved; no fault-injection run. |
| No SQL dependencies | WIN | Cargo.lock / package.json contain none. |
| Portable executable | WIN (built) | Artifact `CindrixSourceControl-portable-<sha>`; **launch of the packaged GUI on a real desktop has not been verified by a human or automation.** |
| Standalone vs embedded host contracts | Standalone only | Codex host adapter not implemented (out of scope: Codex repo untouched). |

## Known limitations
Donor-defect regression map: see [DONOR-ASSESSMENT.md](DONOR-ASSESSMENT.md). Placeholder logo; no update check; no Actions test-result panel; no syntax highlighting; frontend unit tests are minimal; UI e2e covers a small number of flows.
