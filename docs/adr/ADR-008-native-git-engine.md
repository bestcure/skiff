# ADR-008: Hybrid Native Git Engine (`git2` In-Process Status/Diff + Bounded `git` CLI) (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-10`, Branch `spike/m0-wave2`)
- **Candidate Technology**: Hybrid engine — `git2` (`libgit2`) in-process for multi-repo status/index/refs/tree-diff/dirty checks, combined with `git` CLI (with `core.quotepath=false`, Tokio `Semaphore(2)` fetch cap) for paginated revwalk (`-n 500`), worktree lifecycle, and remote transport

## Context
Skiff targets a 50-repo workspace overview and 100k-commit history exploration on Windows, requiring dirty/untracked worktree protection, Korean UTF-8 path fidelity, and bounded fetch concurrency. Pure CLI spawning is slow across 50 repos on Windows (`CreateProcess` cost), while naive `libgit2` topological revwalk loads entire DAGs eagerly.

## Proposed Decision
1. **Use `git2` for High-Frequency Read/Guard Queries**: Poll 50-repo dirty/untracked counts, branch/ref state, Korean tree diffs, and `safe_remove_worktree` dirty guards in-process (`175.25ms` vs `2,515.77ms` CLI — `14.3x` faster across 50 repos).
2. **Use `git` CLI (Streaming) for First-Page 100k Graph & Transport/Worktrees**: Execute paginated first-N commit walks (`git rev-list -n 500` took `51.92ms` vs `658.35ms` topological `git2`), `git worktree add/remove`, and network `fetch`/`push` via `git` CLI under explicit Tokio concurrency bounds (`max = 2` concurrent fetches verified across 50 repos).
3. **Enforce Dirty Worktree Guard**: Refuse automatic workspace/worktree deletion whenever `count_dirty_entries > 0` without explicit user override.

## Consequences & Limitations
- **Pros**: Combines sub-200ms 50-repo workspace refresh with ~52ms 500-commit page retrieval on a 100k-commit repo, clean UTF-8 Korean filenames, and OS credential/SSH compatibility via `git` CLI.
- **Constraints**: MSVC `git2` without default TLS requires `#[link(name = "advapi32")]` on Windows; M6 must validate multi-branch merge layout performance beyond linear 100k history.
- **Alternatives**: Pure `git` CLI (rejected: >2.5s per 50-repo poll); pure `git2` with libssh2/openssl vendoring (rejected: Windows auth helper parity & slow eager topological revwalk).
