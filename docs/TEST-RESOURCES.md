# Testing resources: inventory and cleanup procedure

Status: **documentation only.** Nothing listed here has been deleted, reset or changed by the development work. Removal needs the owner's explicit decision. This inventory was read from GitHub on 2026-12-29.

## Remote resources in `Stormchyld2/cindrix-source-control`

| Resource | Kind | State when inventoried | Created by | Purpose |
|---|---|---|---|---|
| `owner-acceptance-test` | branch (at `76e9963`) | exists, unprotected | Owner | Owner's acceptance testing of branch, merge and push workflows |
| `owner-test-tag-v0.0.1` | tag (at `76e9963`) | exists | Owner | Owner's acceptance testing of tag fetch, details, delete and release targeting |
| `owner-test-v0.0.1` ("Owner Acceptance Test - Edited") | **draft** release, id 501253758 | exists, not published | Owner | Owner's acceptance testing of release create/edit/asset flows |
| `owne-acceptance-merge-test` | branch | **not present** on GitHub at inventory time (name as written in the owner's earlier message, spelling preserved). If it exists only on the owner's computer it is unaffected. | Owner | Merge-conflict testing |
| `claude/project-thread-hanja9` + PR #1 | development branch, draft PR | open, unmerged | Development | The deliverable under review; stays unmerged until the owner accepts |
| `main` | default branch | `96a64b8` | Owner | Untouched by development |

Repository visibility is **public** (the owner switched it on 2026-12-29 so Actions could run). The owner plans to make it private after final acceptance; development has not changed visibility.

## Other test artefacts

- **GitHub Actions artifacts and runs.** CI uploads portable executables and evidence per commit (retention 14 days for executables and 7 days for evidence, set in `.github/workflows/ci.yml`). At inventory time: 67 artifacts, 89 runs. Superseded artifacts were deleted once on the owner's explicit approval (2026-12-28); the artifacts for the owner-tested builds `ffb2f55`, `1b69e17` and `16601a5` were kept.
- **Temporary draft release in the live test.** `crates/cindrix-github/tests/live.rs` creates and deletes its own temporary *draft* release (name beginning `ci-live-`) during CI. It never touches the releases above. If a CI run is cancelled mid-test an orphan `ci-live-…` draft may remain; list with `gh release list` and delete only drafts with that prefix.
- **Owner's local work.** Any local-only commits, stashes or test branches on the owner's own computer are outside this inventory. The application never deletes, resets or overwrites them: branch deletion and discard operations require explicit confirmation, and the Files editor never overwrites a file that changed on disk.
- **Test data in CI and on development machines.** All end-to-end tests run against temporary folders and local *bare* repositories created by `tests/e2e/seed.sh`; they never use real GitHub repositories and are discarded with the runner.

## Exact cleanup procedure (for the owner to review; run only when you decide to)

Run from any clone of the repository with push access, or use the equivalent GitHub web pages. Each step is independent. Verify the target first, then delete.

```bash
# 0. Look before deleting
git fetch origin --prune --tags
git ls-remote --heads --tags origin 'owner-*' 'owne-*'
gh api repos/Stormchyld2/cindrix-source-control/releases --jq '.[] | select(.draft) | "\(.id) \(.tag_name) \(.name)"'

# 1. Draft release (draft releases have no public tag; deleting loses only the draft and any assets attached to it)
gh api -X DELETE repos/Stormchyld2/cindrix-source-control/releases/501253758

# 2. Test tag (remote, then local)
git push origin --delete owner-test-tag-v0.0.1
git tag -d owner-test-tag-v0.0.1

# 3. Test branches (remote, then local if you have them)
git push origin --delete owner-acceptance-test
git branch -D owner-acceptance-test            # local copy, only if you are sure nothing on it is unpublished
git push origin --delete owne-acceptance-merge-test   # only if it exists (it did not at inventory time)

# 4. Old CI artifacts (optional; they expire on their own after the retention period)
gh api "repos/Stormchyld2/cindrix-source-control/actions/artifacts?per_page=100" --jq '.artifacts[] | "\(.id) \(.name) \(.created_at)"'
gh api -X DELETE repos/Stormchyld2/cindrix-source-control/actions/artifacts/<id>
```

Before step 3, check the local branch for commits that exist nowhere else: `git log origin/owner-acceptance-test..owner-acceptance-test` (empty output means nothing unpublished). Do not delete `claude/project-thread-hanja9` or close PR #1 until you have accepted or rejected the work.

The application itself offers the safe versions of these actions: **Releases** (delete local/remote tag with typed confirmation, delete draft release) and **Branches** (delete with merge-state warning). Using the app for cleanup doubles as acceptance testing of those features.

## Resources created by the 2026-12-31 remediation round

No new remote (GitHub) resources were created. Remote repository browsing reads only. Local test resources: end-to-end scripts write under `E2E_ROOT` (a temporary folder) only; the isolated toolchain test installs Rust into a temporary sandbox (`CARGO_HOME`/`RUSTUP_HOME` inside a temp folder, asserted before the installer runs) and removes it afterwards; the packaged-app terminal check creates `pk-terminal-repo` next to the CI data folder on the runner. The existing remote testing resources listed above are unchanged and still need separate authorization to delete.
