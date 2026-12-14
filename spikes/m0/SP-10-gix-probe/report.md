# SP-10 Minimal `gix` Comparison Probe

- **Spike ID**: `SP-10-gix-probe` (Supplemental comparison per [`DEC-003`](../../../docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Status**: **Provisional Comparison Complete** (Final Git Engine stack choice remains **`Proposed`** pending M0 ADR approval; Wave 2 `ADR-008` preserved on `spike/m0-wave2`)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `git version 2.52.0.windows.1`, `gix 0.91.0` (`features = ["sha1", "max-performance", "status", "revision", "worktree-mutation"]`, `default-features = false`)
- **Build Footprint**: Release compile `85,292.5 ms`, Release exe `6,228,992` bytes (~5.94 MiB), `125` unique crates (`493` `cargo tree` lines)
- **License Audit**: `gix` itself is **`MIT OR Apache-2.0`**; transitive normal dependencies include permissive crates (`MIT`, `Apache-2.0`, `Unlicense`, `CC0-1.0`, `Unicode-3.0`, `Zlib`) plus `MPL-2.0` (`uluru`, whose weak file-copyleft attribution will be added to `THIRD_PARTY_NOTICES.md` if `gix` is selected at final M0 ADR approval), avoiding `libgit2`'s `GPLv2-with-linking-exception` review burden.

---

## 1. Benchmark Comparison (`gix 0.91.0` vs `git` CLI & Wave 2 `git2` Reference)

*All `gix` and `git` CLI measurements below ran sequentially on the same Windows 11 host in Release mode (`sp10-gix-probe`). `git2` rows cite Wave 2 `spike/m0-wave2:spikes/m0/SP-10/raw/sp10-benchmark.json` (`libgit2`) for side-by-side orientation rather than re-running `git2`.*

| Scenario | `gix 0.91.0` (first / warm p50) | `git` CLI (first / warm p50) | Wave 2 `git2` Ref (warm p50) | Parity / Finding |
|---|---:|---:|---:|---|
| 50-repo workspace status (10 dirty / 40 clean) | `1533.76 ms` / **`346.76 ms`** | `2956.12 ms` / `2856.02 ms` | `153.64 ms` | `10/10` dirty repos detected; ~8.2x faster warm scan than spawning 50 `git status` CLI processes (status iterator errors propagated) |
| 100k linear first 500 (no commit-graph, `--date-order`) | `1481.91 ms` / `1522.33 ms` | `445.55 ms` / **`378.30 ms`** | `690.04 ms` | Exact 500-OID order match **asserted** (`true`); without commit-graph, `git` CLI is ~4.0x faster than `gix` `DateOrder` |
| 100k linear full count (no commit-graph) | `433.10 ms` / `444.51 ms` | `386.46 ms` / **`361.52 ms`** | `673.90 ms` | Count = `100,000` (`git rev-list --count` faster when no commit-graph exists) |
| 100k linear first 500 (**with commit-graph**, `--date-order`) | `9.65 ms` / **`9.49 ms`** | `60.37 ms` / `57.21 ms` | — | Exact 500-OID order match **asserted** (`true`); **~6.0x faster** than `git` CLI once commit-graph exists (`write_ms = 546.74 ms`) |
| 100k linear full count (**with commit-graph**) | `68.05 ms` / **`64.54 ms`** | `98.13 ms` / `96.40 ms` | — | Commit-graph cuts `gix` full traversal ~6.9x |
| Skewed-merge DAG (`4,201` commits, 300 merges, first 500 `--date-order`) | `67.99 ms` / **`67.22 ms`** | `68.55 ms` / `79.01 ms` | `27.10 ms` | `gix` `Sorting::DateOrder` matched `git rev-list --date-order` **100% in exact order & set**; `TopoOrder` and `ByCommitTime` asserted divergent (`false`) |
| Korean UTF-8 status path (`한글_폴더/테스트_문서.txt`) | Detected verbatim | Clean with `core.quotepath false` | Detected | `exact_utf8_match = true` |
| Worktree inspection & lifecycle (`add` / dirty-guard / `remove`) | **`add_worktree` OK, `remove_worktree(Force::Never)` rejects dirty & removes clean**, lists `1` linked (`2` total); `prune`/`move`/`repair` APIs not present | `worktree add/remove` + dirty guard + `prune`/`move`/`repair` supported | Read + manual `.git/worktrees` | **`gix 0.91.0` DOES support `add_worktree` & `remove_worktree(Force::Never)`** under `worktree-mutation` (`prune`/`move`/`repair` remain `git` CLI) |

---

## 2. Hybrid Architecture Implications (Provisional)

1. **Pure-Rust Licensing Trade-off**: `gix` avoids `libgit2`'s `GPLv2-with-linking-exception` static-linking review while bringing standard permissive crates plus `MPL-2.0` (`uluru`), which only requires file-level notice in `THIRD_PARTY_NOTICES.md`.
2. **Empirically Measured Split**:
   - **`gix` excels at**: Multi-repo in-process status scanning (`346.76 ms` vs `2856.02 ms` CLI), commit-graph-accelerated history (`9.49 ms` vs `57.21 ms` CLI), exact `Sorting::DateOrder` parity on skewed merge DAGs, UTF-8 index inspection, and programmatic `add_worktree` / `remove_worktree(Force::Never)`.
   - **`git` CLI remains essential for**: Huge-repo first-open history **before** a commit-graph exists (`378.30 ms` CLI vs `1522.33 ms` `gix`), worktree `prune`/`move`/`repair` housekeeping, remote transport (`fetch`/`push`/`pull` + OS credential helpers/SSH), and `git commit-graph write --reachable`.
3. **Provisional Recommendation (Pending Final M0 ADR Approval)**: Hybrid **B (`gix` + `git` CLI)** is a viable, license-clear alternative to Hybrid **A (`git2` + `git` CLI)**; choice stays open until M0 final ADR vote.

---

## 3. Commands & Evidence

```powershell
. .\scripts\env-msvc.ps1
cargo run --release --manifest-path .\spikes\m0\SP-10-gix-probe\Cargo.toml
```

- Raw JSON: [`raw/gix-comparison.json`](raw/gix-comparison.json)
- Raw build/tree/license log: [`raw/gix-probe.log`](raw/gix-probe.log)
