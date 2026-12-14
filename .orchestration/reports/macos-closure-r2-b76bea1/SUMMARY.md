# M0 macOS Platform Closure — Round 2 Summary (`b76bea1`)

- **Candidate SHAs**:
  - `spike/m0-wave1`: `7dc4352f08b2ad9919ae0c9c8f1c1577a98a2063`
  - `spike/m0-wave2`: `c48aa8b72789b4f53b0873deed89e0227e30e860`
  - `spike/m0-wave3`: `5cc6e61f7f15fc6e2a5601482ea90b72e2a9a55d`
  - `spike/m0-wave4`: `b76bea1f00851f48bf350e35412de2166983dfc4`

## 1. Independent Verdicts (Verbatim)
- **Codex Round 2 (`-s read-only`)**: **`PASS_WITH_CONSTRAINTS`** ([`codex/raw-report.md`](codex/raw-report.md)) — Closed all 5 R1 Blocking findings (`CDX-MAC-001..005`); `0` new Blocking findings; residual Non-Blocking `CDX-MAC-008` (partial sentinel detection) and `CDX-MAC2-001` (`SP-01` `O_NOFOLLOW` + checked `fchmod`).
- **Claude Code Round 2 (`dontAsk`)**: **`FAIL_BLOCKING_FOUND`** ([`claude/raw-report.md`](claude/raw-report.md)) — Windows checks passed 100% (`SP-02`/`SP-09` pnpm, `SP-01` 8/8, `SP-05` 12/12, `SP-13` 5/5, `SP-04` 6/6 x3, `SP-12 -- --soak-secs 3` exit 0, `SP-14` 5/5, `test-kit-sanitizer.sh` Sections 1–7, `0` warnings), but identified **1 Blocking finding** via static + WSL Linux PTY modeling:
  - **`CLD-MAC-001` (Blocking — `Core Capability Failure`)**: Interactive shells attached to a PTY enable job control (`-m`) so background jobs (`sleep 30 &`) get separate PGIDs and survive `-pgid` kills.
  - **4 Non-Blocking findings**: `CLD-MAC-002..005` (`SP-01` `O_NOFOLLOW`/`fchmod`, missing `CDX-MAC-007` test, unconditional `latest.txt` overwrite, `.gitattributes` + bash 3.2 empty array expansion).

## 2. Disposition
- Triggered final targeted Round 3 pass ([`macos-closure-r3-ac93713/SUMMARY.md`](../macos-closure-r3-ac93713/SUMMARY.md)) closing `CLD-MAC-001` and hardening `CDX-MAC2-001`/`CDX-MAC-008`/`CLD-MAC-002..005`.
