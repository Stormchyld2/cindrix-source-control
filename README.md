# Cindrix Source Control

A proposed Windows desktop, offline-first, terminal-free graphical Git and GitHub management application, developed as a standalone reusable component for later integration into Cindrix Codex and potentially Cindrix Imprint.

**Status:** Requirements documented; implementation not started or verified.

**Authoritative functional specification:** [Full Source Control Specification](docs/SOURCE-CONTROL-SPECIFICATION.md). The complete requirements are retained there, not replaced by this overview.

**Approved architecture:** Svelte 5 / TypeScript frontend, Tauri 2 / Rust backend, native Git executable for local operations, optional GitHub API for repository and Actions services. Local-first, no SQL or SQLite, secure credential storage and no terminal dependency for routine supported operations.

**Important:** GitHub currently reports this repository as **public**. The owner has stated a preference for private development repositories; change visibility using GitHub repository Settings before storing proprietary application source or secrets. No secrets should be committed regardless of visibility.

**Development order:** inspect the LithoMark Writer OS donor read-only, identify actual reusable implementation and licensing, build standalone reusable Git/GitHub components, verify native Windows behavior, and then embed the shared components in Codex's dedicated top-level Source Control tab. The Foundation remains untouched.
