# SP-10 — Native Git Engine Benchmark & Guard Spike Report

- **Spike ID**: SP-10
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `git2 0.19.0` (`libgit2 1.8.1`), `git 2.52.0`
- **Verdict**: **Validated with Constraints** (Hybrid engine verified empirically: `git2` is `14.3x` faster than `git` CLI on 50-repo status scans [`175.25ms` vs `2,515.77ms`] and preserves UTF-8 Korean diff paths; `git` CLI is `12.7x` faster on first-500 revwalk of a 100k-commit repo [`51.92ms` vs `658.35ms`] and avoids `libgit2` topological pre-sort overhead; dirty/untracked worktree deletion guard and max-2 bounded concurrent fetch passed)

## 1. Objective
Benchmark native `git2` (`libgit2`) vs `git` CLI on a synthetic 100,000-commit repository (including Korean UTF-8 paths) and a 50-repository workspace with local bare remotes, while verifying worktree dirty/untracked deletion protection and bounded concurrent fetch (`max = 2`).

## 2. Commands & Fixtures
- Crate: [`spikes/m0/SP-10/`](.) (`Cargo.toml`, `src/lib.rs`, `src/main.rs`)
- Disposable fixture generated in `tmp/` (`git fast-import` 100k commits in `1,688.17ms` + 50 bare/working clones, cleaned up automatically after benchmark run).
- Executed command (Release build):
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 .\spikes\m0\SP-10\raw .\spikes\m0\SP-10\tmp
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed (`raw/sp10-benchmark.json`) |
|---|---|---|
| 100k-Commit First-500 Revwalk (5 runs) | Compare paginated history graph cold/warm latency | **`git` CLI**: `p50 = 51.92ms` (`p95 = 60.90ms`); **`git2` (`Sort::TOPOLOGICAL \| TIME`)**: `p50 = 658.35ms` (`p95 = 687.55ms`) |
| 100k-Commit Full Revwalk Count (5 runs) | Verify exact `100,000` count parity | **`git rev-list --count`**: `p50 = 353.75ms` (`p95 = 355.89ms`); **`git2`**: `p50 = 661.84ms` (`p95 = 712.83ms`) |
| 50-Repo Status Scan (`10` dirty repos) | Measure multi-repo background polling efficiency | **`git2` `statuses()`**: **`p50 = 175.25ms`** (`~3.5ms/repo`); **`git status --porcelain`**: **`p50 = 2,515.77ms`** (**`14.3x` slower due to 50 process spawns**) |
| Korean UTF-8 Tree Diff (`git2`) | Detect `한글_폴더/테스트_문서.txt` without octal escaping | Passed (`korean_diff_paths: ["한글_폴더/테스트_문서.txt"]`) |
| Dirty/Untracked Worktree Deletion Guard | Block `safe_remove_worktree(..., force=false)` when untracked file exists; remove cleanly when `force=true` | Passed (`RefusedDirty { modified_or_untracked: 1 }`, then `Deleted`) |
| Bounded Concurrent Fetch (`50` repos, max `2`) | Enforce peak concurrency `<= 2` via Tokio semaphore | Passed (`observed_peak_concurrency = 2`, `total_ms = 4,492.33ms`) |

## 4. Technical Constraints & Limitations
1. **`libgit2-sys` Windows Static Link**: Building `git2` with `default-features = false` omits `advapi32` on MSVC, requiring explicit `#[cfg(windows)] #[link(name = "advapi32")]`.
2. **Revwalk Sort Cost**: Passing `Sort::TOPOLOGICAL | Sort::TIME` to `git2::Revwalk` forces eager loading of the 100k-commit DAG (`658ms` even for `-n 500`), whereas `git rev-list -n 500` streams in `51.9ms`. Production M6 must avoid global `TOPOLOGICAL` sorting for paginated initial graph slices or pair `git2` status/diff/refs with `git` CLI for paginated revwalk, fetch, push, and worktree mutations.
3. **Synthetic Fixture**: Benchmark commits are synthetic `fast-import` linear commits; complex multi-octopus merge graphs and remote SSH/HTTPS network latency must be benchmarked in M6/M10.
