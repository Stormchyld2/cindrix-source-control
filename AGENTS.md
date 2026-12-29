# Cindrix Source Control — Development Guardrails

- Jay is sole owner decision authority; approval applies only to approved scope. Preserve complete requirements and traceable decision history. Do not claim implementation or verification without evidence.
- Authoritative specification: `docs/SOURCE-CONTROL-SPECIFICATION.md` (full-detail owner-approved functionality).
- Standalone Windows application first; reusable Git engine, GitHub API service, credential abstraction and Svelte components must be host-independent for future Codex integration. Do not duplicate a separate Git implementation in Codex.
- Svelte 5, TypeScript, Tauri 2, Rust. Native Git for local operations; optional GitHub API online. No SQL/SQLite including transitive caches.
- Offline-first, local files primary, remote publication only on explicit user action, no required cloud connection or GitHub account for local work. No terminal required for supported routine operations.
- Git credentials use a secure OS-managed store/credential helper. Never commit secrets, log secrets or store tokens in plaintext JSON. No shell interpolation or arbitrary untrusted script execution.
- GitHub Actions integrates as an optional service; do not build or embed an Actions runner. Native Windows verification required for acceptance.
- Inspect LithoMark Writer OS source/history read-only before implementing replacements. Do not modify LithoMark, Codex, Imprint or Foundation as part of this repository's development without separate authorization.
- Keep source and packages reusable; Codex will expose Source Control as a dedicated top-level tab with Repositories, Changes, History, Branches, Actions and Releases.
- Owner-approved repository visibility (2026-12-26): maintain the repository as **public during development** for GitHub Actions allowances; after final native verification and owner acceptance, Jay will make it **private**. This supersedes the previous private-before-implementation restriction. Do not change repository visibility without owner action; never commit secrets or confidential data.
- Prefer verified, scoped commits. Report exact SHAs, test evidence, missing functionality and limitations. Avoid creating redundant governance packages.

## Owner-approved expansion (2026-12-28)
- Read `docs/INTEGRATED-DEVELOPMENT-SPECIFICATION.md` in full alongside the original specification. Its explicitly approved editor, terminal, task execution and plugin scope supersedes the earlier general IDE exclusion only within the stated boundaries. Explicit trusted development execution is permitted; automatic untrusted execution remains prohibited.
- Complete existing owner acceptance testing before expansion implementation. Retain current development branch and unmerged PR; no changes to repository visibility or other repositories without owner authorization.
- Maximum practical Code - OSS and mature donor reuse, subject to licensing, filesystem-first, no SQL/SQLite, existing stack and security verification. Full extension compatibility remains unverified; no fundamental stack change without owner approval.
