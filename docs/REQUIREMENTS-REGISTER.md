# Requirements register and development log

Source of requirements: the owner's brief (2026-12-26), the Owner-Authorized Continuous Development Directive (2026-12-28), the Owner-Approved IDE Interface Architecture Amendment (2026-12-28, [full text](INTERFACE-ARCHITECTURE-AMENDMENT.md)), and the owner acceptance findings ([OWNER-ACCEPTANCE-FINDINGS.md](OWNER-ACCEPTANCE-FINDINGS.md)).

Status words: **Done** = implemented and covered by automated tests that passed. **Done, needs owner check** = implemented and tested, but the thing that matters (real GitHub account, real monitors, real use) only the owner can confirm. **Partial** = some of it is built; the gap is stated. **Not built** = nothing exists. No row is claimed as owner-accepted; only the owner can accept.

## Directive packages

| Package | Status | What exists | What does not |
|---|---|---|---|
| §2 Documentation reconciliation | Done | README rewritten as a beginner guide for implemented features only; this register; [ACCEPTANCE-MATRIX.md](ACCEPTANCE-MATRIX.md); [TEST-RESOURCES.md](TEST-RESOURCES.md); amendment placement log | — |
| §3 Remediation (3.1–3.12) | Done, needs owner check | Git failure classification (offline, network, auth, insufficient permissions, repo access, branch protection, remote rejection, with friendly messages); remote tag states/fetch/delete; release targets (branch/tag/verified commit); "latest" and edit-dirty-state fixes; artifact states; notification history with de-duplication and auto-dismiss; token-type selector (UI-01); diff no longer flashes; status no longer goes stale after local changes; honest sync summary | Behaviour against a real GitHub account is owner-verified only; BUG-02 valid-token path still needs the owner's re-test |
| §4.1 Header | Done | 56 px header with the owner's logo (downscaled derived copy; original untouched) | — |
| §4.2 Launch maximized | Partial | Window configured `maximized: true`; packaged-exe check asserts a maximized first and second launch | Result of the CI packaged check is recorded in the matrix once the run finishes |
| §4.3 Workspace card, Switch Workspace | Done | Card bottom-left (expanded), layers icon (collapsed), centered modal with search, active badge, add | — |
| §4.4 Resolutions | Done (browser) / needs owner check (native scaling) | 8 sizes covering 100/125/150 % scaling: no horizontal overflow, nav on screen, floating panels clamped | Real Windows DPI scaling on the owner's monitors |
| Amendment (collapsible nav, icons, layout) | Done, needs owner check | Collapsed-by-default 56 px nav, approved Lucide icons, labels/Workspace card when expanded, persisted preference; see placement log in the amendment | Items 12 (multi-monitor) not built as designed; see below |
| §5 Repository management | Done (test double) | Unified create modal (local / GitHub / both / template), visibility change with read-back, branch rename (local + separate typed-confirmed GitHub rename) | GitHub-side calls verified against a mock GitHub only; no live repository was created or modified |
| §6 IDE architecture, donor assessment | Done | [IDE-DONOR-ASSESSMENT.md](IDE-DONOR-ASSESSMENT.md): Monaco, markdown-it, DOMPurify adopted; xterm.js/portable-pty deferred; Theia, CodeMirror, wholesale Code-OSS not adopted; Imprint inspected (nothing reusable) | — |
| §7 Files page | Partial | Explorer (lazy tree, create/rename/move/delete with recoverable trash, Git status letters), tabs, H/V split, maximize/restore, Monaco (line numbers, folding, minimap, bracket matching, auto-indent, multi-cursor, find/replace, undo/redo, syntax colouring), repository-wide search and replace, unsaved indicators, buffer recovery, external-change detection, file history and load-version, diff vs last commit, layout persistence and named layouts | Remote (GitHub-only) browsing; user-configurable fonts and keyboard-shortcut editing (Monaco defaults only); modular language packs (§7.3: only Monaco's built-in languages; no Svelte grammar); folder-level history |
| §7.1 Markdown | Done | Editor / split / preview modes, live update, adjustable panes, two-way synchronized scrolling, GFM tables and task lists, relative images and links, anchors, offline (remote images not fetched), sanitized HTML | Pagination and PDF export (explicitly out of scope) |
| §7.2 Image viewer | Partial | Zoom, fit, actual size, dimensions | Image insertion workflow and release-asset integration |
| §8 Commit workflow | Done | Editor **Commit…** (saves, opens Changes with the file selected, stages nothing); **Commit Locally**; **Commit & Push** (commit failure never pushes; push failure keeps the commit and allows retry) | — |
| §9 Environment page | Partial | Manifest/lockfile detection (Node, Cargo, Python), package-manager inference with reason, direct-dependency table with declared/locked/installed, warnings, explicit tool checks, remediation only after an exact-command confirmation | Full transitive tree; native prerequisite checks other than WebView2 (no MSVC Build Tools check) |
| §10 Code Testing page | Done | Working-directory selector, detected scripts (npm/pnpm/yarn, Cargo, Python pytest/unittest) by category, declarative saved tasks, ordered sequences with stop-on-failure, "pre-release validation" sequence builder, results per step | Task definitions are stored in the app's data folder, not in the repository (deliberate) |
| §11 Terminal / Output / Problems | Partial | One native process service (PowerShell, cmd, Git Bash, sh; cancel, exit code, elapsed time, process-tree kill, secret masking, ANSI stripping, never auto-run, confirmation gate for modifying commands); Terminal (line based), Output, Problems (parsers for tsc, svelte-check, cargo, ESLint, generic file:line:col) as docked tray or floating modeless windows; processes survive hiding, docking and a page reload | PTY/ConPTY and xterm.js (full-screen programs); native secondary windows and multi-monitor placement; language-server diagnostics |
| §12 Shared context, optional modules | Partial | Shared stores for layout, documents, processes and tasks; Files, Environment, Code Testing and panels switchable in Settings without deleting data | Shared context across the future plugin/extension layer |
| §13 Testing-resource inventory | Done | [TEST-RESOURCES.md](TEST-RESOURCES.md) with exact cleanup commands; nothing deleted | — |
| §14 Beginner guide | Done | README sections 1–20, with a "not built yet" list | — |
| §15 Verification | See [ACCEPTANCE-MATRIX.md](ACCEPTANCE-MATRIX.md) | | |
| §17 Final delivery | In the final report | | |


## Remediation directive (2026-12-31): Owner Acceptance Remediation and Approved Functionality Completion

Reconciled with the records above; extends rather than replaces them. Findings and statuses: [OWNER-ACCEPTANCE-FINDINGS.md](OWNER-ACCEPTANCE-FINDINGS.md) (R2-01 to R2-13). Evidence: [ACCEPTANCE-MATRIX.md](ACCEPTANCE-MATRIX.md). Omission from this table is not cancellation: every earlier package above stays in force.

| Directive § | Status | What exists | What does not / limit |
|---|---|---|---|
| §4 Repository identity and mapping | Done, needs owner check | Identity from the live remote URL; multiple workspaces per remote; one rule for every screen; stored mappings reconciled and persisted; per-row Open on GitHub; clone dialog lists all repositories with "On this computer ×N" | Real renamed-folder clone on the owner's machine |
| §5 Branches | Done (test double), needs owner check | Rename Branch button + context menu; prune + `ls-remote` verification on fetch; neutral unchanged name; separate local/GitHub outcomes with retry | Live GitHub rename not exercised |
| §6 Layout | Done, needs owner check | Dock row below a scrollable page region; IDE pages only; `#080E16` | Native DPI/second-monitor behaviour |
| §7 IDE context menus | Done | Explorer (file/folder/background), editor, tab, terminal, Problems | Language-server dependent items (Quick Fix, rename symbol) are shown disabled with the reason |
| §8 Dependency analysis | Done | Cargo workspace aware graph, lockfile resolution, npm/pnpm/yarn, expandable tree | Cargo features resolution and `cargo tree`-exact duplicate analysis are not attempted (documented in the UI as "from lockfile") |
| §9 Toolchain provisioning | Done on Linux incl. real isolated Rust install; Windows installs plan-tested | Detection beyond PATH, states, requirements, confirmation dialog, verified downloads, PATH refresh, guided order, locked project installs, post-install verification | winget/MSVC/WebView2/Node/Git installers are not executed in CI (they change the machine). Runner-preinstalled toolchains are **not** clean-machine proof |
| §10 Code Testing | Done | Preserved; prerequisite banner linking to Environment | — |
| §11.1 Terminal | Done on Linux; Windows ConPTY pending native run | portable-pty + xterm.js, sessions, split, find, context menu | — |
| §11.2 Native panels | Built; native behaviour needs owner check | Tauri secondary windows sharing the service; bounds remembered; off-screen recovery | Automated native multi-monitor testing is impossible on a hosted runner |
| §11.3 Remote browsing | Done (mock GitHub) | Files > GitHub, read-only | Real private repository |
| §11.4 Editor configuration | Done | Settings > Editor | Fonts are not bundled; availability is probed |
| §11.5 Language/plugin architecture | Done (declarative) | [LANGUAGE-AND-EXTENSION-ARCHITECTURE.md](LANGUAGE-AND-EXTENSION-ARCHITECTURE.md) | No code extensions, no LSP, no marketplace, by design |
| §12 Other findings | Re-verified, no regression | Full Rust and end-to-end suites re-run | Anything needing the owner's GitHub account |
| §13 Verification | See matrix | | |
| §14 Documentation | Done | README guide for every new control; this register; matrix; findings; donor assessment; architecture | — |

### Development log (remediation round)

| Commit | Change |
|---|---|
| bb3360f | Repository identity from live remote URL; reconcile stale mappings; multi-workspace clone list |
| 11ef3b6 | Fetch prunes and verifies; branch rename UX; ContextMenu component |
| 97fc891 | Layout: dock row, IDE-only, `#080E16` |
| e3c0f96 | IDE context menus; `fs.copy` |
| 090e1b3, f8f9252 | Dependency graph and expandable tree |
| 3fb73b3 | Toolchain provisioning |
| 36aac52 | Code Testing prerequisite banner |
| f2cae66 | Interactive terminal (PTY + xterm.js) |
| d3b1a10 | Native detached panel windows |
| 6435138 | Read-only remote repository browsing |
| 59aa34d | Editor configuration |
| f1b4105 | Declarative editor extensions |

### Consequential mistake in this round (AMF seven-question analysis)

**Failure id (local, not in the AMF register):** R2-AMF-01 — installer test ran against the real toolchain folders.

1. **What did I do?** While writing the first "real Rust install" test I passed the sandbox environment (`CARGO_HOME`, `RUSTUP_HOME`) to `proc.start` as an array of pairs. The service reads that argument as an object, so the variables were silently ignored and `rustup-init` ran against the container's real `~/.rustup` and `~/.cargo`. The installer printed "existing rustup settings" and updated components before I noticed.
2. **Why?** Observable: the plan builder emitted the array form and the test did not check that isolation had taken effect before running an installer. Inferred (not established): I trusted the shape of the data I had just written instead of the shape the consumer accepts.
3. **Assumption/tendency:** that an unvalidated argument "obviously" has the shape I intended; and that a test named "isolated" is isolated.
4. **Previously identified?** Unknown. The AMF correction register copy available to me (BCR-0001 to BCR-0004) has no record on environment isolation; BCR-0003 (incomplete work reported complete) is related in spirit because the first pass looked finished. Recurrence history is therefore unknown, not "first occurrence".
5. **Principle:** before executing anything that modifies a machine, prove the isolation boundary holds; do not infer it.
6. **Preventive action (done):** the plan emits `env` as an object; the test asserts that `CARGO_HOME` and `RUSTUP_HOME` start with the sandbox path **before** any installer runs; the service still ignores a non-object `env` (open improvement: reject it in `proc.start`).
7. **Verification:** the isolation guard is part of `crates/cindrix-core/tests/toolchain.rs`; the test passed after the fix (9 s) with the sandbox paths. Consequence of the original mistake: confined to the ephemeral development container (rustc and cargo still worked; some components were refreshed); no owner machine, repository or credential was touched. Effectiveness of the correction is **unverified** beyond this one test.

### AMF revision used for this round
Same copy as above (coordinator-provided `/mnt/project-files/amf/`, repository main branch at an unrecorded commit; hashes in the evidence table above). The AMF repository itself is outside this session's GitHub scope, so the exact revision could not be established and equality with the repository's current main is **unverified**. This limitation is disclosed here and in the final report.

## Standing constraints (unchanged)

No SQL/SQLite anywhere (lockfiles checked); no automatic remote publication; destructive operations need confirmation; no plaintext secrets in logs, settings or process arguments; credentials never requested through chat; no other repository modified; repository visibility not changed by development; PR #1 stays an unmerged draft; no production release; no Electron; no embedded AI; no mandatory cloud beyond GitHub.

## Development log (branch `claude/project-thread-hanja9`)

| Commit | Date | Change |
|---|---|---|
| 368d3d1 | 12-28 | Git failure classification; CI artifact retention and docs-only skip |
| e8cf570 | 12-28 | Interface architecture amendment recorded in full |
| fed1633 | 12-28 | Live test skips jobs that never ran |
| a0801f2, 150613d | 12-29 | Collapsible icon navigation, Switch Workspace modal, owner logo header; e2e |
| f948333, b81537d | 12-29 | Diff flash fix; stale status fix; honest sync summary |
| 62e2b08, 5e51e20 | 12-29 | Tags, release targets, artifact states, notifications, token type |
| ff6a93b | 12-29 | Repository management |
| f753c1e | 12-29 | IDE donor assessment |
| bfc21df, d7b82ea | 12-29 | Files service (Rust) and editor foundations |
| 6fde5ee | 12-29 | Files page |
| fd84649 | 12-29 | Commit & Push |
| 66d3e48 | 12-29 | Process service, Terminal/Output/Problems |
| 86f4d6e | 12-29 | Environment and Code Testing |
| 5831af8, 0ab027c, 34c13e3 | 12-29 | Windows portability fixes; launch maximized; resolution tests |
| 10eac9d | 12-29 | README, test-resource inventory |
| e8fbf08 | 12-29 | Synchronized Markdown scrolling |

Owner commit `2f4c8a3` (AGENTS.md, AMF protocol) was merged without change.

## Defects found and fixed by the new automated tests (for the record)

Effect loop in the explorer (`await` inside an object assignment read tracked state); reactive-state mutation inside a getter; Monaco worker imports blocked by the package export map; sequence progress not re-rendering (mutating a plain object instead of the reactive one); Windows-only test assumption (`cmd` treats `&` as a command separator); PowerShell `cd` printing nothing. Each has a test that would catch a regression.

## AMF protocol evidence (AGENTS.md, owner activation 2026-12-29)

- **Governing files consulted:** this repository's `AGENTS.md` (including the AMF section from owner commit `2f4c8a3`), the integrated development specification, and the owner's directive and amendment.
- **AMF material:** read from a **copy** placed by the coordinator session in the project files folder (taken from the AMF repository's main branch; the exact commit id was not captured, so the revision is unknown). This session has no direct access to the AMF repository. SHA-256 (first 16 hex digits) of the copies read:

| File | SHA-256 prefix |
|---|---|
| AGENTS.md | `520fdb1cb0bb655f` |
| AMF.md | `fde2c8a0bb406edb` |
| AMF-REGISTER.json | `aea0ed57ab7c7f87` |
| corrections/BCR-0001.json | `93ec47b64b573408` |
| corrections/BCR-0002.json | `ed5e7967c6daeeb3` |
| corrections/BCR-0003.json | `87451e5ec13fcc17` |
| corrections/BCR-0004.json | `89ec767092f830bd` |

- **Applied:** prospective scans before each package; verification against tests before reporting; no unauthorized restrictions (BCR-0001: repository visibility untouched and documented as owner-controlled); governing files read before edits (BCR-0002); completion claims backed by a per-package coverage table with gaps listed (BCR-0003, this register); required sections kept in full rather than condensed (BCR-0004).
- **Not established:** whether the copy equals the repository's current main; the correction register's effectiveness (all records are "unverified"). No correction record was added or changed because no new consequential mistake was identified by the owner or by this review.
