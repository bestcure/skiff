# SP-10 Minimal `gix` Comparison Probe

- **Spike ID**: `SP-10-gix-probe` (Supplemental comparison per [`DEC-003`](../../../docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Status**: **Provisional Comparison Complete** (Final Git Engine stack choice remains **`Proposed`** pending M0 ADR approval; Wave 2 [`ADR-008`](../../../docs/adr/ADR-008-native-git-engine.md) preserved)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `git version 2.52.0.windows.1`, `gix 0.91.0` (`features = ["sha1", "max-performance", "status", "revision", "worktree-mutation"]`, `default-features = false`)
- **Build Footprint**: Release compile `74,247.2 ms`, Release exe `4,410,880` bytes (~4.21 MiB), `125` unique crates (`493` `cargo tree` lines)
- **License**: **`MIT OR Apache-2.0`** (clean Apache-2.0 static/dynamic compatibility, unlike `libgit2` GPLv2 + linking exception review requirements)

---

## 1. Benchmark Comparison (`gix 0.91.0` vs `git` CLI & Wave 2 `git2` Reference)

*All `gix` and `git` CLI measurements below ran sequentially on the same Windows 11 host in Release mode (`sp10-gix-probe`). `git2` rows cite Wave 2 [`SP-10`](../../../../spike/m0-wave2) baseline numbers (`sp10-benchmark.json`, `libgit2`) for side-by-side orientation rather than re-running `git2`.*

| Scenario | `gix 0.91.0` (first / warm p50) | `git` CLI (first / warm p50) | Wave 2 `git2` Ref (warm p50) | Parity / Finding |
|---|---:|---:|---:|---|
| 50-repo workspace status (10 dirty / 40 clean) | `1537.87 ms` / **`260.08 ms`** | `2970.07 ms` / `2510.70 ms` | `153.64 ms` | `10/10` dirty repos detected; ~9.7x faster warm scan than spawning 50 `git status` CLI processes |
| 100k linear first 500 (no commit-graph, `--date-order`) | `995.35 ms` / `980.85 ms` | `353.07 ms` / **`409.41 ms`** | `690.04 ms` | Exact 500-OID order match (`true`); without commit-graph, `gix` `DateOrder` walks the full chain before emitting |
| 100k linear full count (no commit-graph) | `285.81 ms` / **`289.31 ms`** | `411.82 ms` / `458.05 ms` | `673.90 ms` | Count = `100,000` (`BreadthFirst` in `gix`) |
| 100k linear first 500 (**with commit-graph**, `--date-order`) | `10.58 ms` / **`5.08 ms`** | `53.87 ms` / `55.50 ms` | — | **~10.9x faster** than `git` CLI once commit-graph is present (`write_ms = 636.99 ms`) |
| 100k linear full count (**with commit-graph**) | `50.00 ms` / **`54.34 ms`** | `91.49 ms` / `94.47 ms` | — | Commit-graph cuts `gix` full traversal ~5.3x |
| Skewed-merge DAG (`4,201` commits, 300 merges, first 500 `--date-order`) | `46.84 ms` / **`47.11 ms`** | `57.52 ms` / `64.16 ms` | `27.10 ms` | `gix` `Sorting::DateOrder` matched `git rev-list --date-order` **100% in exact order & set**; `TopoOrder` and `ByCommitTime` diverged (`false`) |
| Korean UTF-8 status path (`한글_폴더/테스트_문서.txt`) | Detected verbatim | Clean with `core.quotepath false` | Detected | `exact_utf8_match = true` |
| Worktree inspection & lifecycle | Lists `1` linked, `2` total (`worktrees()` + `worktrees_including_main()`) | `worktree add/remove` verified + dirty guard enforced | Read + manual `.git/worktrees` | `gix 0.91.0` lacks high-level `worktree add/remove` API (`git worktree` CLI still required) |

---

## 2. Hybrid Architecture Implications (Provisional)

1. **Pure-Rust Licensing Advantage**: `gix` (`MIT OR Apache-2.0`) eliminates `libgit2`'s GPLv2-with-linking-exception distribution review burden for Skiff's `Apache-2.0` binary distribution.
2. **Where `gix` Excels**: Multi-repo status scanning (`260.08 ms` across 50 repos vs `2510.70 ms` CLI), commit-graph-accelerated history (`5.08 ms` for 500 commits on 100k repo), exact `Sorting::DateOrder` parity on skewed merge DAGs, native UTF-8 path handling without `quotepath` configuration, and zero C compiler/linking dependency (`libgit2-sys` avoided).
3. **Where `git` CLI Remains Needed**: First-open history on huge repos **before** a commit-graph exists (`git rev-list` `409 ms` vs `gix DateOrder` `981 ms`), `worktree add/remove/prune` mutations (not exposed in `gix 0.91.0`), `fetch`/`push`/`pull` with system credential helpers and SSH agents, and `git commit-graph write --reachable`.
4. **Recommendation (For M0 Final ADR Approval, Not Locked Here)**: Candidate Hybrid **B (`gix` + `git` CLI)** is a credible, license-clean alternative to **A (`git2` + `git` CLI)** — keeping `Status`, graph-cached `rev_walk`, and UTF-8 index inspection in `gix`, while keeping `worktree` mutations, remote transport (`fetch`/`push`/`pull`), and commit-graph maintenance on `git` CLI.

---

## 3. Commands & Evidence

```powershell
. .\scripts\env-msvc.ps1
cargo build --release --manifest-path .\spikes\m0\SP-10-gix-probe\Cargo.toml
.\spikes\m0\SP-10-gix-probe\target\release\sp10-gix-probe.exe
```

- Raw JSON: [`raw/gix-comparison.json`](raw/gix-comparison.json)
- Raw build/tree log: [`raw/gix-probe.log`](raw/gix-probe.log)
