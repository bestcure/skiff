# SP-10 — Native Git Engine Benchmark & Guard Spike Report

- **Spike ID**: SP-10
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `git2 0.19.0` (`libgit2 1.8.1`), `git 2.52.0`
- **Verdict**: **Validated with Constraints** (Apples-to-apples matched-sort benchmarks with exact 500-OID order parity verified across 100k linear & 4,201-commit / 300-merge skewed DAGs: `git2` leads warm 50-repo status [`236.97ms` vs `3,238.77ms`, `13.7x`] and unsorted first-500 revwalk [`7.53ms` vs `61.09ms`, `8.1x`], whereas commit-graph-backed `git rev-list --date-order -n 500` leads 100k topological+date-ordered graph slices [`77.31ms` vs `885.85ms`, `11.5x`]; clean `--no-force` removal, dirty worktree protection, Korean UTF-8 diff paths, `GIT_TERMINAL_PROMPT=0` offline failure handling, and max-2 bounded concurrent fetch passed; Hybrid candidate remains provisional pending M6/license review of `libgit2` linking exception vs Apache-2.0)

## 1. Objective
Benchmark matched sorting semantics (`Sort::NONE` vs `git rev-list`, `Sort::TOPOLOGICAL|TIME` vs `git rev-list --date-order`, cold vs warm, no commit-graph vs `git commit-graph write --reachable`) with strict 500-OID vector equality across a 100k linear repo (with Korean UTF-8 paths) and a 4,201-commit / 300-merge skewed-timestamp DAG, plus a 50-repo workspace status scan, safe worktree removal (`--force` omitted unless `force=true`), offline fetch failure handling, and bounded concurrent fetch (`max = 2`).

## 2. Commands & Fixtures
- Crate: [`spikes/m0/SP-10/`](.) (`Cargo.toml`, `src/lib.rs`, `src/main.rs`)
- Disposable fixture generated in `tmp/` (`git fast-import` 100k linear repo in `2,159.43ms`, 4,201-commit / 300-merge skewed repo, and 50 bare/working clones, cleaned up automatically after benchmark run).
- Executed command (Release build, 0 warnings):
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 .\spikes\m0\SP-10\raw <TEMP_DIR>\sp10-tmp
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed (`raw/sp10-benchmark.json`) |
|---|---|---|
| Parity Assertions (500-OID Order & Set Equality) | Exact `git2` vs `git` CLI vector match across linear `Sort::NONE`, linear `TOPOLOGICAL\|TIME` vs `--date-order`, and 300-merge skewed DAG | **All `true`** (`exact_eq: true`, `exact_order_eq: true`) |
| 100k Unsorted First-500 (`Sort::NONE` vs `git rev-list -n 500`) | Matched unsorted stream, cold vs warm | **`git2`**: `30.49ms` cold / **`7.53ms` warm p50**; **`git` CLI**: `63.24ms` cold / `61.09ms` warm p50 (`git2` **`8.1x` faster warm**) |
| 100k Ordered DAG First-500 (`TOPOLOGICAL\|TIME` vs `--date-order`) | Matched DAG+date order with/without `commit-graph` (`805.10ms` write) | **`git2`**: `867.66ms` cold / `885.85ms` warm; **`CLI (no cg)`**: `462.62ms` cold / `510.49ms` warm; **`CLI (with commit-graph)`**: `70.85ms` cold / **`77.31ms` warm** (`11.5x` vs `git2`) |
| Skewed 300-Merge 4.2k Graph First-500 (`TOPOLOGICAL\|TIME` vs `--date-order`) | Interleaved multi-branch merge DAG parity | **`git2`**: `59.63ms` cold / **`40.50ms` warm**; **`git` CLI**: `88.35ms` cold / `88.04ms` warm (`exact_order_eq: true`) |
| 100k Full Count (`git2` vs `git rev-list --count`) | Exact `100,000` count | **`CLI (with cg)`**: `132.67ms` cold / `130.59ms` warm; **`CLI (no cg)`**: `518.75ms`; **`git2`**: `967.52ms` |
| 50-Repo Status Scan (`10` dirty repos) | Compare `git2 statuses()` vs 50 `git status --porcelain` spawns | **`git2`**: `1,748.18ms` cold / **`236.97ms` warm**; **`CLI`**: `3,691.49ms` cold / `3,238.77ms` warm (`git2` **`13.7x` faster warm**) |
| Korean UTF-8 Tree Diff & Worktree Guards (`force=false` / `true`) | `한글_폴더/테스트_문서.txt` intact; clean worktree deletes **without `--force`**; dirty worktree refused when `force=false` and deleted when `force=true` | Passed (`worktree_clean_remove_without_force_ok: true`, `RefusedDirty { modified_or_untracked: 1 }`, then `Deleted`) |
| Offline/Missing Remote Error & Bounded Fetch (`max = 2`) | Missing/unauthenticated URL fails cleanly without hang (`GIT_TERMINAL_PROMPT=0`, zero panic); 50-repo fetch caps concurrency `<= 2` | Passed (`exit=Some(128)` error handled gracefully; `50 succeeded, 0 failed`, `peak=2`, `total=4,944.05ms`) |

## 4. Technical Constraints & Limitations
1. **`libgit2-sys` Windows Static Link & Licensing**: Building `git2` with `default-features = false` omits `advapi32` on MSVC, requiring `#[cfg(windows)] #[link(name = "advapi32")]`. In addition, `git2`/`libgit2` uses `GPL-2.0-with-linking-exception`, which must pass Apache-2.0 OSS compatibility review (or be swapped cleanly for `gix` + `git` CLI) before final tech-stack lock.
2. **Sort Semantics & Commit-Graph Impact**: Global `Sort::TOPOLOGICAL | Sort::TIME` on 100k commits without commit-graph eagerly walks the graph (`885.85ms`), whereas commit-graph-backed `git rev-list --date-order` slices first-500 in `77.31ms`. Conversely, for smaller 4.2k graphs or `Sort::NONE` first-page streams, in-process `git2` stays sub-45ms.
3. **Authentication Edge Cases**: Offline non-existent `file://` fetch error handling (`GIT_TERMINAL_PROMPT=0`) was verified cleanly; real interactive SSH/HTTPS proxy failures on corporate networks remain for M6 integration tests.
