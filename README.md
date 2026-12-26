# Cindrix Source Control

A proposed Windows desktop, offline-first, terminal-free graphical Git and GitHub management application, developed as a standalone reusable component for later integration into Cindrix Codex and potentially Cindrix Imprint.

**Status:** Implementation in progress and not accepted. Rust engine, service and Svelte UI exist with Linux and native Windows CI evidence; real GitHub (private remote) verification and packaged-GUI verification are still open. See [Acceptance matrix](docs/ACCEPTANCE-MATRIX.md), [Design](docs/DESIGN.md) and [Architecture](docs/ARCHITECTURE.md).

**Authoritative functional specification:** [Full Source Control Specification](docs/SOURCE-CONTROL-SPECIFICATION.md). The complete requirements are retained there, not replaced by this overview.

**Approved architecture:** Svelte 5 / TypeScript frontend, Tauri 2 / Rust backend, native Git executable for local operations, optional GitHub API for repository and Actions services. Local-first, no SQL or SQLite, secure credential storage and no terminal dependency for routine supported operations.

**Repository visibility (owner-approved, 2026-12-26):** Keep this repository **public during development** to benefit from GitHub Actions allowances. After native Windows verification, final owner acceptance, and completion, Jay will change its visibility to **private**. This decision explicitly supersedes the earlier private-before-implementation requirement. Never commit secrets or confidential data regardless of visibility.

**Development order:** inspect the LithoMark Writer OS donor read-only, identify actual reusable implementation and licensing, build standalone reusable Git/GitHub components, verify native Windows behavior, and then embed the shared components in Codex's dedicated top-level Source Control tab. The Foundation remains untouched.
