**Verdict: `PASS_WITH_CONSTRAINTS`**

The targeted remediation is acceptable by source inspection. **0 new Blocking findings.** This verdict does not close the overall M0 gate or establish macOS runtime success.

**Checked SHAs**

| Worktree | Verified HEAD |
|---|---|
| Wave 1 | `c99446f797089a60e0fc8e38bf23efd623338962` |
| Wave 2 | `88c2390f823f21e25291378e24136514689b2460` |
| Wave 3 | `5cc6e61f7f15fc6e2a5601482ea90b72e2a9a55d` |
| Wave 4 | `ac93713f98ba8bb50b9cd7044b8ecf210b5b4d11` |

Inspected `git show HEAD` for w1/w2/w4 and the modified files directly. Changes against the specified R2 baselines are confined to the listed remediation files; w3 is unchanged.

**Focused closure matrix**

Paths below are relative to `.orchestration/worktrees/review-macos-r3/`.

| Item | Status | Exact evidence |
|---|---|---|
| `CLD-MAC-001` | **Closed by static inspection; runtime pending** | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:304–344` stores PGID/SID, checks both system calls, rejects caller PGID/SID and dead PIDs. Lines **244–300** enumerate session members on macOS/Linux. Lines **355–415** signal the original group, session PIDs and their job-control groups; exclude PID ≤1, self PID and own group; guard own SID; poll against a 150 ms deadline; escalate and rescan with `SIGKILL`. |
| Manager Drop / isolation tests | **Confirmed** | Same source **756–778** explicitly terminates containment during manager Drop. `tests/conpty_tests.rs:383–405` covers invalid, dead/reaped and self PIDs; **498–544** covers manager Drop with a live grandchild. |
| `CDX-MAC2-001` / `CLD-MAC-002` | **Closed by static inspection; Unix tests pending** | `w1/spikes/m0/SP-01/src/lib.rs:183–190` applies `O_NOFOLLOW`; **241–247** checks descriptor-based `fchmod(0600)` and removes the registry entry on failure. `tests/identity_tests.rs:256–274` tests tightening an existing `0644` file and rejecting a symlink leaf. |
| `CDX-MAC-008` | **Closed by static inspection** | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:95–104` uses `ls -A` to nest populated explicit output directories. `test-kit-sanitizer.sh:212–221` verifies preservation of a preexisting summary file and nested output. |
| `CLD-MAC-003` | **Regression coverage added** | Runner **213–235, 416–429** resolves an ahead remote ref and verifies detached-worktree HEAD against the captured SHA. Sanitizer test **233–269** checks remote-ahead selection, exact HEAD binding and invalid-SHA rejection. |
| `CLD-MAC-004` | **Implementation closed; coverage partial** | Runner **134–136** applies all four requested `latest.txt` conditions. Test **179–187** asserts dry-run does not create the pointer. See the non-blocking finding below. |
| `CLD-MAC-005` | **Static fix confirmed; Bash 3.2 pending** | Runner **32–39, 351–355, 405–413** guards empty-array expansion and rejects empty filters. Test **223–231** covers `""` and `","`. Both inputs returned exit **2** with the intended diagnostic under available Bash 5.2. |
| Shell LF enforcement | **Confirmed** | `w4/.gitattributes:1`: `*.sh text eol=lf`. `git ls-files --eol` reports **i/lf, w/lf** for both scripts. |

The macOS enumeration correctly supplies **bytes** as buffer size and treats the return value as **PID count**; no off-by-`sizeof(pid_t)` defect was found. This matches [Apple’s implementation](https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.c#L57-L67). Enumeration remains a process snapshot, not an atomic containment guarantee.

**New findings**

**`CDX-MAC3-001` — Low / Test Coverage — Non-Blocking:** `test-kit-sanitizer.sh:179–187` checks only dry-run pointer absence. It does not assert preservation of an existing `latest.txt` across explicit-output, prerequisites-only and live-probe-only runs, or pointer creation on an eligible run. The production guard is correct by inspection, but regression coverage does **not** cover every requested condition.

**Residual boundaries**

- **SP-08 remains `REWORK_REQUIRED`; L2/L3 `Not Verified`; unattended Autonomous/Custom `Denied`.** Evidence: `w4/spikes/m0/SP-08-security-probe/report.md:4`, and `w2/spikes/m0/SP-08/src/lib.rs:33–42`.
- **`CLD-W3R6-001` remains OPEN:** absent-target restore checks orphan `-wal`, but not `-journal`: `w3/spikes/m0/SP-13/src/lib.rs:989–1017`.
- **`CDX-W4R5-001` remains OPEN:** broadcasts occur after DB serialization ends: `w4/spikes/m0/SP-14/src/lib.rs:514–535, 955–958`.
- **SP-13 restore remains excluded from SP-14:** `w4/spikes/m0/SP-14/report.md:7`; SP-14’s manifest has no SP-13 dependency.
- **Apple Silicon macOS runtime execution: `Blocked / Pending Physical MacBook`.**

Validation was read-only: source/diff inspection, LF checks, Bash 5.2 syntax checks and early argument-rejection probes. Rust suites, the full sanitizer suite and macOS/Bash 3.2 execution were **not run**.