# Owner-Approved IDE Interface Architecture Amendment

Status: owner-approved 2026-12-28 (Jason). Normative. Supplements `docs/INTEGRATED-DEVELOPMENT-SPECIFICATION.md` and the remediation/IDE expansion directive. It does not replace, reduce or defer previously approved functionality. Recorded in full, without summarising.

Incorporate the following owner-approved interface requirements into the current Cindrix Source Control development cycle. Document these requirements in full within the authoritative repository specifications before implementing them.

## 1. Interface Philosophy

Retain the maximum practical functionality of VS Code through eligible Code - OSS components, compatible technologies and native Cindrix implementations, together with the previously approved Cindrix-specific functionality.

Improve usability and discoverability without sacrificing technical capabilities.

The interface must accommodate experienced software developers, authors, worldbuilders, game designers and users unfamiliar with conventional development environments.

Prioritize usable editor space, discoverable controls, consistent interaction patterns and configurable workspace layouts.

## 2. Collapsible Main Navigation

The main left navigation tray must default to its collapsed, icon-only configuration on first launch.

### Collapsed configuration
- Approximately 56 pixels wide.
- All navigation sections remain fully accessible.
- Every icon remains independently clickable.
- Descriptive tooltips appear on hover.
- The active section remains visually highlighted.
- Applicable notification and activity indicators remain visible.
- The workspace-switching control remains accessible at the bottom.
- A clearly identifiable expansion control remains available.
- No functionality is removed or disabled when the navigation tray is collapsed.

### Expanded configuration
- Display the same icons with descriptive text labels.
- Preserve the existing navigation order.
- Display the complete Workspace card at the bottom.
- Provide a clearly identifiable collapse control.
- Do not reload the active page or discard its state when expanding or collapsing.

Persist the user's preferred navigation configuration across application restarts.

The collapsed configuration is the initial default, not a forced setting.

## 3. Approved Navigation Icons

Use Lucide outline icons, subject to confirming dependency and license compatibility with the existing application.

| Navigation section | Lucide icon |
|---|---|
| Repositories | folder-git-2 |
| Files | files |
| Changes | git-compare |
| History | history |
| Branches | git-branch |
| Environment | cpu |
| Code Testing | flask-conical |
| Actions | workflow |
| Releases | package |
| Settings | settings |
| Switch Workspace | layers |
| Expand Navigation | panel-left-open |
| Collapse Navigation | panel-left-close |

Use approximately 22–24 pixel icons within approximately 40-pixel clickable areas.

Retain the approved dark Cindrix visual identity, with cyan or blue active-state highlighting.

Maintain consistent icon sizes, stroke weights, spacing, hover states, focus states and accessibility labels.

Do not introduce redundant icon libraries unnecessarily.

## 4. Workspace Card

Preserve the existing Workspace card in the bottom-left navigation area.

When navigation is expanded, display the full card with repository name, active branch and working tree status.

When navigation is collapsed, display the workspace-switching icon in the corresponding bottom-left position.

Both configurations must open the previously approved centered Switch Workspace modal.

Do not restore the previous dropdown implementation.

## 5. Flexible Editor Workspace

Implement independently configurable editor panels.

The file explorer must support: expansion and collapse; adjustable width; persistent visibility and sizing; immediate reopening through an accessible toolbar control.

The editor must support: multiple document tabs; horizontal and vertical split views; maximized editor mode; restoration of the previous layout; preservation of open files, unsaved buffers, cursor positions, selections and scroll positions.

The Markdown preview must support: expansion and collapse; adjustable width; editor-only mode; preview-only mode; split editor and preview mode; docking and undocking; persistent configuration; continued synchronization with the associated document.

Collapsing or hiding a panel must not discard its state.

## 6. Terminal, Output and Problems

Provide Terminal, Output and Problems as independently accessible development tools.

Each must support: docked presentation; collapsible tray presentation; floating modeless tool-window presentation; resizing; repositioning; docking and undocking; independent visibility controls; restoration through the application toolbar.

Floating tool windows must not block interaction with the main editor. Do not implement these as traditional blocking modal dialogs.

Support native secondary windows and placement on additional monitors where technically practical.

Preserve shared application state between docked and floating configurations.

Hiding, collapsing or undocking a terminal or output panel must not terminate its associated process.

Running builds, tests and development servers must continue independently of panel visibility.

## 7. Approved Panel and Toolbar Icons

| Function | Lucide icon |
|---|---|
| Navigation | panel-left |
| File Explorer | folder-tree |
| Markdown Preview | panel-right |
| Maximize Editor | maximize |
| Terminal | terminal |
| Output | scroll-text |
| Problems | circle-alert |
| Workspace Layouts | layout-dashboard |
| Undock Panel | app-window |
| Dock Panel | panel-bottom |
| Collapse Panel | minimize-2 |
| Reset Layout | rotate-ccw |

Provide descriptive tooltips and accessible labels for all icon-only controls.

Use contextual toolbars appropriate to the active page, document type and available functionality.

Do not require users to memorize keyboard shortcuts or command-palette commands to access ordinary operations. Retain advanced keyboard-driven workflows for experienced users.

## 8. Workspace Layout Management

Implement persistent workspace layout configuration. Preserve: navigation expansion state; explorer visibility and width; editor split configuration; Markdown preview visibility and width; docked panel sizes; floating window positions and dimensions; panel visibility; active document tabs; applicable per-workspace layout preferences.

Provide: Maximize Editor; Restore Layout; Reset to Default Layout; named custom layouts; keyboard shortcuts for applicable panel operations.

Handle disconnected monitors, changed display resolutions and invalid saved window coordinates safely. Never restore a floating window to an inaccessible off-screen location.

## 9. Technical Implementation

Retain the approved technology stack: Svelte 5; TypeScript; Tauri 2; Rust; local filesystem; JSON and YAML configuration; native Windows integration.

Evaluate mature, compatible docking-layout components and Tauri native secondary-window capabilities before implementing custom infrastructure. Prefer established, appropriately licensed components where they satisfy the architectural requirements.

Maintain a shared application-state architecture rather than creating independent, conflicting copies of editor, terminal or workspace state.

No SQL or SQLite. No Electron migration. No AI integration. No reduction of previously approved IDE functionality.

## 10. Verification and Acceptance

Verify the following against the actual packaged Windows application:

1. First launch defaults to collapsed navigation.
2. Every collapsed navigation icon opens its correct section.
3. Expanded navigation displays correct labels.
4. Navigation expansion and collapse preserve active page state.
5. Workspace switching operates in both configurations.
6. The file explorer collapses and restores correctly.
7. Markdown preview collapses and restores correctly.
8. Editor maximization and layout restoration preserve document state.
9. Terminal, Output and Problems support their approved docking and floating behaviors.
10. Running processes continue when their panels are hidden.
11. Floating windows remain modeless.
12. Supported multi-monitor configurations function correctly.
13. Layout preferences survive application restarts.
14. Invalid saved window positions recover safely.
15. No controls become inaccessible at supported display resolutions.
16. Existing source-control and IDE functionality remains operational.
17. No unsaved editor content is lost through layout changes.

Update the beginner's user guide to explain every navigation icon, panel control and layout operation. Record implementation details, donor assessments, dependencies, test results and any genuine blockers in full.

## 11. Execution Authorization

This interface amendment is owner-approved. Integrate it into the current development cycle at the appropriate architectural stage. Do not restart completed remediation work unnecessarily. Do not stop for routine intermediate approval. Continue through the existing authorized development packages. Keep PR #1 unmerged and preserve all existing repository, publication and owner-acceptance safeguards.

## Implementation placement (development log)

- Navigation collapse, approved icons and Switch Workspace icon: delivered with Interface package 4.x (before IDE layout work).
- Layout store (persisted JSON), explorer/preview/split/maximize, docked/floating tool windows: delivered with the Files page and Terminal/Output/Problems packages, built on one shared layout/state store.
- Docking library and Tauri secondary-window evaluation: recorded in `docs/DONOR-ASSESSMENT.md` before any custom docking code is written.
- Status of each acceptance item 1–17 is tracked in `docs/ACCEPTANCE-MATRIX.md` and is not claimed until verified on the packaged Windows app.

### Status of the 17 acceptance checks (2026-12-29)

Automated on a browser-driven build (real Rust service, real files and processes) unless noted. None is claimed as owner-accepted; the owner must verify them on the packaged Windows app.

| # | Check | Status | Evidence |
|---|---|---|---|
| 1 | First launch collapsed | Automated | `tests/e2e/nav.mjs` step 1; packaged check asserts it |
| 2 | Each collapsed icon opens its section | Automated | nav.mjs step 2 |
| 3 | Expanded labels correct | Automated | nav.mjs step 3 |
| 4 | Expand/collapse preserves page state | Automated | nav.mjs step 4 |
| 5 | Workspace switching in both configurations | Automated | nav.mjs step 5 |
| 6 | Explorer collapses and restores | Partial | Toggle implemented and used by tests; no dedicated assertion on width restore |
| 7 | Markdown preview collapses/restores | Automated | files.mjs (editor only / split / preview only) |
| 8 | Maximize and restore preserve documents | Automated | files.mjs split/maximize step |
| 9 | Docking and floating behaviours | Automated | tools.mjs |
| 10 | Processes continue when panels are hidden | Automated | tools.mjs step 3 |
| 11 | Floating windows modeless | Partial | Windows do not block the page (used while interacting with it); no explicit modality assertion |
| 12 | Multi-monitor | **Not built** | Floating panels are in-app; no native secondary windows |
| 13 | Layout survives restart | Automated | nav.mjs step 13; tools.mjs reload step |
| 14 | Invalid saved positions recover | Automated | tools.mjs and resolutions.mjs (off-screen position clamped) |
| 15 | No inaccessible controls at supported resolutions | Automated (browser) | resolutions.mjs, 8 sizes incl. 125/150 % scaling; native DPI is owner-verified |
| 16 | Existing functionality still works | Automated | flows, diffstate, tags, repomgmt, commitpush e2e plus all Rust tests |
| 17 | No unsaved content lost through layout changes | Automated | files.mjs (tab switch, page switch, split, maximize with a dirty buffer) |
