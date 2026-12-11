# SP-10 — Native Git Engine Benchmark & Guard Spike Report

- **Spike ID**: SP-10
- **Branch / Worktree**: `spike/m0-wave2`
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `git2 0.19.0` (`libgit2 1.8.1`), `git 2.52.0`
- **Verdict**: **Validated with Constraints** (Strict 500-OID vector parity assertions verified across 100k linear & 4,201-commit / 300-merge skewed-clock DAGs where default CLI vs `--date-order` provably diverge: `git2` leads warm 50-repo status [`153.64ms` vs `2,524.47ms`, `16.4x`] and unsorted first-500 revwalk [`5.26ms` vs `50.38ms`, `9.6x`], whereas commit-graph-backed `git rev-list --date-order -n 500` leads 100k ordered DAG paging [`50.31ms` vs `690.04ms`, `13.7x`]; clean `--no-force` removal, dirty guard, Korean UTF-8 diff paths, `GIT_TERMINAL_PROMPT=0` offline failure handling, and max-2 fetch passed; Hybrid candidate remains provisional pending Apache-2.0 compatibility check on `libgit2` `GPL-2.0-with-linking-exception`)

## 1. Objective
Benchmark matched sorting semantics (`Sort::NONE` vs `git rev-list`, `Sort::TOPOLOGICAL|TIME` vs `git rev-list --date-order`, `first_iter` vs warm p50 in same process, no commit-graph vs `git commit-graph write --reachable`) with strict 500-OID vector equality (`assert_eq!`) across a 100k linear repo and a 4,201-commit / 300-merge skewed-clock DAG (proven to diverge under default un-ordered rev-list), plus 50-repo status scans, safe worktree removal (`--force` omitted unless `force=true`), offline remote error handling, and max-2 bounded fetch.

## 2. Commands & Fixtures
- Crate: [`spikes/m0/SP-10/`](.) (`Cargo.toml`, `src/lib.rs`, `src/main.rs`)
- Disposable fixture generated in `tmp/` (`git fast-import` 100k linear repo in `1,652.99ms`, 4,201-commit / 300-merge skewed repo, and 50 bare/working clones, deleted automatically after benchmark run).
- Executed command (Release build, 0 warnings):
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo run --release --manifest-path .\spikes\m0\SP-10\Cargo.toml -- --run-sp10 .\spikes\m0\SP-10\raw <TEMP_DIR>\sp10-tmp
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed (`raw/sp10-benchmark.json`) |
|---|---|---|
| Strict 500-OID Parity & Skewed-Clock Divergence Assertions | Linear `Sort::NONE` vs `rev-list`, linear `TOPOLOGICAL\|TIME` vs `--date-order`, AND 300-merge skewed `TOPOLOGICAL\|TIME` vs `--date-order` pass full `assert_eq!`; default un-ordered CLI rev-list diverges (`assert_ne!`) | **All `true`** (`skewed_merge_default_vs_date_order_diverges: true`, `exact_order_eq: true`) |
| 100k Unsorted First-500 (`Sort::NONE` vs `git rev-list -n 500`) | Matched unsorted stream (`first_iter` vs warm p50) | **`git2`**: `34.74ms` first_iter / **`5.26ms` warm p50**; **`git` CLI**: `47.76ms` first_iter / `50.38ms` warm p50 (`git2` **`9.6x` faster warm**) |
| 100k Ordered DAG First-500 (`TOPOLOGICAL\|TIME` vs `--date-order`) | Matched DAG+date order with/without `commit-graph` (`498.16ms` write) | **`git2`**: `726.18ms` first_iter / `690.04ms` warm; **`CLI (no cg)`**: `343.18ms` / `355.89ms`; **`CLI (with cg)`**: `53.75ms` / **`50.31ms` warm** (`13.7x` vs `git2`) |
| Skewed 300-Merge 4.2k Graph First-500 (`TOPOLOGICAL\|TIME` vs `--date-order`) | Skewed future/past clock merge DAG (`assert_eq!` enforced) | **`git2`**: `44.21ms` first_iter / **`27.10ms` warm**; **`git` CLI**: `63.46ms` / `59.22ms` (`exact_order_eq: true`) |
| 100k Full Count (`git2` vs `git rev-list --count`) | Exact `100,000` count | **`CLI (with cg)`**: `92.45ms` / `98.61ms` warm; **`CLI (no cg)`**: `352.17ms` / `368.22ms`; **`git2`**: `733.85ms` / `673.90ms` |
| 50-Repo Status Scan (`10` dirty repos) | Compare `git2 statuses()` vs 50 `git status --porcelain` spawns | **`git2`**: `1,625.06ms` first_iter / **`153.64ms` warm**; **`CLI`**: `2,479.66ms` / `2,524.47ms` warm (`git2` **`16.4x` faster warm**) |
| Korean UTF-8 Tree Diff & Worktree Guards (`force=false` / `true`) | `한글_폴더/테스트_문서.txt` intact; clean worktree deletes **without `--force`**; dirty refused when `force=false` and deleted when `force=true` | Passed (`worktree_clean_remove_without_force_ok: true`, `RefusedDirty { modified_or_untracked: 1 }`, then `Deleted`) |
| Missing Local Remote Error & Bounded Fetch (`max = 2`) | Non-existent dynamic `file://` URL fails cleanly (`GIT_TERMINAL_PROMPT=0`, zero panic); 50-repo fetch caps concurrency `<= 2` | Passed (`exit=Some(128)` error handled gracefully; `50 succeeded, 0 failed`, `peak=2`, `total=4,200.48ms`) |

## 4. Technical Constraints & Limitations
1. **`libgit2-sys` Windows Static Link & Licensing**: Building `git2` with `default-features = false` omits `advapi32` on MSVC, requiring `#[cfg(windows)] #[link(name = "advapi32")]`. In addition, `git2`/`libgit2` uses `GPL-2.0-with-linking-exception`, which must pass Apache-2.0 OSS compatibility review (or be swapped cleanly for `gix` + `git` CLI) before final tech-stack lock.
2. **Cache Scope & Sort Semantics**: `first_iter` values reflect the first in-process run after fixture creation (warm OS file cache), not cold OS reboot timing. Global `Sort::TOPOLOGICAL | Sort::TIME` on 100k commits without commit-graph eagerly walks the graph (`690.04ms`), whereas commit-graph-backed `git rev-list --date-order` slices first-500 in `50.31ms`.
3. **Authentication Edge Cases**: Offline non-existent `file://` fetch (`GIT_TERMINAL_PROMPT=0`) errored cleanly (`exit=128`); real interactive SSH/HTTPS credential prompt failures on corporate networks remain for M6 integration tests.
