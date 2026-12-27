# Owner acceptance findings

Tested build: `ffb2f55b7abeb4c751989cb90e8435ad9ea75b8c`. Owner desktop testing, 2026-12-27. PR #1 remains unmerged. Findings are recorded for consolidated review; recording does not authorize implementation.

## UI-01 — Authentication token type selection

- Status: Open; non-blocking usability improvement.
- Observed: Settings > GitHub Connection accepts classic and fine-grained token formats, but the Create a token on GitHub button opens the classic token creation page with `repo` and `workflow` scopes preselected. There is no token-type selector in the application. The owner can navigate manually to fine-grained tokens in the browser.
- Owner feedback: “the app does not let you select it from a drop down which is ok but not ideal”.
- Proposed improvement: Provide a token-type dropdown with Fine-grained token (recommended) and Classic token options. Open the corresponding GitHub token creation page in the external browser and show appropriate permission guidance for the selected type. Preserve secure token entry and Windows Credential Manager storage.
- Acceptance: Both options open their corresponding GitHub pages, instructions match the selected token type, and no token is exposed or stored insecurely. Existing authentication behavior remains functional.

## BUG-01 — Console windows flash and steal keyboard focus (BLOCKING)

- Status: **Fix implemented and verified by automated native Windows testing; awaiting owner re-test** (see acceptance matrix for scope and limits). Tested build: `ffb2f55b7abeb4c751989cb90e8435ad9ea75b8c`. Reported 2026-12-27.
- Owner observations: portable startup and CindrixData creation passed; fine-grained GitHub authentication passed; private repository discovery passed; authenticated private repository cloning passed. After cloning, repeated transient Windows console windows appeared and disappeared, stealing keyboard focus and interfering with typing in other applications. Disabling "Auto-refresh repository status" made it worse. The owner had to shut the application down. Further acceptance testing was blocked.
- Required remediation (owner): record the finding; identify the actual subprocesses responsible without assuming polling is the sole cause; audit all Windows subprocess creation paths (Git, credential helpers, askpass, background refresh, configuration checks, child processes); ensure background subprocesses cannot show console windows or steal focus; investigate duplicate polling, overlapping operations, runaway retries and refresh scheduling, and verify disabling auto-refresh stops scheduled refreshes; preserve authentication, error reporting and cancellation; add regression coverage; perform native packaged Windows testing with a mapped repository (auto-refresh on and off, manual refresh, Git operations); explicitly verify no console windows and no focus theft during sustained operation (process survival is insufficient); update the acceptance matrix and produce a replacement portable executable with exact commit provenance. Do not change repository visibility, create another repository, merge PR #1 or modify unrelated functionality. Preserve the owner's test repository and data.

### Root-cause analysis (from code audit of build ffb2f55)
1. **Un-flagged Git probe on every operation.** `Service::runner()` called `GitRunner::discover()` for every Git operation. `discover()` ran `git --version` through `Command::new(..).status()` **without `CREATE_NO_WINDOW`**; only the main `GitRunner::run` path set the flag. From a GUI-subsystem process each probe created a visible console window. Status polling, `mapping.list` (which summarises every mapped repository in parallel) and every command therefore flashed windows, several at a time with multiple mapped repositories (clone adds one).
2. **Feedback loop through window focus.** The UI registered a `focus` listener that called `refreshStatus()` unconditionally. A flashing console steals focus; when focus returned to the app the listener fired, ran Git again, and produced another flash: a self-sustaining loop.
3. **Auto-refresh setting did not govern the focus path.** The `focus` listener ignored the Auto-refresh preference, so disabling it removed the (throttling) 5 s timer but not the focus loop, which explains "worse when disabled".
4. **No overlap protection.** Refreshes were not single-flight or rate-limited.
Other subprocess sites audited: the Git runner (flagged), the askpass helper (the application's own GUI-subsystem exe, started by Git with Git's hidden console), opener/reveal (deliberate, user-initiated), test-only `icacls`. No other process creation exists in non-test code.

### Fix
- All process creation goes through `cindrix_git::hide_console` (CREATE_NO_WINDOW); `discover()` is cached for the life of the process (a missing Git is re-checked at most every 30 s) so routine operations launch no probe.
- UI: automatic refresh (timer and window focus) is a single guarded path that honours the Auto-refresh setting, is single-flight and rate-limited (4 s). Manual refresh is unaffected.
- Regression coverage: `cindrix-git/tests/subprocess_policy.rs` (every spawn site must hide the console; discovery must not re-probe), and `tests/e2e/bug01.mjs` (native packaged-app run with a desktop window/foreground monitor, positive control, auto-refresh on/off and manual refresh).
