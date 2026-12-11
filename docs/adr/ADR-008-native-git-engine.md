# ADR-008: Hybrid Native Git Engine (`git2` In-Process Status/Diff + Bounded `git` CLI) (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-10`, Branch `spike/m0-wave2`)
- **Candidate Technology (Provisional)**: Hybrid engine — `git2` (`libgit2`, subject to Apache-2.0 compatibility verification of `GPL-2.0-with-linking-exception` vs `gix` alternative) in-process for multi-repo status/index/refs/tree-diff/dirty checks, paired with `git` CLI (`core.quotepath=false`, commit-graph-enabled `--date-order`, `GIT_TERMINAL_PROMPT=0`, Tokio `Semaphore(2)` fetch cap) for large-repo topological revwalks, worktree removal, and transport

## Context
Skiff targets a 50-repo workspace overview and 100k-commit / multi-branch history exploration on Windows, requiring exact commit order parity, dirty/untracked worktree protection without unintended `--force`, Korean UTF-8 path fidelity, non-interactive auth failure handling, and bounded fetch concurrency.

## Proposed Decision
1. **Use `git2` for High-Frequency Read/Guard Queries**: Poll 50-repo dirty/untracked counts (`236.97ms` warm vs `3,238.77ms` CLI — `13.7x` faster), tree diffs (`한글_폴더` UTF-8 preserved), `Sort::NONE` stream reads (`7.53ms` vs `61.09ms`), and pre-delete dirty guards in-process.
2. **Use `git` CLI (+ Commit-Graph) for 100k Ordered DAG Slices, Worktrees & Transport**: Run paginated `git rev-list --date-order -n 500` over commit-graph (`77.31ms` vs `885.85ms` topological `git2`, verified `100%` 500-OID parity on both 100k linear and 300-merge 4.2k graphs), worktree mutations (passing `--force` **only** when explicitly requested), and non-interactive `GIT_TERMINAL_PROMPT=0` fetches capped at `max = 2` (`4,944ms` across 50 repos).
3. **Enforce Dirty Worktree Guard**: Refuse automatic worktree deletion whenever `count_dirty_entries > 0` without explicit user override, and verify `libgit2` linking-exception compliance (retaining `gix` + pure CLI as a backup option if license policy forbids `GPL-2.0-with-linking-exception`).

## Consequences & Limitations
- **Pros**: Empirically verified exact 500-OID order parity across matched pairs, sub-250ms 50-repo warm polling, ~77ms commit-graph topological history paging on 100k commits, safe `--no-force` worktree cleanup, and panic-free offline error handling.
- **Constraints**: MSVC `git2` without default TLS requires `#[link(name = "advapi32")]` on Windows; `libgit2` license compatibility with Apache-2.0 must be explicitly approved before final M0 stack lock.
- **Alternatives**: Pure `git` CLI (rejected: >3.2s per 50-repo poll); pure `git2` with eager topological walk (rejected: ~886ms on 100k DAGs without commit-graph).
