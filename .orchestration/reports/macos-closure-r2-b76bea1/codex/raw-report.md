**1. Verdict: `PASS_WITH_CONSTRAINTS`**

All five Round 1 Blocking findings are closed by static inspection. `CDX-MAC-008` remains partially unresolved, and SP-01 has one additional Non-Blocking hardening gap.

This is a code-review verdict, **not M0 acceptance or macOS execution approval**. No files were modified, tests executed, or background daemons touched.

**2. Checked SHAs and closure matrix**

Verified each worktree HEAD and its immediate parent; inspected their diffs and relevant source against `SKIFF_FINAL_DESIGN/docs/02-architecture.md`, `03-delivery.md`, and `04-acceptance.md`.

| Worktree | Verified HEAD | Verified parent |
|---|---|---|
| w1 | `7dc4352f08b2ad9919ae0c9c8f1c1577a98a2063` | `669259a4e75c5d9641c7238d7710861bbf0691f0` |
| w2 | `c48aa8b72789b4f53b0873deed89e0227e30e860` | `5b43a41688ce86723fdda97ddcb6519ca38595af` |
| w3 | `5cc6e61f7f15fc6e2a5601482ea90b72e2a9a55d` | `9ed5f6def2a2198142cdbbaea1879c36ad61155e` |
| w4 | `b76bea1f00851f48bf350e35412de2166983dfc4` | `acc8440bfcb1d7d1f5a063025440be1ba1d9f767` |

Paths below are relative to `.orchestration/worktrees/review-macos-r2/`. **Closed means code remediation verified; runtime verification remains pending.**

| Finding | Status | Exact evidence |
|---|---|---|
| CDX-MAC-001 | **Closed** | `w1/spikes/m0/SP-05/src/lib.rs:212–224` rejects existing and dangling leaf symlinks before lock derivation; `:474–476` acquires the lock before SQLite configuration. `tests/persistence_tests.rs:1149–1167,1172–1194` cover directory aliases and both leaf cases. |
| CDX-MAC-002 | **Closed** | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:652–675` drains panes and explicitly releases Job Objects/terminates POSIX groups, then handles the child independently of reader-held `Arc`s. Reader blocking occurs outside the mutex at `:444`. Live-shell/grandchild drop tests: `tests/conpty_tests.rs:236–284,493–539`. |
| CDX-MAC-003 | **Closed** | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:258–262` returns an error when `getpgid` fails, including `ESRCH`; no PID fallback remains. Reaped-PID regression: `tests/conpty_tests.rs:393–400`. |
| CDX-MAC-004 | **Closed** | `w3/spikes/m0/SP-12/src/main.rs:97–101,597–630,643–658` records sampling counts/errors and makes incomplete aggregates `None`. `:905–915` exits `1` after emitting the report when sampling is incomplete. |
| CDX-MAC-005 | **Closed** | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:560–565` excludes the entire HTTPS probe under dry-run and emits `DRY_RUN_SKIPPED_LIVE_PROBE`. `test-kit-sanitizer.sh:189–196` covers credential-populated dry-run. Zero Section 4 network calls follow from the inspected control flow; this was not dynamically measured. |
| CDX-MAC-006 | **Closed** | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:379–387` selects `SKIPPED failure_kind=ENV_FAIL`. Regression fixture: `test-kit-sanitizer.sh:198–210`. |
| CDX-MAC-007 | **Closed** | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:408–435` creates detached worktrees from captured SHAs and verifies HEAD. `:508–514` removes the executable SP-12 repository fallback. Remaining `${WT_W3:-$REPO_ROOT}` expansion is usable without a worktree only during dry-run, which returns before execution at `:443–446`. |
| CDX-MAC-008 | **Open — Non-Blocking** | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:91–95` detects only three sentinel filenames, not arbitrary populated directories. An explicit directory containing only an earlier `00-summary.json` is reused and that evidence is overwritten at `:266–283`. Always create a unique child directory, or detect any existing entry. |
| CDX-MAC-009 | **Closed for original SP-05/SP-13 scope** | SP-05 applies `O_NOFOLLOW` and checked descriptor-based `fchmod`: `w1/spikes/m0/SP-05/src/lib.rs:91,101–106,302,312–317`. SP-13 does likewise: `w3/spikes/m0/SP-13/src/lib.rs:278,302–306`. SP-05 tests cover existing `0644` and symlink leaves at `tests/persistence_tests.rs:1196–1222`; equivalent SP-13 regression coverage was not added. SP-01 remains deficient below. |

**3. New findings**

**0 new Blocking findings.**

| ID | Severity | Category | File/Line | Impact and fix |
|---|---|---|---|---|
| CDX-MAC2-001 | Non-Blocking | Product Hardening | [w1/SP-01/src/lib.rs:183](.orchestration/worktrees/review-macos-r2/w1/spikes/m0/SP-01/src/lib.rs:183), lines 183–189, 255, 528–530 | `ExclusiveRuntimeLock` still follows leaf symlinks, then applies pathname-based permissions while ignoring errors. A preexisting `.exclusivelock` symlink can redirect locking and chmod to another file. Add `O_NOFOLLOW`, validate the opened descriptor, enforce `0600` through checked `fchmod`, and test existing permissive files plus existing/dangling symlink leaves. This is newly identified, not introduced by the R2 commit. |

**4. Residual boundary confirmation**

- **SP-08 remains `REWORK_REQUIRED`.** Real-agent L2/L3 remains **Not Verified**; unattended Autonomous/Custom remains **Denied**. Evidence: `w4/docs/decisions/DEC-003-wave2-conditional-closure.md:26–41`; policy enforcement at `w2/spikes/m0/SP-08/src/lib.rs:33–45`.
- **CLD-W3R6-001 remains OPEN.** The absent-target restore branch checks orphan `-wal`, but not `-journal`: `w3/spikes/m0/SP-13/src/lib.rs:989–1017`.
- **CDX-W4R5-001 remains OPEN.** Live broadcasts still occur after releasing DB serialization: `w4/spikes/m0/SP-14/src/lib.rs:514–535,955–958`.
- **SP-13 restore remains excluded from SP-14 integration.** The kit explicitly limits it to an independent probe at `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:519`; SP-14 has no SP-13 dependency.
- **Apple Silicon macOS runtime execution: `Blocked / Pending Physical MacBook`.** No macOS execution pass is claimed.